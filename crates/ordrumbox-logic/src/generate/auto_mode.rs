//! Auto mode: turned on and off (EVOLVE on a pattern, the drum, bass and
//! chord parts), and played; the parts written once (DRUMS, BASS, CHORDS),
//! ♫ on one track.
//! A track in auto mode (`auto`), or any track of a pattern with `autoGen`,
//! moves through a section of the song form: a new line at its start, the
//! drums varying loop after loop and filling at its end.

use super::auto::{
    ADDED_MELODIC_VOLUME, AUTO_GEN, AutoGenerator, BASS_PRESET, CHORDS_PRESET, Harmony, MELODIC_STEPS_PER_BEAT,
    Options, apply_variation, drum_tracks, generate_drums, generate_track, melodic_variant, partner_of,
    pattern_harmony, pattern_style, pattern_style_name, random_density,
};
use super::structure::{Section, SectionElement, SectionHarmony, section_harmony};
use crate::compose;
use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::json::Value;
use ordrumbox_core::{LineSeed, Macros, Pattern, Style, Track};

/// EVOLVE: every unlocked track of `pattern` in auto mode, or, when one is,
/// all of them out of it. Whether auto mode is now on; `None`, nothing done,
/// without an unlocked track.
pub fn toggle_auto(pattern: &mut Pattern) -> Option<bool> {
    let mut free: Vec<&mut Track> = pattern.tracks.iter_mut().filter(|t| !t.compose_lock).collect();
    let on = !free.is_empty() && !free.iter().any(|t| t.auto_mode);
    for track in &mut free {
        track.auto_mode = on;
    }
    (!free.is_empty()).then_some(on)
}

/// A new line seed from `draw` (0–1): 1 to [`LineSeed::MAX`] - 1, never
/// none; the draw's fraction is cut.
fn drawn_seed(draw: f64) -> LineSeed {
    LineSeed::new(1 + (draw * f64::from(LineSeed::MAX - 1)) as u32)
}

/// ♫ on one track: a new line for track `t` of `pattern` (in its style; a
/// new seed first when it has one); nothing on a locked track. A melodic
/// track plays one of its style's variants. Refused, the line kept, on a drum
/// track the style has no part for.
pub fn regenerate_track(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, t: usize) -> Result<(), String> {
    let Some(seeded) =
        pattern.tracks.get(t).filter(|t| !t.compose_lock).map(|track| track.compose_seed.get().is_some())
    else {
        return Ok(());
    };
    let seed = seeded.then(|| drawn_seed(g.random()));
    let style = pattern_style(g, pattern);
    let track = &mut pattern.tracks[t];
    let is_drum = instrument_family(&track.name).is_drum();
    if is_drum && style.part_for(&track.name).is_none() {
        return Err(format!("the style {} has no part for {}", style.name, track.name));
    }
    if let Some(seed) = seed {
        track.compose_seed = seed;
    }
    if is_drum {
        drum_tracks(g, pattern, &style, &[t], 1.0);
    } else {
        let first = g.structure().element(0);
        let harmony = pattern_harmony(pattern, &style, first.section, first.loop_in_element);
        let variant = melodic_variant(g, &style, &pattern.tracks[t], true);
        let density = random_density(g, &pattern.tracks[t]);
        generate_track(g, pattern, t, &variant, density, &harmony);
    }
    Ok(())
}

// ─── The ♫ buttons ───────────────────────────────────────────────────────────

/// When an unlocked track of the families `is_wanted` takes is in auto mode,
/// all of those leave it (`false`); otherwise `generate` runs (`true`).
fn toggle(
    pattern: &mut Pattern,
    is_wanted: impl Fn(InstrumentFamily) -> bool,
    generate: impl FnOnce(&mut Pattern),
) -> bool {
    let is_of_family = |t: &Track| !t.compose_lock && is_wanted(instrument_family(&t.name));
    if pattern.tracks.iter().any(|t| t.auto_mode && is_of_family(t)) {
        for track in pattern.tracks.iter_mut().filter(|t| is_of_family(t)) {
            track.auto_mode = false;
        }
        false
    } else {
        generate(pattern);
        true
    }
}

/// ♫ Drum: [`write_drums`] in the style of `options`, the drum tracks the
/// style plays in auto mode; or, when drums are in auto mode, auto mode
/// off. Whether generation is now on.
pub fn toggle_drums(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, options: &Options) -> bool {
    toggle(pattern, InstrumentFamily::is_drum, |pattern| {
        write_drums(g, pattern, options);
        let style = g.style(&pattern_style_name(pattern).unwrap_or_default());
        let is_free_drum = |t: &Track| !t.compose_lock && instrument_family(&t.name).is_drum();
        for track in pattern.tracks.iter_mut().filter(|t| is_free_drum(t)) {
            let plays = style.part_for(&track.name).is_some();
            track.auto_mode = plays;
        }
    })
}

/// DRUMS: new lines on the drum tracks in the style of `options` (else the
/// pattern's, else a drawn one), once: the melodic tracks and auto mode stay
/// as they are.
pub fn write_drums(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, options: &Options) {
    generate_drums(g, pattern, options);
}

/// The melodic parts a ♫ button drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MelodicKind {
    /// ♫ Bass.
    Bass,
    /// ♫ Chords.
    Chords,
}

impl MelodicKind {
    /// The family of the tracks it drives.
    #[must_use]
    pub fn family(self) -> InstrumentFamily {
        match self {
            Self::Bass => InstrumentFamily::Bass,
            Self::Chords => InstrumentFamily::Piano,
        }
    }

    /// Its name in messages and undo steps.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Bass => "bass",
            Self::Chords => "chords",
        }
    }

    /// The synth preset of the line.
    fn preset(self) -> &'static str {
        match self {
            Self::Bass => BASS_PRESET,
            Self::Chords => CHORDS_PRESET,
        }
    }
}

/// The first track of family `wanted` that generation may change.
fn free_track_of(pattern: &Pattern, wanted: InstrumentFamily) -> Option<usize> {
    pattern.tracks.iter().position(|t| !t.compose_lock && instrument_family(&t.name) == wanted)
}

/// ♫ Bass / ♫ Chords: the first unlocked BASS (PIANO) track in auto mode (created
/// by [`add_melodic_track`] when there is none); or auto mode off. Whether
/// generation is now on.
pub fn toggle_melodic(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, kind: MelodicKind) -> bool {
    let wanted = kind.family();
    toggle(
        pattern,
        |k| k == wanted,
        |pattern| {
            let t = free_track_of(pattern, wanted).unwrap_or_else(|| add_melodic_track(g, pattern, kind));
            let track = &mut pattern.tracks[t];
            track.auto_mode = true;
            // A line holds as written unless the track's amounts say otherwise.
            apply_variation(g, track, wanted);
        },
    )
}

/// BASS / CHORDS: a new line on the first unlocked BASS (PIANO) track, once
/// (auto mode stays as it is); the track created by [`add_melodic_track`]
/// when there is none.
pub fn write_melodic(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, kind: MelodicKind) -> Result<(), String> {
    match free_track_of(pattern, kind.family()) {
        Some(t) => regenerate_track(g, pattern, t),
        None => {
            add_melodic_track(g, pattern, kind);
            Ok(())
        }
    }
}

/// A new BASS (PIANO) track on the pattern's synth, with a first line in
/// the pattern's style; its index.
fn add_melodic_track(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, kind: MelodicKind) -> usize {
    let wanted = kind.family();
    let style = pattern_style(g, pattern);
    let first = g.structure().element(0);
    let SectionHarmony { root, scale } = section_harmony(&style.progression, first.section, first.loop_in_element);
    let mut track = Track::new(wanted.name(), pattern.beat_count(), MELODIC_STEPS_PER_BEAT);
    track.use_synth = true;
    track.auto_assign = false;
    track.synth_preset = Some(kind.preset().to_owned());
    track.volume = ADDED_MELODIC_VOLUME;
    let variant = melodic_variant(g, &style, &track, false);
    pattern.tracks.push(track);
    let t = pattern.tracks.len() - 1;
    generate_track(g, pattern, t, &variant, 1.0, &Harmony { root, scale: Some(scale) });
    t
}

// ─── Random track ────────────────────────────────────────────────────────────

/// How full a section plays (the melodic density, and
/// the share of its hits a drum line keeps).
fn section_density(section: Section) -> f64 {
    match section {
        Section::Intro => 0.4,
        Section::Verse => 0.7,
        Section::Chorus => 1.0,
        Section::Break => 0.2,
        Section::Bridge => 0.6,
        Section::Outro => 0.3,
    }
}

/// The share of its hits a drum line keeps in `section`: the section's
/// fullness, never under half (a drum line thins, it does not vanish).
fn section_hits(section: Section) -> f64 {
    0.5 + 0.5 * section_density(section)
}

/// The variation a drum track plays with (its own, else its part's, under
/// the macros): 0 when the style has no part for it.
fn drum_variation(track: &Track, style: &Style, macros: Macros) -> f64 {
    compose::track_settings(track, style, macros).map_or(0.0, |c| c.used.variation)
}

/// The line of track `t` for loop `index` of the song form.
/// A drum line: new at the start of a section, the style's fill on its last
/// loop, varied otherwise. A melodic line: new at the section's density.
/// A locked track stays as it is.
pub fn change_track(g: &mut AutoGenerator<'_>, index: u64, pattern: &mut Pattern, t: usize) {
    let Some(family) = pattern.tracks.get(t).filter(|t| !t.compose_lock).map(|track| instrument_family(&track.name))
    else {
        return;
    };
    let style = pattern_style(g, pattern);
    let macros = pattern.macros;
    let element = g.structure().element(index);
    if family.is_drum() {
        let track = &pattern.tracks[t];
        if element.loop_in_element == 0 || track.notes.is_empty() {
            drum_tracks(g, pattern, &style, &[t], section_hits(element.section));
            return;
        }
        let partner = partner_of(pattern, &style, t).map(|p| pattern.tracks[p].clone());
        let mut rng = g.line_rng(&pattern.tracks[t], index);
        let track = &mut pattern.tracks[t];
        if !(element.is_last_loop_before_change && compose::fill(track, &style, macros, &mut rng)) {
            compose::vary_line(track, &style, macros, partner.as_ref(), &mut rng);
        }
        return;
    }
    let track = &pattern.tracks[t];
    let density = track.auto_density.get().unwrap_or_else(|| section_density(element.section));
    let density = density * macros.energy_factor();
    let harmony = pattern_harmony(pattern, &style, element.section, element.loop_in_element);
    let variant = melodic_variant(g, &style, &pattern.tracks[t], false);
    pattern.tracks[t].notes.clear();
    generate_track(g, pattern, t, &variant, density, &harmony);
}

/// Whether a track gets a new line on this loop. Bass and chords hold
/// theirs through a section and change at its start; a drum line also moves
/// every loop it varies, and fills at the section's end; a track without a
/// line gets one. A locked track never moves.
fn line_moves(track: &Track, style: &Style, macros: Macros, element: &SectionElement) -> bool {
    let drum = instrument_family(&track.name).is_drum();
    let moving = drum && (element.is_last_loop_before_change || drum_variation(track, style, macros) > 0.0);
    !track.compose_lock && (element.loop_in_element == 0 || moving || track.notes.is_empty())
}

/// The player's loop start for loop `index`: the tracks in auto mode, or all
/// those of an `autoGen` pattern, whose line moves on this loop get a new one.
/// Whether any did.
pub fn run_loop(g: &mut AutoGenerator<'_>, pattern: &mut Pattern, index: u64) -> bool {
    let all = is_all_auto(pattern);
    let style = g.style(&pattern_style_name(pattern).unwrap_or_default());
    let element = g.structure().element(index);
    let macros = pattern.macros;
    let mut changed = false;
    for t in 0..pattern.tracks.len() {
        let track = &pattern.tracks[t];
        if (all || track.auto_mode) && line_moves(track, &style, macros, &element) {
            let before = pattern.tracks[t].notes.clone();
            change_track(g, index, pattern, t);
            changed |= pattern.tracks[t].notes != before;
        }
    }
    changed
}

/// Whether all the tracks of `pattern` regenerate as it plays ([`AUTO_GEN`]).
fn is_all_auto(pattern: &Pattern) -> bool {
    pattern.extra.get(AUTO_GEN).is_some_and(Value::is_true)
}

/// Whether a pattern's tracks regenerate as it plays.
pub fn plays_auto(pattern: &Pattern) -> bool {
    is_all_auto(pattern) || pattern.tracks.iter().any(|t| t.auto_mode)
}

#[cfg(test)]
mod tests {
    use super::super::table;
    use ordrumbox_core::json::Value;

    /// The numbers the auto mode reads from `generators.json`'s `random` table.
    #[test]
    fn the_random_table_holds_its_numbers() {
        let config = table("random");
        for key in ["densityMin", "densitySpread", "pitchMin", "pitchRange", "velocityMin", "velocitySpread"] {
            assert!(config.get(key).and_then(Value::as_f64).is_some(), "random.{key}");
        }
    }
}
