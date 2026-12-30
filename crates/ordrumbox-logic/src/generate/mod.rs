//! Pattern generators: whole patterns in a style,
//! the bass and chord/melody lines from a variant of their table, the drum
//! lines from the style (`crate::compose`), and the loop-by-loop regeneration
//! of tracks in auto mode.
//!
//! The melodic variant tables (`data/generators.json`) are read key by key with their
//! defaults. Every random draw goes through the `rng` source the caller gives:
//! with the same stream, the same notes (`tests/generators.rs`).

mod auto;
mod auto_mode;
mod melodic;
mod perform;
mod random_line;
mod structure;

use ordrumbox_core::Rng;
use std::sync::OnceLock;

use crate::added_note::add_note;
use ordrumbox_core::json::{self, Object, Value};
use ordrumbox_core::num::{clamp, round2};
use ordrumbox_core::steps::absolute_step;
use ordrumbox_core::{Note, RetriggerSpacing, Scales, Track};

pub use auto::{
    AutoGenerator, BASS_PRESET, Harmony, Options, STYLE_KEY, generate_pattern, generate_track, instrument_line,
    pattern_key, pattern_scale, pattern_style_name, recompose, restyle_pattern, set_key, set_scale, set_style,
};
pub use auto_mode::{
    MelodicKind, change_track, plays_auto, regenerate_track, run_loop, toggle_auto, toggle_drums, toggle_melodic,
    write_drums, write_melodic,
};
pub use perform::{PERFORM_KEY, plan_loop, plan_triggers, plays_perform, toggle_perform, trigger_rng};
pub use random_line::random_track;
pub use structure::{Section, SectionElement, Structure, scale_names};

/// The variant names of generator `kind` (`kick`, `hat`…).
#[must_use]
pub fn variant_names(kind: &str) -> Vec<&'static str> {
    table(kind).iter().map(|(name, _)| name).collect()
}

// audit: allow(globals): the tables are constants, parsed once from a file built into
// the program and only read after; `const` cannot parse them.
/// The tables of `data/generators.json` (parsed once).
#[expect(clippy::expect_used, reason = "a file built in, read by the tests")]
pub(crate) fn tables() -> &'static Value {
    static TABLES: OnceLock<Value> = OnceLock::new();
    TABLES.get_or_init(|| json::parse(include_str!("../../data/generators.json")).expect("data/generators.json parses"))
}

/// Table `name` of `data/generators.json` (`kick`, `structure`…).
pub(crate) fn table(name: &str) -> &'static Object {
    static EMPTY: OnceLock<Object> = OnceLock::new();
    tables().get(name).and_then(Value::as_object).unwrap_or_else(|| EMPTY.get_or_init(Object::new))
}

// ─── Table reads ─────────────────────────────────────────────────────────────────────────────────────────────────────

/// Whether `value` holds `true` under `key` (absent, or anything else, is false).
pub(crate) fn is_true(value: &Value, key: &str) -> bool {
    value.get(key) == Some(&Value::Bool(true))
}

/// `value[key]` when it is a number.
#[must_use]
pub(crate) fn num(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(Value::as_f64)
}

/// `value[key]` when it is a text.
#[must_use]
pub(crate) fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

/// `value[key]` when it is a list.
#[must_use]
pub(crate) fn list<'a>(value: &'a Value, key: &str) -> Option<&'a [Value]> {
    value.get(key).and_then(Value::as_array)
}

/// The numbers of `value[key]`; `None` without the list, or when an item is
/// not a number (the reader then takes its default, as for a missing list).
#[must_use]
pub(crate) fn nums(value: &Value, key: &str) -> Option<Vec<f64>> {
    list(value, key)?.iter().map(Value::as_f64).collect()
}

/// Item `i` of `items` taken cyclically, `None` for an empty list.
#[must_use]
pub(crate) fn cycle<T: Copy>(items: &[T], i: usize) -> Option<T> {
    if items.is_empty() { None } else { Some(items[i % items.len()]) }
}

/// A whole number of the built-in tables (a count, a beat, a step): the
/// tables hold whole numbers in range, which
/// `the_tables_hold_whole_numbers_where_a_count_goes` checks; `as` would cut
/// a fraction and saturate.
#[must_use]
pub(crate) fn table_int(n: f64) -> i32 {
    n as i32
}

/// The engine fields a config or phrase sets on a note.
pub(crate) fn apply_note_properties(note: &mut Note, source: &Value) {
    if let Some(n) = num(source, "retriggerCount") {
        note.retrigger_count = table_int(n);
    }
    if let Some(n) = num(source, "retriggerRate") {
        note.retrigger_spacing = RetriggerSpacing::from_code(n);
    }
    if let Some(n) = num(source, "euclideanPulses") {
        note.euclidean_pulses = table_int(n);
    }
    if let Some(arp) = source.get("arp").filter(|a| !a.is_null()) {
        note.arp = arp.clone();
    }
    if let Some(n) = num(source, "probability") {
        note.probability = n;
    }
    if let Some(n) = num(source, "retriggerProbability") {
        note.retrigger_probability = n;
    }
    if let Some(n) = num(source, "retriggerFade") {
        note.retrigger_fade = n;
    }
}

// ─── Velocity ────────────────────────────────────────────────────────────────────────────────────────────────────────

/// The accent of a note.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) enum Accent {
    #[default]
    Off,
    /// Adds the config's `accentOnBeat`.
    On,
    /// A direct offset (a variant's `accentPattern`).
    By(f64),
}

impl From<bool> for Accent {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

/// What a generated note's velocity depends on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VelocitySpec {
    pub accent: Accent,
    pub ghost: bool,
    pub variation: bool,
    /// Replaces the config's `base`.
    pub base: Option<f64>,
    /// Round to 2 decimals (default on).
    pub fixed: bool,
    /// Multiplies the sum before the clamp.
    pub scale: f64,
}

impl Default for VelocitySpec {
    fn default() -> Self {
        Self { accent: Accent::Off, ghost: false, variation: false, base: None, fixed: true, scale: 1.0 }
    }
}

impl VelocitySpec {
    pub fn accent(accent: impl Into<Accent>, ghost: bool) -> Self {
        Self { accent: accent.into(), ghost, ..Self::default() }
    }
}

// ─── The base generator ──────────────────────────────────────────────────────────────────────────────────────────────

/// What every instrument generator shares — its variant
/// table, the scales, the random source.
pub(crate) struct Generator<'a> {
    pub configs: &'static Object,
    pub scales: &'a Scales,
    pub rng: &'a mut Rng,
    /// Tones above it are taken an octave down.
    pub tone_threshold: i32,
}

impl<'a> Generator<'a> {
    pub fn new(table_name: &str, scales: &'a Scales, rng: &'a mut Rng) -> Self {
        Self { configs: table(table_name), scales, rng, tone_threshold: 6 }
    }

    pub fn random(&mut self) -> f64 {
        self.rng.next_f64()
    }

    pub fn pick<'t, T>(&mut self, items: &'t [T]) -> Option<&'t T> {
        self.rng.pick(items)
    }

    /// The config of variant `name`.
    pub fn config(&self, name: &str) -> Option<&'static Value> {
        self.configs.get(name)
    }

    /// The variant to play: `name` when the table has it, else a random one.
    pub fn resolve_variant(&mut self, name: Option<&str>) -> String {
        match name {
            Some(name) if !name.is_empty() && self.configs.contains_key(name) => name.to_owned(),
            _ => self.random_variant(&[]),
        }
    }

    /// A random variant, except `excluded` ones.
    pub fn random_variant(&mut self, excluded: &[&str]) -> String {
        let names: Vec<&str> = self.configs.iter().map(|(k, _)| k).filter(|k| !excluded.contains(k)).collect();
        self.pick(&names).map_or_else(|| "basic".to_owned(), |n| (*n).to_owned())
    }

    /// Base + accent + ghost + variation boost + a random
    /// spread (always drawn), scaled, clamped, rounded to 2 decimals.
    pub fn velocity(&mut self, config: Option<&Value>, context: VelocitySpec) -> f64 {
        let empty = Value::Object(Object::new());
        let vc = config.unwrap_or(&empty);
        let base = context.base.or_else(|| num(vc, "base")).unwrap_or(0.75);
        let accent = match context.accent {
            Accent::By(n) => n,
            Accent::On => num(vc, "accentOnBeat").unwrap_or(0.0),
            Accent::Off => 0.0,
        };
        let ghost = if context.ghost { num(vc, "ghost").unwrap_or(0.0) } else { 0.0 };
        let boost = if context.variation { num(vc, "variationBoost").unwrap_or(0.0) } else { 0.0 };
        let spread = num(vc, "randomSpread").unwrap_or(0.0);
        let offset = (self.random() * 2.0 - 1.0) * spread;
        let min = num(vc, "clampMin").unwrap_or(0.25);
        let max = num(vc, "clampMax").unwrap_or(1.0);
        let result = clamp((base + accent + ghost + boost + offset) * context.scale, min, max);
        if context.fixed { round2(result) } else { result }
    }

    /// The scale's degrees, or the major scale.
    #[must_use]
    pub fn scale_steps(&self, name: Option<&str>) -> Vec<f64> {
        let steps = name.and_then(|n| self.scales.get(n)).unwrap_or(&ordrumbox_core::scales::MAJOR);
        steps.iter().map(|&s| f64::from(s)).collect()
    }

    /// A random degree, an octave down above the threshold.
    pub fn random_tone(&mut self, tones: &[f64]) -> f64 {
        let tone = self.pick(tones).copied().unwrap_or(0.0);
        if tone > f64::from(self.tone_threshold) { tone - 12.0 } else { tone }
    }

    /// The phrase's own pitch, else its source degree
    /// (`alternateSource` when its draw hits; `reuse` of an earlier pitch;
    /// `approach` from `approach_notes`), else a random tone; plus `bias`.
    pub fn phrase_pitch(
        &mut self,
        phrase: &Value,
        tones: &[f64],
        cached: &[f64],
        bias: f64,
        approach_notes: Option<&[f64]>,
    ) -> f64 {
        if let Some(pitch) = num(phrase, "pitch") {
            return pitch + bias;
        }
        let alternate = text(phrase, "alternateSource").filter(|s| !s.is_empty());
        let source = match alternate {
            Some(alt) if self.random() < num(phrase, "alternateChance").unwrap_or(0.35) => Some(alt),
            _ => text(phrase, "source"),
        };
        if source == Some("reuse")
            && let Some(index) = num(phrase, "reuseIndex")
        {
            let found = if index >= 0.0 && index.fract() == 0.0 { cached.get(index as usize) } else { None };
            return found.copied().unwrap_or(bias);
        }
        let offset = match source {
            Some("approach") => {
                let pool = approach_notes.filter(|p| !p.is_empty()).unwrap_or(&[-1.0, -2.0]);
                Some(self.pick(pool).copied().unwrap_or(0.0) + bias)
            }
            Some("root") => Some(bias),
            Some("third") => Some(4.0 + bias),
            Some("fifth") => Some(7.0 + bias),
            Some("seventh") => Some(11.0 + bias),
            Some("octave") => Some(12.0 + bias),
            _ => None,
        };
        offset.unwrap_or_else(|| self.random_tone(tones) + bias)
    }

    /// Steps to the next note: `average` steps, give or take `jitter` (never below 1).
    pub fn step_advance(&mut self, average: i32, jitter: i32) -> i32 {
        if jitter <= 0 {
            return average;
        }
        // The shorter step only when it stays one step at least.
        let shorter = average - jitter;
        let picked = if shorter >= 1 {
            self.pick(&[average, shorter, average + jitter]).copied()
        } else {
            self.pick(&[average, average + jitter]).copied()
        };
        picked.unwrap_or(average)
    }

    /// The notes of a phrase skeleton (one of
    /// `phraseSets`, or `phrases`), each kept with `density` and its own
    /// `chance`; `step: "random"` takes a free step of its beat.
    pub fn phrases(&mut self, track: &mut Track, config: &Value, density: f64, phrasing: Phrases<'_>) {
        let loop_point = loop_point(track, config, phrasing.default_loop_beats);
        // Chords may go past the loop, which plays them once, not past the track.
        let end = if phrasing.stacking { track.whole_loop_steps() } else { loop_point };
        let steps_per_beat = track.steps_per_beat();
        let phrases: &[Value] = match list(config, "phraseSets") {
            Some(sets) => self.pick(sets).and_then(Value::as_array).unwrap_or_default(),
            None => list(config, "phrases").unwrap_or_default(),
        };
        let mut occupied: Vec<(f64, Vec<i32>)> = Vec::new();
        let mut cached: Vec<f64> = Vec::new();
        let mut pitch_of = phrasing.pitch;
        for phrase in phrases {
            let holds = phrasing.keep_accents && is_true(phrase, "accent");
            if density < 1.0 && !holds && self.random() >= density {
                continue;
            }
            if let Some(chance) = num(phrase, "chance")
                && self.random() >= chance
            {
                continue;
            }
            // A phrase without its beat or its step plays on the first.
            let beat_value = num(phrase, "beat").unwrap_or(0.0);
            let step = if text(phrase, "step") == Some("random") {
                let taken: &[i32] = occupied.iter().find(|(b, _)| *b == beat_value).map_or(&[], |(_, s)| s);
                let free: Vec<i32> = (0..steps_per_beat).filter(|s| !taken.contains(s)).collect();
                match self.pick(&free) {
                    Some(&s) => s,
                    None => continue,
                }
            } else {
                table_int(num(phrase, "step").unwrap_or(0.0))
            };
            let beat = table_int(beat_value);
            if absolute_step(beat, step, steps_per_beat) >= i64::from(end) {
                continue;
            }
            let pitch = match pitch_of.as_mut() {
                Some(pitch) => pitch(self, phrase, &cached),
                None => num(config, "pitch").unwrap_or(0.0),
            };
            let accent = phrasing.accent.map_or(is_true(phrase, "accent"), |f| f(phrase, step));
            let ghost = phrasing.ghost.map_or(is_true(phrase, "ghost"), |f| f(phrase, step));
            let velocity = self.velocity(config.get("velocity"), VelocitySpec::accent(accent, ghost));
            apply_note_properties(add_note(track, beat, step, pitch, velocity), phrase);
            cached.push(pitch);
            if !phrasing.stacking {
                match occupied.iter_mut().find(|(b, _)| *b == beat_value) {
                    Some((_, steps)) => steps.push(step),
                    None => occupied.push((beat_value, vec![step])),
                }
            }
        }
    }

    /// A melodic contour: `length` degrees of `scale` walked up, down, or up and down.
    #[must_use]
    pub fn contour(scale: &[f64], length: usize, contour: Contour, start: f64, default: &[f64]) -> Vec<f64> {
        let scale = if scale.is_empty() { default } else { scale };
        let n = scale.len() as i64;
        let mut index = clamp(start, 0.0, (n - 1) as f64) as i64;
        let mut direction = 1;
        let mut sequence = Vec::with_capacity(length);
        for _ in 0..length {
            sequence.push(scale[index as usize]);
            match contour {
                Contour::Up => index = (index + 1) % n,
                Contour::Down => index = (index - 1).rem_euclid(n),
                Contour::UpAndDown if n == 1 => {}
                Contour::UpAndDown => {
                    let next = index + direction;
                    if next >= n || next < 0 {
                        direction = -direction;
                        index += direction;
                    } else {
                        index = next;
                    }
                }
            }
        }
        sequence
    }
}

/// The way a contour walks a scale (`contour` of a table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contour {
    Up,
    Down,
    /// Up to the top, then down, and again.
    UpAndDown,
}

impl Contour {
    /// The contour a table names: `"up"`, `"down"`; anything else, or none,
    /// up and down.
    #[must_use]
    pub fn from_name(name: Option<&str>) -> Self {
        match name {
            Some("up") => Self::Up,
            Some("down") => Self::Down,
            _ => Self::UpAndDown,
        }
    }
}

/// The loop length in steps (`loopBeats` beats), within the track.
pub(crate) fn loop_point(track: &Track, config: &Value, default_beats: f64) -> i32 {
    let steps = num(config, "loopBeats").unwrap_or(default_beats) * f64::from(track.steps_per_beat());
    table_int(steps).min(track.whole_loop_steps())
}

/// The track loops after `loopBeats` beats (its length by default).
pub(crate) fn apply_loop_point(track: &mut Track, config: &Value) {
    track.loop_steps = Some(loop_point(track, config, f64::from(track.beat_count())));
}

/// A test on a phrase and the step it lands on.
pub(crate) type PhraseTest<'f> = &'f dyn Fn(&Value, i32) -> bool;
/// The pitch of a phrase, given the pitches so far.
pub(crate) type PhrasePitch<'f> = &'f mut dyn FnMut(&mut Generator<'_>, &Value, &[f64]) -> f64;

/// Options of [`Generator::phrases`].
#[derive(Default)]
pub(crate) struct Phrases<'f> {
    pub default_loop_beats: f64,
    pub pitch: Option<PhrasePitch<'f>>,
    pub accent: Option<PhraseTest<'f>>,
    pub ghost: Option<PhraseTest<'f>>,
    /// Notes may share a step and pass the loop point (chords).
    pub stacking: bool,
    /// The accented notes hold the groove: the density never drops them.
    pub keep_accents: bool,
}

#[cfg(test)]
mod tests {
    use super::{Generator, nums, tables};
    use ordrumbox_core::json::{self, Value};
    use ordrumbox_core::{Rng, Scales};

    /// The keys whose numbers [`super::table_int`] reads.
    const WHOLE_KEYS: [&str; 7] =
        ["beat", "step", "retriggerCount", "euclideanPulses", "noteSpacing", "spacingJitter", "phraseLength"];

    /// Every number under a key of `WHOLE_KEYS` in `value`, with its path.
    fn whole_numbers(value: &Value, path: &str, found: &mut Vec<(String, f64)>) {
        match value {
            Value::Object(object) => {
                for (key, item) in object.iter() {
                    let at = format!("{path}.{key}");
                    match item {
                        Value::Number(n) if WHOLE_KEYS.contains(&key) => found.push((at, *n)),
                        _ => whole_numbers(item, &at, found),
                    }
                }
            }
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    whole_numbers(item, &format!("{path}[{index}]"), found);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn the_tables_hold_whole_numbers_where_a_count_goes() {
        let mut found = Vec::new();
        whole_numbers(tables(), "", &mut found);
        assert!(found.len() > 100, "{}", found.len());
        for (at, n) in found {
            assert!(n.fract() == 0.0 && (0.0..=f64::from(i32::MAX)).contains(&n), "{at}: {n}");
        }
    }

    #[test]
    fn a_list_with_a_non_number_is_no_list() {
        let config = json::parse(r#"{"a":[1,2],"b":[1,"x"],"c":3}"#).unwrap();
        assert_eq!(nums(&config, "a"), Some(vec![1.0, 2.0]));
        assert_eq!(nums(&config, "b"), None);
        assert_eq!(nums(&config, "c"), None);
        assert_eq!(nums(&config, "d"), None);
    }

    #[test]
    fn a_phrase_names_its_degree_from_the_root() {
        let (scales, mut rng) = (Scales::default(), Rng::new(1));
        let mut generator = Generator::new("", &scales, &mut rng);
        let mut pitch = |phrase: &str| generator.phrase_pitch(&json::parse(phrase).unwrap(), &[0.0], &[], 2.0, None);
        let degrees = ["root", "third", "fifth", "seventh", "octave"];
        let pitches = degrees.map(|source| pitch(&format!(r#"{{"source":"{source}"}}"#)));
        assert_eq!(pitches, [2.0, 6.0, 9.0, 13.0, 14.0]);
        assert_eq!(pitch("{}"), 2.0, "the only tone there is");
        let mut approaches: Vec<f64> = (0..50).map(|_| pitch(r#"{"source":"approach"}"#)).collect();
        approaches.sort_by(f64::total_cmp);
        approaches.dedup();
        assert_eq!(approaches, [0.0, 1.0], "from a semitone or two under the root");
    }

    #[test]
    fn a_step_advances_by_its_average_give_or_take_its_jitter() {
        let (scales, mut rng) = (Scales::default(), Rng::new(1));
        let mut generator = Generator::new("", &scales, &mut rng);
        let mut advances = |average, jitter| {
            let mut drawn: Vec<i32> = (0..50).map(|_| generator.step_advance(average, jitter)).collect();
            drawn.sort_unstable();
            drawn.dedup();
            drawn
        };
        assert_eq!(advances(4, 0), [4]);
        assert_eq!(advances(4, 3), [1, 4, 7]);
        assert_eq!(advances(3, 3), [3, 6], "never less than a step");
    }
}
