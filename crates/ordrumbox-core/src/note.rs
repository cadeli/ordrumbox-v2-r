//! A note of a track and its compact file encoding.
//!
//! In a file, the notes of a track are arrays of values named by a `noteKeys`
//! header (`noteKeys: ["velocity", "beat"]`, `notes: [[0.4], [0.9, 1]]`);
//! trailing values at their default are left out.

use crate::effect_types::{MAX_FILTER_FREQ, MIN_FILTER_FREQ};
use std::ops::RangeInclusive;

use crate::arp::{self, ArpDirection};
use crate::json::{Object, Value};
use crate::json_record;
use crate::record::{Issue, SetField, check_duplicate, out_of_range, rounded_fields};
use crate::retrigger_spacing::RetriggerSpacing;
use crate::steps::{MAX_LOADED_BEAT_COUNT, MAX_LOADED_STEP_COUNT};

/// The most hits a file may give a note's retrigger: each one is a note played.
pub const MAX_LOADED_RETRIGGER_COUNT: i32 = 64;
/// What a file may give for a note's place and counts, by key; a value out
/// of it (past the end, or before the first beat) is reported and the
/// default kept.
const LOADED_RANGES: [(&str, RangeInclusive<i32>); 3] = [
    ("beat", 0..=MAX_LOADED_BEAT_COUNT),
    ("step", 0..=MAX_LOADED_STEP_COUNT),
    ("retriggerCount", 0..=MAX_LOADED_RETRIGGER_COUNT),
];

/// The velocity of a new note.
pub const DEFAULT_VELOCITY: f64 = 0.8;
/// The velocity from which a note is an accent: the generators accent at
/// 0.95 give or take 0.05.
pub const ACCENT_VELOCITY: f64 = 0.9;
/// The velocity an accent is given by hand.
pub const ACCENTED_VELOCITY: f64 = 1.0;

json_record! {
    /// One note. The field order is the compact-format key order: a
    /// `noteKeys` header lists its keys in this order.
    pub struct Note {
        /// Playback volume, 0–1; always finite: a file holds no NaN or
        /// infinity, and an edit refuses one.
        velocity: f64 = DEFAULT_VELOCITY => "velocity",
        /// Beat index within the track, 0-based (a measure is 4 beats).
        beat: i32 = 0 => "beat",
        /// Step within the beat, `0..stepsPerBeat`.
        step: i32 = 0 => "step" | "beatStep",
        /// Transposition in semitones (may be fractional).
        pitch: f64 = 0.0 => "pitch",
        /// Stereo position, -1 (left) to 1 (right).
        pan: f64 = 0.0 => "pan",
        /// Fires once every `cycle` passes of the pattern (not every N steps).
        cycle: i32 = 1 => "cycle" | "every",
        /// Trigger probability, 0–1.
        probability: f64 = 1.0 => "probability" | "prob",
        /// How far apart the repeats fall (written as its `retriggerRate` code).
        retrigger_spacing: RetriggerSpacing = RetriggerSpacing::default() => "retriggerRate" | "rate",
        /// Hits: the note plus its repeats (with an arpeggio, the arp notes).
        retrigger_count: i32 = 1 => "retriggerCount",
        /// Arpeggio as written in the file: interval array, `"0,4,7"`, a
        /// direction keyword, or `{intervals, direction}`. `null` = none. Interpreted by the
        /// pattern engine, kept verbatim here.
        arp: Value = Value::Null => "arp",
        /// Probability of each arpeggio/retrigger hit, 0–1.
        retrigger_probability: f64 = 1.0 => "retriggerProbability" | "arpTriggerProbability",
        /// How the repeats of a retrigger fade, 0–1: 0 plays them all at the
        /// note's velocity, 1 lowers them evenly towards silence
        /// ([`Note::retrigger_gain`]). Not applied to arpeggio notes.
        retrigger_fade: f64 = 0.6 => "retriggerFade",
        /// Euclidean pulses over the span to the next note, base note included (0 = off).
        euclidean_pulses: i32 = 0 => "euclideanPulses" | "euclideanFill",
        /// Rotation of the euclidean pattern, in steps.
        euclidean_rotation: i32 = 0 => "euclideanRotation",
        /// Phase in the cycle: fires on the pass where `(pass + cycle_offset) % cycle == 0`.
        cycle_offset: i32 = 0 => "cycleOffset" | "pos",
        /// Arpeggio scale picked in the note editor.
        arp_scale: Option<String> = None => "arpScale" | "_arpScale",
        /// Arpeggio direction picked in the note editor.
        arp_direction: Option<ArpDirection> = None => "arpDirection" | "_arpType",
        /// How long the note is held, in steps of its track (may be a
        /// fraction): a synth note is released at its end, a MIDI note sent
        /// or exported ends there. A sample plays to its own end.
        length_steps: f64 = 1.0 => "lengthSteps",
        /// How late the note plays, in steps of its track: a fraction of a
        /// step either side of its place on the grid (negative is early).
        shift_steps: f64 = 0.0 => "shiftSteps",
        /// Filter lock: where the track's filter cutoff sits while the note
        /// plays, 0 (20 Hz) to 1 (20 kHz) on a log scale ([`Note::lock_cutoff_hz`]).
        /// `None`: the track's own cutoff.
        filter_lock: Option<f64> = None => "filterLock",
        /// Reverb lock: the track's reverb mix, 0–1, while the note plays.
        /// `None`: the track's own mix.
        reverb_lock: Option<f64> = None => "reverbLock",
        /// Delay lock: the track's delay mix, 0–1, while the note plays.
        /// `None`: the track's own mix.
        delay_lock: Option<f64> = None => "delayLock",
    }
    other_fields {
        /// Position in the beat, percent (`stepPercent`), `0..100`: kept so
        /// a change of steps per beat and back restores the step. Saved only
        /// when `step` cannot give it back (`saved_step_percent`). `None`:
        /// derived from `step`.
        step_percent: Option<f64> = None,
    }
}

/// The key of `step_percent`, after the table keys in a `noteKeys` header.
const STEP_PERCENT_KEY: &str = "stepPercent";

/// Keys written rounded to 2 decimals.
const ROUND_2D: [&str; 10] = [
    "velocity",
    "pan",
    "probability",
    "retriggerRate",
    "retriggerFade",
    "lengthSteps",
    "shiftSteps",
    "filterLock",
    "reverbLock",
    "delayLock",
];

/// The shortest and the longest a note is held, in steps: what a length
/// outside them plays as.
pub const MIN_LENGTH_STEPS: f64 = 0.05;
pub const MAX_LENGTH_STEPS: f64 = 1024.0;
/// The shortest note an edit sets, in steps (the note editor, the lane, the
/// piano roll, a tool); shorter ones, from a file, still play.
pub const MIN_EDIT_LENGTH_STEPS: f64 = 0.25;
/// The furthest a note is shifted from its step, in steps, either way: half
/// a step, past which it would be nearer the next one.
pub const MAX_SHIFT_STEPS: f64 = 0.5;

/// Bounds an edit keeps each numeric note setting within, by key; not the
/// pitch, which the piano roll and the knob bound each its own way.
const VALUE_RANGES: [(&str, f64, f64); 16] = [
    ("velocity", 0.0, 1.0),
    ("pan", -1.0, 1.0),
    ("cycle", 1.0, 16.0),
    ("cycleOffset", 0.0, 15.0),
    ("probability", 0.0, 1.0),
    ("retriggerRate", 1.0, 16.0),
    ("retriggerCount", 1.0, 16.0),
    ("retriggerProbability", 0.0, 1.0),
    ("retriggerFade", 0.0, 1.0),
    ("euclideanPulses", 0.0, 16.0),
    ("euclideanRotation", 0.0, 15.0),
    ("lengthSteps", MIN_EDIT_LENGTH_STEPS, MAX_LENGTH_STEPS),
    ("shiftSteps", -MAX_SHIFT_STEPS, MAX_SHIFT_STEPS),
    ("filterLock", 0.0, 1.0),
    ("reverbLock", 0.0, 1.0),
    ("delayLock", 0.0, 1.0),
];

impl Note {
    /// Bounds an edit keeps the numeric setting `key` within (any spelling
    /// of it); `None` for one without bounds, the pitch among them.
    #[must_use]
    pub fn value_range(key: &str) -> Option<(f64, f64)> {
        let key = Self::canonical_key(key)?;
        VALUE_RANGES.iter().find(|(k, _, _)| *k == key).map(|&(_, min, max)| (min, max))
    }

    /// Whether the note is on step `step` of beat `beat`.
    #[must_use]
    pub const fn is_at(&self, beat: i32, step: i32) -> bool {
        self.beat == beat && self.step == step
    }

    /// A note from its object form (`{"beat": 1, "velocity": 0.5}`). Unknown
    /// keys are ignored: the compact format the app writes cannot hold them.
    pub(crate) fn from_object(object: &Object, at: &str, issues: &mut Vec<Issue>) -> Self {
        let mut note = Self::default();
        let mut seen = Vec::new();
        for (key, value) in object.iter() {
            let issue_count = issues.len();
            note.set_or_report(key, value, at, issues);
            let is_used = issues.len() == issue_count;
            check_duplicate(&mut seen, (note_field(key), is_used), key, at, issues);
        }
        note
    }

    fn set_or_report(&mut self, key: &str, value: &Value, at: &str, issues: &mut Vec<Issue>) {
        if key == STEP_PERCENT_KEY {
            match value.as_f64() {
                Some(percent) if (0.0..100.0).contains(&percent) => self.step_percent = Some(percent),
                _ if value.is_null() => self.step_percent = None,
                _ => issues.push(Issue::new(
                    format!("{at}.{key}"),
                    format!("not a percent from 0 to 100 ({}), derived from the step", value.to_json()),
                )),
            }
        } else if !Self::canonical_key(key)
            .and_then(|field| LOADED_RANGES.iter().find(|(k, _)| *k == field))
            .is_some_and(|(_, range)| out_of_range(value, range, format!("{at}.{key}"), issues))
            && self.set_field(key, value) == SetField::WrongType
        {
            issues.push(Issue::new(format!("{at}.{key}"), Self::refusal(key, value)));
        }
    }

    /// The velocity factor of hit `i` of the note's retrigger (0 is the note
    /// itself): `1 - fade * i / count`, so with a fade of 1 the hits step
    /// down evenly towards the silence that would follow the last one.
    #[must_use]
    pub fn retrigger_gain(&self, i: usize) -> f64 {
        let count = self.retrigger_count.max(1);
        let fade = self.retrigger_fade.clamp(0.0, 1.0);
        1.0 - fade * i as f64 / f64::from(count)
    }

    /// The steps the note is held, as it plays: from [`MIN_LENGTH_STEPS`] to
    /// [`MAX_LENGTH_STEPS`] (a length that is not a number is one step).
    #[must_use]
    pub fn held_steps(&self) -> f64 {
        if self.length_steps.is_finite() { self.length_steps.clamp(MIN_LENGTH_STEPS, MAX_LENGTH_STEPS) } else { 1.0 }
    }

    /// The steps the note is late, as it plays: within [`MAX_SHIFT_STEPS`]
    /// either way (a shift that is not a number is none).
    #[must_use]
    pub fn late_steps(&self) -> f64 {
        if self.shift_steps.is_finite() { self.shift_steps.clamp(-MAX_SHIFT_STEPS, MAX_SHIFT_STEPS) } else { 0.0 }
    }

    /// The cutoff the filter lock sets, in Hz: `None` without a lock. The
    /// position runs from [`MIN_FILTER_FREQ`] to [`MAX_FILTER_FREQ`] by octaves.
    #[must_use]
    pub fn lock_cutoff_hz(&self) -> Option<f64> {
        let position = self.filter_lock.filter(|p| p.is_finite())?.clamp(0.0, 1.0);
        Some(MIN_FILTER_FREQ * (MAX_FILTER_FREQ / MIN_FILTER_FREQ).powf(position))
    }

    /// The reverb mix the reverb lock sets (0–1); `None` without a lock.
    #[must_use]
    pub fn lock_reverb_mix(&self) -> Option<f64> {
        self.reverb_lock.filter(|m| m.is_finite()).map(|m| m.clamp(0.0, 1.0))
    }

    /// The delay mix the delay lock sets (0–1); `None` without a lock.
    #[must_use]
    pub fn lock_delay_mix(&self) -> Option<f64> {
        self.delay_lock.filter(|m| m.is_finite()).map(|m| m.clamp(0.0, 1.0))
    }

    /// Whether the note locks any parameter of its track.
    #[must_use]
    pub fn has_lock(&self) -> bool {
        self.filter_lock.is_some() || self.reverb_lock.is_some() || self.delay_lock.is_some()
    }

    /// The note moved to step `step` of beat `beat`, on a grid of
    /// `steps_per_beat`: its `stepPercent` follows, so the three agree.
    pub fn place_at(&mut self, beat: i32, step: i32, steps_per_beat: i32) {
        self.beat = beat;
        self.step = step;
        self.step_percent = Some(crate::steps::step_percent(step, steps_per_beat));
    }

    /// `stepPercent` at `steps_per_beat` steps per beat.
    #[must_use]
    pub fn step_percent(&self, steps_per_beat: i32) -> f64 {
        self.step_percent.filter(|p| p.is_finite()).unwrap_or_else(|| self.derived_step_percent(steps_per_beat))
    }

    /// `stepPercent` as `step` gives it at `steps_per_beat` steps per beat.
    fn derived_step_percent(&self, steps_per_beat: i32) -> f64 {
        crate::steps::step_percent(self.step, steps_per_beat)
    }

    /// The `stepPercent` a file must hold: the kept one when `step` does not
    /// give it back (a track brought down to fewer steps per beat).
    fn saved_step_percent(&self, steps_per_beat: i32) -> Option<f64> {
        self.step_percent.filter(|p| p.is_finite() && *p != self.derived_step_percent(steps_per_beat))
    }

    /// Fold a `beatStep` past the end of its beat into the following beats:
    /// beat 1 step 6 at 4 steps per beat is beat 2 step 2.
    /// A beat past the last a file may hold is reported at `at` and left at 0.
    pub(crate) fn wrap_grid_position(&mut self, steps_per_beat: i32, at: &str, issues: &mut Vec<Issue>) {
        if steps_per_beat > 0 && self.step >= steps_per_beat {
            self.beat += self.step / steps_per_beat;
            self.step %= steps_per_beat;
        }
        if self.beat > MAX_LOADED_BEAT_COUNT {
            let message = format!("a note at beat {}, past {MAX_LOADED_BEAT_COUNT}: put in the first beat", self.beat);
            issues.push(Issue::new(at, message));
            self.beat = 0;
        }
    }
}

/// Decode a track's notes: compact arrays named by `note_keys`, or objects.
///
/// Header rule: distinct known keys (current or web-version), **in any
/// order**. The web version also required the keys in the order of its
/// table and otherwise kept the raw arrays, which it then wrote back as
/// garbage (`[[null]]`). The positional decode is unambiguous as long as
/// each key is known and appears once.
pub(crate) fn decode_notes(notes: &[Value], note_keys: Option<&Value>, at: &str, issues: &mut Vec<Issue>) -> Vec<Note> {
    let header = note_keys.map(|keys| parse_header(keys, at, issues));
    let mut decoded = Vec::with_capacity(notes.len());
    for (i, item) in notes.iter().enumerate() {
        let note_at = format!("{at}.notes[{i}]");
        match (item, &header) {
            (Value::Object(object), _) => {
                let mut note = Note::from_object(object, &note_at, issues);
                finish_arp(&mut note, &note_at, issues);
                decoded.push(note);
            }
            (Value::Array(values), Some(Some(keys))) => {
                if values.len() > keys.len() {
                    issues.push(Issue::new(&note_at, "more values than noteKeys, extra values ignored"));
                }
                let mut note = Note::default();
                for (key, value) in keys.iter().zip(values) {
                    note.set_or_report(key, value, &note_at, issues);
                }
                finish_arp(&mut note, &note_at, issues);
                decoded.push(note);
            }
            (Value::Array(_), Some(None)) => {} // header already reported
            (Value::Array(_), None) => {
                issues.push(Issue::new(note_at, "compact note without a noteKeys header, skipped"))
            }
            _ => issues.push(Issue::new(note_at, "note is neither an object nor an array, skipped")),
        }
    }
    decoded
}

/// Bring a decoded note's arpeggio up to date, and report what of it
/// cannot be played.
fn finish_arp(note: &mut Note, at: &str, issues: &mut Vec<Issue>) {
    upgrade_arp(&mut note.arp);
    if let Some(problem) = arp::problem(&note.arp) {
        issues.push(Issue::new(format!("{at}.arp"), problem));
    } else if !note.arp.is_null() && note.retrigger_count > arp::MAX_ARP_NOTES {
        let message = format!("an arpeggio plays {} notes at most ({})", arp::MAX_ARP_NOTES, note.retrigger_count);
        issues.push(Issue::new(format!("{at}.retriggerCount"), message));
    }
}

/// An arpeggio object's `mode` (the web version's key, older saves) is its `direction`.
pub fn upgrade_arp(arp: &mut Value) {
    if let Value::Object(object) = arp
        && !object.contains_key("direction")
        && let Some(mode) = object.remove("mode")
    {
        object.insert("direction", mode);
    }
}

/// The field a note key names: a table key, or `stepPercent`.
fn note_field(key: &str) -> Option<&'static str> {
    Note::canonical_key(key).or_else(|| (key == STEP_PERCENT_KEY).then_some(STEP_PERCENT_KEY))
}

/// The header keys, or `None` (reported) when they cannot name note fields.
fn parse_header(keys: &Value, at: &str, issues: &mut Vec<Issue>) -> Option<Vec<String>> {
    let at = format!("{at}.noteKeys");
    let Some(items) = keys.as_array() else {
        issues.push(Issue::new(at, "noteKeys is not an array, compact notes skipped"));
        return None;
    };
    let mut header: Vec<String> = Vec::with_capacity(items.len());
    for item in items {
        match item.as_str().map(|key| (key, note_field(key))) {
            Some((key, None)) => {
                issues.push(Issue::new(at, format!("unknown note key {key:?}, compact notes skipped")));
                return None;
            }
            // A web-version key and its current one name the same field.
            Some((key, Some(field))) if header.iter().any(|k| k == field) => {
                issues.push(Issue::new(at, format!("duplicate note key {key:?}, compact notes skipped")));
                return None;
            }
            Some((_, Some(field))) => header.push(field.to_owned()),
            None => {
                issues.push(Issue::new(at, "noteKeys holds a non-string, compact notes skipped"));
                return None;
            }
        }
    }
    Some(header)
}

/// Encode notes in the compact format: the header
/// lists, in key order, every key some note holds at a non-default value; each
/// note stops at its last non-default value. The keys of `ROUND_2D` are
/// rounded to 2 decimals. `stepPercent` comes last, held only by
/// the notes whose step at `steps_per_beat` cannot give it back.
pub(crate) fn encode_notes(notes: &[Note], steps_per_beat: i32) -> (Vec<Value>, Vec<Value>) {
    let defaults = Note::default().table_fields();
    let fields: Vec<_> = notes.iter().map(|note| rounded_fields(note.table_fields(), &defaults, &ROUND_2D)).collect();
    let used: Vec<usize> = (0..Note::KEYS.len()).filter(|&k| fields.iter().any(|note| !note[k].is_default)).collect();
    let percents: Vec<_> = notes.iter().map(|n| n.saved_step_percent(steps_per_beat)).collect();

    let mut header: Vec<Value> = used.iter().map(|&k| Value::from(Note::KEYS[k])).collect();
    if percents.iter().any(Option::is_some) {
        header.push(Value::from(STEP_PERCENT_KEY));
    }
    let encoded = fields
        .iter()
        .zip(&percents)
        .map(|(note, percent)| {
            let last = match percent {
                Some(_) => used.len(),
                None => used.iter().rposition(|&k| !note[k].is_default).map_or(0, |i| i + 1),
            };
            let mut values: Vec<Value> = used[..last].iter().map(|&k| note[k].value.clone()).collect();
            values.extend(percent.map(Value::from));
            Value::Array(values)
        })
        .collect();
    (header, encoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_ranges_name_note_settings() {
        assert!(VALUE_RANGES.iter().all(|(key, min, max)| Note::KEYS.contains(key) && min < max));
        assert_eq!(Note::value_range("prob"), Some((0.0, 1.0)), "an older spelling");
        assert_eq!(Note::value_range("pitch"), None);
    }
    use crate::json;

    fn decode(notes: &str, keys: Option<&str>) -> (Vec<Note>, Vec<Issue>) {
        let notes = json::parse(notes).unwrap();
        let keys = keys.map(|k| json::parse(k).unwrap());
        let mut issues = Vec::new();
        let decoded = decode_notes(notes.as_array().unwrap(), keys.as_ref(), "t", &mut issues);
        (decoded, issues)
    }

    fn encode(notes: &[Note]) -> String {
        let (header, encoded) = encode_notes(notes, 4);
        format!("{} {}", Value::Array(header), Value::Array(encoded))
    }

    #[test]
    fn key_order_is_the_compact_format_order() {
        assert_eq!(
            Note::KEYS,
            [
                "velocity",
                "beat",
                "step",
                "pitch",
                "pan",
                "cycle",
                "probability",
                "retriggerRate",
                "retriggerCount",
                "arp",
                "retriggerProbability",
                "retriggerFade",
                "euclideanPulses",
                "euclideanRotation",
                "cycleOffset",
                "arpScale",
                "arpDirection",
                "lengthSteps",
                "shiftSteps",
                "filterLock",
                "reverbLock",
                "delayLock",
            ]
        );
    }

    #[test]
    fn decodes_compact_notes() {
        let (notes, issues) =
            decode("[[0.4], [0.9, 1], [0.35, 2, 2, -3]]", Some(r#"["velocity","beat","beatStep","pitch"]"#));
        assert!(issues.is_empty());
        assert_eq!(notes[0], Note { velocity: 0.4, ..Note::default() });
        assert_eq!(notes[2], Note { velocity: 0.35, beat: 2, step: 2, pitch: -3.0, ..Note::default() });
    }

    #[test]
    fn accepts_a_reordered_header() {
        let (notes, issues) = decode("[[1, 0.5]]", Some(r#"["beat","velocity"]"#));
        assert!(issues.is_empty());
        assert_eq!(notes[0], Note { beat: 1, velocity: 0.5, ..Note::default() });
    }

    #[test]
    fn rejects_unknown_or_duplicate_keys() {
        let (notes, issues) = decode("[[1]]", Some(r#"["steppc"]"#));
        assert!(notes.is_empty());
        assert_eq!(issues[0].message, "unknown note key \"steppc\", compact notes skipped");
        let (notes, _) = decode("[[1, 2]]", Some(r#"["beat","beat"]"#));
        assert!(notes.is_empty());
        // A web-version key and its current one name the same field.
        let (notes, _) = decode("[[0.5, 0.2]]", Some(r#"["prob","probability"]"#));
        assert!(notes.is_empty());
    }

    #[test]
    fn an_arpeggio_mode_becomes_its_direction() {
        let (notes, _) = decode(r#"[{"arp":{"intervals":[0,4],"mode":"down"}}]"#, None);
        assert_eq!(notes[0].arp.to_json(), r#"{"intervals":[0,4],"direction":"down"}"#);
    }

    #[test]
    fn reads_the_web_key_names() {
        let (notes, issues) = decode(
            r#"[[0.5, 4, 3, 2, "up"], {"rate": 2}]"#,
            Some(r#"["prob","rate","euclideanFill","pos","_arpType"]"#),
        );
        assert!(issues.is_empty());
        let expected = Note {
            probability: 0.5,
            retrigger_spacing: RetriggerSpacing::Eighths(4.0),
            euclidean_pulses: 3,
            cycle_offset: 2,
            arp_direction: Some(ArpDirection::Up),
            ..Note::default()
        };
        assert_eq!(notes[0], expected);
        assert_eq!(notes[1].retrigger_spacing, RetriggerSpacing::Eighths(2.0));
        assert_eq!(
            encode(&notes[..1]),
            r#"["probability","retriggerRate","euclideanPulses","cycleOffset","arpDirection"] [[0.5,4,3,2,"up"]]"#
        );
    }

    #[test]
    fn reports_wrong_types_and_keeps_defaults() {
        let (notes, issues) = decode(r#"[[2.5, "x"], {"velocity": null, "pos": 1}]"#, Some(r#"["beat","pitch"]"#));
        assert_eq!(notes[0], Note::default());
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].at, "t.notes[0].beat");
        assert_eq!(notes[1], Note { cycle_offset: 1, ..Note::default() });
    }

    #[test]
    fn encodes_the_compact_format() {
        let notes = [
            Note { velocity: 0.81234, beat: 1, step: 1, ..Note::default() },
            Note { beat: 3, step: 1, pitch: -2.5, probability: 0.3333, arp: Value::from("0,4,7"), ..Note::default() },
            Note::default(),
        ];
        assert_eq!(
            encode(&notes),
            r#"["velocity","beat","step","pitch","probability","arp"] [[0.81,1,1],[0.8,3,1,-2.5,0.33,"0,4,7"],[]]"#
        );
    }

    #[test]
    fn a_value_that_rounds_to_its_default_is_left_out() {
        let note = Note { velocity: 0.80234, shift_steps: -0.001, beat: 1, ..Note::default() };
        assert_eq!(encode(&[note]), r#"["beat"] [[1]]"#);
    }

    #[test]
    fn all_default_notes_keep_their_slot() {
        assert_eq!(encode(&[Note::default(), Note::default()]), "[] [[],[]]");
    }

    #[test]
    fn a_percent_is_saved_only_when_the_step_cannot_give_it_back() {
        // At 4 steps per beat, step 1 is 25 %: kept or derived, nothing to save.
        let derived = Note { step: 1, step_percent: Some(25.0), ..Note::default() };
        assert_eq!(encode(&[derived.clone(), Note::default()]), r#"["step"] [[1],[]]"#);
        // 38 % (step 3 of 8, brought down to 4) is held by its note only.
        let kept = Note { step: 2, step_percent: Some(38.0), ..Note::default() };
        let text = encode(&[Note { velocity: 1.0, ..Note::default() }, kept.clone()]);
        assert_eq!(text, r#"["velocity","step","stepPercent"] [[1],[0.8,2,38]]"#);
        let (notes, issues) = decode(r#"[[1],[0.8,2,38]]"#, Some(r#"["velocity","step","stepPercent"]"#));
        assert_eq!((notes[1].clone(), issues), (kept, vec![]));
        let (notes, _) = decode(r#"[{"step":2,"stepPercent":38}]"#, None);
        assert_eq!(notes[0].step_percent, Some(38.0), "object form too");
    }

    #[test]
    fn a_percent_out_of_the_beat_is_reported() {
        let (notes, issues) = decode(r#"[[2,100],[2,"x"]]"#, Some(r#"["step","stepPercent"]"#));
        assert!(notes.iter().all(|n| n.step_percent.is_none()));
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].at, "t.notes[0].stepPercent");
    }

    #[test]
    fn grid_wrap_adds_whole_beats() {
        let mut note = Note { beat: 1, step: 6, ..Note::default() };
        note.wrap_grid_position(4, "notes", &mut Vec::new());
        assert_eq!((note.beat, note.step), (2, 2));
        note.wrap_grid_position(0, "notes", &mut Vec::new());
        assert_eq!((note.beat, note.step), (2, 2));
    }

    #[test]
    fn a_lock_is_held_within_its_range_and_none_without_one() {
        let locks = |lock: Option<f64>| {
            let note = Note { reverb_lock: lock, delay_lock: lock, ..Note::default() };
            [note.lock_reverb_mix(), note.lock_delay_mix()]
        };
        assert_eq!(locks(Some(0.4)), [Some(0.4); 2]);
        assert_eq!(locks(Some(3.0)), [Some(1.0); 2]);
        assert_eq!(locks(Some(f64::NAN)), [None; 2]);
        assert_eq!(locks(None), [None; 2]);
    }
}
