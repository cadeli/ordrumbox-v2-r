//! Whole patterns and auto mode: a pattern generated, its lines drawn again
//! at each loop start, and the ♫ Drum / Bass / Chords buttons.
//!
//! A pattern remembers its generation in three saved keys: `autoGenre` (its
//! style, a key of `styles.json` or a tag the library taught), `autoKeyOffset`
//! (semitones) and `autoScale`. The drum lines come from the style
//! (`crate::compose`), the bass and chord lines from the melodic generators.
//! How a track in auto mode moves loop after loop is `auto_mode.rs`.

use ordrumbox_core::Rng;
use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::json::Value;
use ordrumbox_core::names::same_name;
use ordrumbox_core::num::{round2, whole, wrap};
use ordrumbox_core::track::MAX_TRACKS;
use ordrumbox_core::{Groove, Pattern, Scales, Style, Styles, Track};

use super::melodic;
use super::structure::{Section, SectionHarmony, Structure, random_key_offset, random_scale, section_harmony};
use crate::compose;

/// The pattern's style key (in `Pattern::extra`).
pub const STYLE_KEY: &str = "autoGenre";
/// The synth preset of a generated bass track: it plays a sample until the
/// track is switched to the synth, then this preset.
pub const BASS_PRESET: &str = "BASS_SQUARE";
/// The synth preset of a CHORDS track the ♫ Chords button adds.
pub(super) const CHORDS_PRESET: &str = "PIANO";
/// The key of a pattern whose tracks all regenerate as it plays.
pub(super) const AUTO_GEN: &str = "autoGen";
/// Steps a beat of a generated melodic line: 16ths.
pub(super) const MELODIC_STEPS_PER_BEAT: i32 = 4;
/// The volume of the BASS track a generated pattern gets when it has none.
const ADDED_BASS_VOLUME: f64 = 0.5;
/// The volume of the BASS or CHORDS track the ♫ Bass and ♫ Chords buttons
/// add.
pub(super) const ADDED_MELODIC_VOLUME: f64 = 0.8;
/// The pattern's key, in semitones, and its scale (in `Pattern::extra`).
const KEY_OFFSET: &str = "autoKeyOffset";
const SCALE: &str = "autoScale";
/// The seed a pattern's lines are drawn from (♫ draws a new one, the macros keep it).
pub(super) const PATTERN_SEED: &str = "composeSeed";
/// Seeds are drawn below this (whole numbers a JSON file keeps exactly).
const SEED_RANGE: f64 = 4_294_967_296.0;
/// The variant a melodic track plays when its style names none.
const BASS_VARIANT: &str = "basic";
const CHORD_VARIANT: &str = "chordStab";

/// Tonal centre and scale a melodic line plays in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Harmony {
    /// Semitones.
    pub root: f64,
    /// A scale name; `None`: the variant's own.
    pub scale: Option<String>,
}

/// Choices `generate_pattern` may be given instead of drawing them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// A style name; `None`: the pattern's own, else a drawn one.
    pub style: Option<String>,
    pub key_offset: Option<f64>,
    pub scale: Option<String>,
}

impl Options {
    /// Style `style` (`None`: the pattern's own, else a drawn one), the rest drawn.
    #[must_use]
    pub fn in_style(style: Option<&str>) -> Self {
        Self { style: style.map(str::to_owned), ..Self::default() }
    }
}

/// What generates: the scales, the styles and the random source.
#[derive(Debug)]
pub struct AutoGenerator<'a> {
    pub(super) scales: &'a Scales,
    pub(super) styles: &'a Styles,
    pub(super) rng: &'a mut Rng,
    structure: Structure,
    /// The tempo drawn in the style of the last pattern made, for the
    /// library to play at: a pattern has none of its own.
    tempo: Option<f64>,
}

impl<'a> AutoGenerator<'a> {
    pub fn new(scales: &'a Scales, styles: &'a Styles, rng: &'a mut Rng) -> Self {
        Self { scales, styles, rng, structure: Structure::default(), tempo: None }
    }

    /// The tempo drawn in the style of the last pattern made, if one was.
    #[must_use]
    pub fn tempo(&self) -> Option<f64> {
        self.tempo
    }

    /// The song structure the generator plays through.
    pub(super) fn structure(&self) -> &Structure {
        &self.structure
    }

    pub(super) fn random(&mut self) -> f64 {
        self.rng.next_f64()
    }

    /// Draw a tempo in the range of `style`, whole BPM, into [`Self::tempo`].
    fn draw_tempo(&mut self, style: &Style) {
        let (low, high) = style.tempo;
        self.tempo = Some((low + self.random() * (high - low)).round());
    }

    /// The style `name` (through its aliases), or one with no part of that name.
    pub fn style(&self, name: &str) -> Style {
        self.styles.get(name).cloned().unwrap_or_else(|| Style::neutral(&name.to_lowercase()))
    }

    /// A style drawn among the loaded ones.
    fn random_style_name(&mut self) -> String {
        self.styles.drawn_name(self.rng).map_or_else(String::new, str::to_owned)
    }

    /// A random source for `compose`: the track's seed, else one draw.
    pub(super) fn line_rng(&mut self, track: &Track, salt: u64) -> Rng {
        compose::line_rng(track, salt, self.rng)
    }
}

/// A pattern-level key; null counts as missing.
fn pattern_value<'p>(pattern: &'p Pattern, key: &str) -> Option<&'p Value> {
    pattern.extra.get(key).filter(|v| !v.is_null())
}

/// The name of `pattern`'s style, if it has one (an empty name is none).
#[must_use]
pub fn pattern_style_name(pattern: &Pattern) -> Option<String> {
    pattern_value(pattern, STYLE_KEY).and_then(Value::to_text).filter(|g| !g.is_empty())
}

/// The style of `pattern`: its own, else a drawn one (written to it).
pub(super) fn pattern_style(g: &mut AutoGenerator<'_>, pattern: &mut Pattern) -> Style {
    let name = match pattern_style_name(pattern) {
        Some(name) => name,
        None => {
            let name = g.random_style_name();
            pattern.extra.insert(STYLE_KEY, Value::from(name.as_str()));
            name
        }
    };
    g.style(&name)
}

/// The section harmony moved to the pattern's key, in its scale.
pub(super) fn pattern_harmony(pattern: &Pattern, style: &Style, section: Section, loop_in_element: u64) -> Harmony {
    let SectionHarmony { root, scale } = section_harmony(&style.progression, section, loop_in_element);
    let scale = pattern_scale(pattern).unwrap_or(scale);
    Harmony { root: wrap(root + pattern_key(pattern), 12.0), scale: Some(scale) }
}

/// A random density for a melodic line: bass near full, chords vary more.
pub(super) fn random_density(g: &mut AutoGenerator<'_>, track: &Track) -> f64 {
    let is_bass = instrument_family(&track.name) == InstrumentFamily::Bass;
    let (min, max) = if is_bass { (0.85, 1.05) } else { (0.6, 1.2) };
    round2(min + g.random() * (max - min))
}

/// The highest swing a style puts on a melodic track.
const MAX_STYLE_SWING: f64 = 0.45;

/// The style's swing on a melodic track, ±0.08 when it swings at all.
fn apply_style_swing(g: &mut AutoGenerator<'_>, track: &mut Track, style: &Style) {
    if !Groove::is_generated(track.groove.as_ref()) {
        return; // a groove of the user's own
    }
    let jitter = (g.random() * 2.0 - 1.0) * 0.08;
    let amount = if style.swing_amount > 0.0 { style.swing_amount + jitter } else { 0.0 };
    track.groove_amount = round2(amount.clamp(0.0, MAX_STYLE_SWING));
    track.groove = Groove::track_swing(style.swing_resolution, track.groove_amount);
}

/// The variation amounts of a generated track, when it has
/// none yet; once set they are the track's (Var Hits, Var Notes). A drum line
/// is a written rhythm, its variation an ornament; a bass or chord line plays
/// as written until its section ends.
pub(super) fn apply_variation(g: &mut AutoGenerator<'_>, track: &mut Track, kind: InstrumentFamily) {
    // A drum track draws its amount every time, so the lines after it draw
    // the same whether it had one or not.
    let draw = if kind.is_melodic() { 0.0 } else { g.random() };
    if track.auto_hit_variation.is_none() {
        let amount = if kind.is_melodic() { 0.0 } else { 12.0 + (draw * 14.0).floor() };
        track.auto_hit_variation = Some(amount);
    }
    if track.auto_note_variation.is_none() {
        track.auto_note_variation = Some(0.0);
    }
}

/// The variant a melodic track of `style` plays: its own `auto_variant`, else
/// one of the style's (the first when `draw` is off, so a line keeps its
/// character through the loops).
pub(super) fn melodic_variant(g: &mut AutoGenerator<'_>, style: &Style, track: &Track, draw: bool) -> String {
    if !track.auto_variant.is_empty() {
        return track.auto_variant.clone();
    }
    let kind = instrument_family(&track.name);
    let variants = style.melodic_variants(&track.name);
    let variants = if variants.is_empty() {
        let key = if kind == InstrumentFamily::Bass { InstrumentFamily::Bass } else { InstrumentFamily::Piano }.name();
        style.melodic_variants(key)
    } else {
        variants
    };
    let fallback = if kind == InstrumentFamily::Bass { BASS_VARIANT } else { CHORD_VARIANT };
    if variants.is_empty() {
        return fallback.to_owned();
    }
    let chosen = if draw { g.rng.pick(variants) } else { variants.first() };
    chosen.map_or_else(|| fallback.to_owned(), Clone::clone)
}

/// A melodic track generated: a new line with variant `variant`,
/// after its swing and variation are picked.
pub fn generate_track(
    g: &mut AutoGenerator<'_>,
    pattern: &mut Pattern,
    t: usize,
    variant: &str,
    density: f64,
    harmony: &Harmony,
) {
    let style = g.style(&pattern_style_name(pattern).unwrap_or_default());
    let Some(kind) = pattern.tracks.get(t).map(|track| instrument_family(&track.name)) else { return };
    if kind.is_drum() {
        return drum_tracks(g, pattern, &style, &[t], 1.0);
    }
    apply_style_swing(g, &mut pattern.tracks[t], &style);
    apply_variation(g, &mut pattern.tracks[t], kind);
    instrument_line(g, pattern, t, kind, Some(variant), density, harmony);
}

/// The line of instrument `kind` for track `t` of `pattern`: a drum line
/// from the pattern's style, a bass or chord line from its generator
/// (PIANO and ORGAN as melodies), variant `variant`
/// (random when `None` or unknown) at `density`.
pub fn instrument_line(
    g: &mut AutoGenerator<'_>,
    pattern: &mut Pattern,
    t: usize,
    kind: InstrumentFamily,
    variant: Option<&str>,
    density: f64,
    harmony: &Harmony,
) {
    let scales = g.scales;
    match kind {
        InstrumentFamily::Piano | InstrumentFamily::Organ => {
            melodic::melody(pattern, t, variant, density, harmony, scales, g.rng)
        }
        InstrumentFamily::Bass => {
            if let Some(track) = pattern.tracks.get_mut(t) {
                melodic::bass(track, variant, density, harmony, scales, g.rng);
            }
        }
        _ => {
            let style = pattern_style(g, pattern);
            drum_tracks(g, pattern, &style, &[t], 1.0);
        }
    }
}

/// The track of `pattern` playing part `part` of `style`, other than `t`.
fn track_of_part(pattern: &Pattern, style: &Style, part: &str, t: usize) -> Option<usize> {
    let plays = |i: usize| style.part_for(&pattern.tracks[i].name).is_some_and(|(n, _)| n == part);
    (0..pattern.tracks.len()).find(|&i| i != t && plays(i))
}

/// The track a drum track of `style` couples to.
pub(super) fn partner_of(pattern: &Pattern, style: &Style, t: usize) -> Option<usize> {
    let (_, part) = style.part_for(&pattern.tracks[t].name)?;
    track_of_part(pattern, style, part.coupling_to.as_deref()?, t)
}

/// The order the drum tracks `tracks` are generated in: a track after the
/// one it couples to (kick and snare first otherwise).
fn generation_order(pattern: &Pattern, style: &Style, tracks: &[usize]) -> Vec<usize> {
    let rank = |t: usize| match instrument_family(&pattern.tracks[t].name) {
        InstrumentFamily::Kick => 0,
        InstrumentFamily::Snare => 1,
        _ => 2,
    };
    let mut left: Vec<usize> = tracks.to_vec();
    left.sort_by_key(|&t| rank(t));
    let mut order = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let ready =
            left.iter().position(|&t| partner_of(pattern, style, t).is_none_or(|p| !left.contains(&p))).unwrap_or(0);
        order.push(left.remove(ready));
    }
    order
}

/// New lines on the drum tracks `tracks` of `pattern` for `style` under the
/// pattern's macros, their hits scaled by `factor`; a track the style has no
/// part for is left empty, a locked track as it is.
pub(super) fn drum_tracks(
    g: &mut AutoGenerator<'_>,
    pattern: &mut Pattern,
    style: &Style,
    tracks: &[usize],
    factor: f64,
) {
    let macros = pattern.macros;
    for t in generation_order(pattern, style, tracks) {
        if pattern.tracks[t].compose_lock {
            continue;
        }
        let partner = partner_of(pattern, style, t).map(|p| pattern.tracks[p].clone());
        let mut rng = g.line_rng(&pattern.tracks[t], 0);
        let track = &mut pattern.tracks[t];
        if style.part_for(&track.name).is_none() {
            track.notes.clear();
            continue;
        }
        compose::drum_line(track, style, macros, partner.as_ref(), factor, &mut rng);
        let kind = instrument_family(&track.name);
        apply_variation(g, &mut pattern.tracks[t], kind);
    }
}

/// A pattern made in a style (given, the pattern's, or drawn), a key and
/// scale (kept when the pattern has them). An empty pattern gets the style's
/// tracks (a drum part sometimes left out, by its chance), meter and tempo
/// (in [`AutoGenerator::tempo`]);
/// an existing one new lines for its drum tracks (empty for those the style
/// has no part for) and for the melodic tracks the style names. A BASS
/// track (empty) is added when there is none and room for it.
pub fn generate_pattern(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, options: &Options) {
    let style = chosen_style(g, pattern, options);
    pattern.extra.insert(STYLE_KEY, Value::from(style.name.as_str()));
    settle_key_and_scale(g, pattern, options);
    let first = g.structure.element(0);
    let harmony = pattern_harmony(pattern, &style, first.section, first.loop_in_element);

    let melodic: Vec<usize> = if pattern.tracks.is_empty() {
        pattern.beat_count = style.beat_count;
        g.draw_tempo(&style);
        for name in &style.tracks {
            if !is_left_out(g, &style, name) {
                pattern.tracks.push(style_track(&style, name));
            }
        }
        (0..pattern.tracks.len()).filter(|&t| instrument_family(&pattern.tracks[t].name).is_melodic()).collect()
    } else {
        let named = |t: &Track| !style.melodic_variants(&t.name).is_empty();
        (0..pattern.tracks.len())
            .filter(|&t| instrument_family(&pattern.tracks[t].name).is_melodic() && named(&pattern.tracks[t]))
            .collect()
    };
    let melodic: Vec<usize> = melodic.into_iter().filter(|&t| !pattern.tracks[t].compose_lock).collect();
    let energy = pattern.macros.energy_factor();
    let drums = drum_places(pattern);
    drum_tracks(g, pattern, &style, &drums, 1.0);
    for t in melodic {
        let variant = melodic_variant(g, &style, &pattern.tracks[t], true);
        let density = random_density(g, &pattern.tracks[t]) * energy;
        generate_track(g, pattern, t, &variant, density, &harmony);
    }

    let has_bass = pattern.tracks.iter().any(|t| instrument_family(&t.name) == InstrumentFamily::Bass);
    if !has_bass && pattern.tracks.len() < MAX_TRACKS {
        let mut bass = Track::new(InstrumentFamily::Bass.name(), pattern.beat_count(), MELODIC_STEPS_PER_BEAT);
        bass.use_synth = false;
        bass.auto_assign = true;
        bass.synth_preset = Some(BASS_PRESET.into());
        bass.volume = ADDED_BASS_VOLUME;
        pattern.tracks.push(bass);
    }
}

/// New lines for the drum tracks of `pattern` in a style (given, the
/// pattern's, or drawn, then written to it), empty for those the style has no
/// part for; the melodic tracks stay as they are. An empty pattern gets the
/// style's drum tracks and meter.
pub(super) fn generate_drums(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, options: &Options) {
    let style = chosen_style(g, pattern, options);
    pattern.extra.insert(STYLE_KEY, Value::from(style.name.as_str()));
    if pattern.tracks.is_empty() {
        pattern.beat_count = style.beat_count;
        for name in style.tracks.iter().filter(|name| instrument_family(name).is_drum()) {
            if !is_left_out(g, &style, name) {
                pattern.tracks.push(style_track(&style, name));
            }
        }
    }
    let drums = drum_places(pattern);
    drum_tracks(g, pattern, &style, &drums, 1.0);
}

/// The places of the drum tracks of `pattern`.
fn drum_places(pattern: &Pattern) -> Vec<usize> {
    (0..pattern.tracks.len()).filter(|&t| instrument_family(&pattern.tracks[t].name).is_drum()).collect()
}

/// The style to make `pattern` in: the one `options` names, else the
/// pattern's, else a drawn one.
fn chosen_style(g: &mut AutoGenerator<'_>, pattern: &Pattern, options: &Options) -> Style {
    let name = options.style.clone().or_else(|| pattern_style_name(pattern)).unwrap_or_else(|| g.random_style_name());
    g.style(&name)
}

/// The key and the scale of `pattern`: those `options` give, else its own,
/// else drawn (the key first).
fn settle_key_and_scale(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, options: &Options) {
    if options.key_offset.is_some() || pattern_value(pattern, KEY_OFFSET).is_none() {
        let offset = options.key_offset.unwrap_or_else(|| random_key_offset(g.rng));
        pattern.extra.insert(KEY_OFFSET, Value::Number(offset));
    }
    if (options.scale.is_some() || pattern_value(pattern, SCALE).is_none())
        && let Some(scale) = options.scale.clone().or_else(|| random_scale(g.rng))
    {
        pattern.extra.insert(SCALE, Value::from(scale.as_str()));
    }
}

/// Whether track `name` of `style` is left out of a pattern made in it: a
/// drum part sometimes is, by its chance (a melodic track never).
fn is_left_out(g: &mut AutoGenerator<'_>, style: &Style, name: &str) -> bool {
    if !instrument_family(name).is_drum() {
        return false;
    }
    let chance = style.part_for(name).map_or(0.0, |(_, p)| p.chance);
    !g.rng.chance(chance)
}

/// A new track `name` of `style`: on its grid for a drum, on 16ths for a melodic line.
fn style_track(style: &Style, name: &str) -> Track {
    let steps_per_beat = if instrument_family(name).is_drum() { style.steps_per_beat } else { MELODIC_STEPS_PER_BEAT };
    Track::new(name, style.beat_count, steps_per_beat)
}

/// ♫: the pattern made again in a style (given, the pattern's, or drawn) —
/// its meter, tempo (in [`AutoGenerator::tempo`]) and tracks: a track the style names is kept with its
/// sound and settings and gets a new line, the others go; a locked track
/// stays as it is, its line included.
pub fn restyle_pattern(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, options: &Options) {
    let style = chosen_style(g, pattern, options);
    let mut old = std::mem::take(&mut pattern.tracks);
    pattern.beat_count = style.beat_count;
    g.draw_tempo(&style);
    for name in &style.tracks {
        if is_left_out(g, &style, name) {
            continue;
        }
        let track = match old.iter().position(|t| same_name(&t.name, name)) {
            Some(i) => {
                let mut track = old.remove(i);
                if !track.compose_lock {
                    track.notes.clear();
                    track.beat_count = style.beat_count;
                }
                track
            }
            None => style_track(&style, name),
        };
        pattern.tracks.push(track);
    }
    pattern.tracks.extend(old.into_iter().filter(|t| t.compose_lock));
    // The key and scale drawn here: the seed then draws the lines only.
    settle_key_and_scale(g, pattern, options);
    draw_seed(g, pattern);
    let options = Options { style: Some(style.name.clone()), ..options.clone() };
    seeded_lines(g, pattern, &options);
}

/// A new seed drawn for the lines of `pattern`.
fn draw_seed(g: &mut AutoGenerator<'_>, pattern: &mut Pattern) {
    let seed = (g.random() * SEED_RANGE).floor();
    pattern.extra.insert(PATTERN_SEED, Value::Number(seed));
}

/// The macros moved: the lines of `pattern` again from its seed, in its
/// style (a seed drawn first when it has none). The same settings make the
/// same lines.
pub fn recompose(g: &mut AutoGenerator<'_>, pattern: &mut Pattern) {
    if seed_of(pattern).is_none() {
        draw_seed(g, pattern);
    }
    seeded_lines(g, pattern, &Options::default());
}

/// The key of `pattern`'s generated lines: semitones above the section's
/// root, 0 when it has none.
#[must_use]
pub fn pattern_key(pattern: &Pattern) -> f64 {
    pattern_value(pattern, KEY_OFFSET).and_then(Value::to_number).unwrap_or(0.0)
}

/// The scale of `pattern`'s generated lines, when it has one of its own (else
/// each section's).
#[must_use]
pub fn pattern_scale(pattern: &Pattern) -> Option<String> {
    pattern_value(pattern, SCALE).and_then(Value::to_text).filter(|s| !s.is_empty())
}

/// The key of `pattern`'s generated lines set to `offset` semitones; its
/// notes stay as they are.
pub fn set_key(pattern: &mut Pattern, offset: f64) {
    pattern.extra.insert(KEY_OFFSET, Value::Number(offset));
}

/// The scale of `pattern`'s generated lines set to `scale`; its notes stay
/// as they are.
pub fn set_scale(pattern: &mut Pattern, scale: &str) {
    pattern.extra.insert(SCALE, Value::from(scale));
}

/// The style `pattern` is generated in set to `style` (`None`: none, the
/// next generation draws one); its notes stay as they are.
pub fn set_style(pattern: &mut Pattern, style: Option<&str>) {
    match style {
        Some(name) => pattern.extra.insert(STYLE_KEY, Value::from(name)),
        None => pattern.extra.remove(STYLE_KEY),
    };
}

/// The pattern's seed, if it has one: a whole number from 0.
fn seed_of(pattern: &Pattern) -> Option<u64> {
    pattern.extra.get(PATTERN_SEED).and_then(Value::as_f64).and_then(whole)
}

/// `generate_pattern` drawing from the pattern's seed (its callers write
/// one first: 0 is never drawn from in practice).
fn seeded_lines(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, options: &Options) {
    let seed = seed_of(pattern).unwrap_or(0);
    let mut rng = Rng::new(seed);
    generate_pattern(&mut AutoGenerator::new(g.scales, g.styles, &mut rng), pattern, options);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_scale_is_the_section_s_as_the_header_shows() {
        let style = Style::neutral("test");
        let mut pattern = Pattern::default();
        pattern.extra.insert(SCALE, Value::from(""));
        let section_scale = section_harmony(&style.progression, Section::Verse, 0).scale;
        assert_eq!(pattern_scale(&pattern), None);
        assert_eq!(pattern_harmony(&pattern, &style, Section::Verse, 0).scale, Some(section_scale));
        pattern.extra.insert(SCALE, Value::from("dorian"));
        assert_eq!(pattern_harmony(&pattern, &style, Section::Verse, 0).scale.as_deref(), Some("dorian"));
    }
}
