//! Perform mode played by itself: for each loop of a pattern with
//! `autoPerform`, the moves of that loop ([`LoopVariation`]) drawn from where
//! it falls in the song form. The notes stay as written.
//!
//! - **break** section: the drop (kick and bass out);
//! - **intro**, first half: the melodic tracks wait; **outro**, second half: the kick is gone;
//! - the last loop before a new section: a filter sweep, then a fill, an echo
//!   or the first beat repeated on the last;
//! - the other loops: now and then a secondary drum muted, or a track crushed
//!   or saturated, and now and then the notes reworked by one of
//!   [`Trigger::NOTE_TRIGGERS`] (a swap, an octave, half time...), for the loop.
//!
//! How often follows the pattern's Variation macro (none at 0). A locked
//! track never moves. The same pattern and loop draw the same moves: an export
//! plays what was heard.

use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::json::Value;
use ordrumbox_core::pattern_engine::pattern_pass_ticks;
use ordrumbox_core::pattern_macros::MACRO_MAX;
use ordrumbox_core::{AutomationTarget, LoopVariation, Move, Pattern, Rng, Trigger};

use super::auto::PATTERN_SEED;
use super::structure::{Section, SectionElement};

/// The pattern key that turns Perform mode on.
pub const PERFORM_KEY: &str = "autoPerform";

/// The chance of a sweep before a new section, at no variation and at full.
const SWEEP_CHANCE: (f64, f64) = (0.5, 1.0);
/// The chance, at full variation, of a secondary drum muted for a loop.
const MUTE_CHANCE: f64 = 0.3;
/// The chance, at full variation, of a track crushed or saturated for a loop.
const COLOR_CHANCE: f64 = 0.15;
/// The level of a loop's bitcrush or saturation.
const COLOR_LEVEL: f64 = 0.5;
/// The chance, at full variation, of a loop inside a section reworking its notes.
const NOTE_CHANCE: f64 = 0.25;

/// The random streams of a loop, apart so that one drawing more leaves the
/// others as they were: the passing moves and the triggers before a new
/// section, the notes the triggers rework, the trigger reworking a loop's notes.
const LOOP_STREAM: u64 = 0;
const TRIGGER_STREAM: u64 = 1;
const NOTE_STREAM: u64 = 2;

/// Whether `pattern` plays in Perform mode.
#[must_use]
pub fn plays_perform(pattern: &Pattern) -> bool {
    pattern.extra.get(PERFORM_KEY).is_some_and(Value::is_true)
}

/// Perform mode on or off for `pattern`; whether it is on now.
pub fn toggle_perform(pattern: &mut Pattern) -> bool {
    let on = !plays_perform(pattern);
    pattern.extra.insert(PERFORM_KEY, Value::Bool(on));
    on
}

/// The moves of loop `index` of `pattern` in Perform mode, falling in
/// `element` of the song form; none when the mode is off.
#[must_use]
pub fn plan_loop(pattern: &Pattern, index: u64, element: &SectionElement) -> LoopVariation {
    let intensity = pattern.macros.variation / MACRO_MAX;
    if !plays_perform(pattern) || intensity <= 0.0 {
        return LoopVariation::new();
    }
    let mut variation = section_moves(pattern, element);
    let drawn = drawn_triggers(pattern, index, element, intensity);
    variation.append(Trigger::variation(&drawn, pattern, &mut trigger_rng(pattern, index)));
    if element.section != Section::Break && !element.is_last_loop_before_change {
        variation.append(passing_moves(pattern, intensity, &mut loop_rng(pattern, index)));
    }
    variation.retain(|m| is_free(pattern, m));
    variation
}

/// The triggers loop `index` of `pattern` plays by itself in Perform mode,
/// falling in `element` of the song form: those of [`plan_loop`] that move
/// a track, in the order drawn. Their buttons light as if pressed.
#[must_use]
pub fn plan_triggers(pattern: &Pattern, index: u64, element: &SectionElement) -> Vec<Trigger> {
    let intensity = pattern.macros.variation / MACRO_MAX;
    if !plays_perform(pattern) || intensity <= 0.0 {
        return Vec::new();
    }
    let mut triggers = drawn_triggers(pattern, index, element, intensity);
    if element.section == Section::Break {
        triggers.insert(0, Trigger::Drop);
    }
    triggers.retain(|trigger| {
        let moves = Trigger::variation(&[*trigger], pattern, &mut trigger_rng(pattern, index));
        moves.moves().iter().any(|m| is_free(pattern, m))
    });
    triggers
}

/// The triggers drawn for loop `index`: before a new section (a break
/// aside), a sweep, then a fill, an echo or a repeat; inside a section, now
/// and then one that reworks the notes. A break's drop is not drawn.
fn drawn_triggers(pattern: &Pattern, index: u64, element: &SectionElement, intensity: f64) -> Vec<Trigger> {
    let mut triggers = Vec::new();
    if element.section == Section::Break {
        return triggers;
    }
    if !element.is_last_loop_before_change {
        let mut rng = seeded_rng(pattern, index, NOTE_STREAM);
        if rng.chance(NOTE_CHANCE * intensity) {
            triggers.extend(rng.pick(&Trigger::NOTE_TRIGGERS).copied());
        }
        return triggers;
    }
    let mut rng = loop_rng(pattern, index);
    let (low, high) = SWEEP_CHANCE;
    if rng.chance(low + (high - low) * intensity) {
        triggers.push(Trigger::Sweep);
    }
    if rng.chance(intensity) {
        triggers.push(Trigger::Fill);
    } else if rng.chance(intensity) {
        triggers.push(Trigger::Echo);
    } else if rng.chance(intensity) {
        triggers.push(Trigger::Repeat);
    }
    triggers
}

/// Whether `m` moves a track that is not locked.
fn is_free(pattern: &Pattern, m: &Move) -> bool {
    pattern.tracks.get(m.track_index()).is_some_and(|t| !t.compose_lock)
}

/// What the section itself asks: the drop of a break, the intro's entry, the outro's exit.
fn section_moves(pattern: &Pattern, element: &SectionElement) -> LoopVariation {
    let mut variation = LoopVariation::new();
    let second_half = element.loop_in_element * 2 >= element.element_loop_count;
    let whole = 0..pattern_pass_ticks(pattern);
    let wanted = |family: InstrumentFamily| match element.section {
        Section::Intro => !second_half && family.is_melodic(),
        Section::Outro => second_half && family == InstrumentFamily::Kick,
        _ => false,
    };
    if element.section == Section::Break {
        // A drop draws nothing.
        Trigger::Drop.add_to(pattern, &mut Rng::new(0), &mut variation);
    }
    for (t, track) in pattern.tracks.iter().enumerate() {
        if wanted(instrument_family(&track.name)) {
            variation.push(Move::mute(t, whole.clone()));
        }
    }
    variation
}

/// A loop inside a section: now and then a secondary drum out, or a track coloured.
fn passing_moves(pattern: &Pattern, intensity: f64, rng: &mut Rng) -> LoopVariation {
    let mut variation = LoopVariation::new();
    let whole = 0..pattern_pass_ticks(pattern);
    let tracks_of = |keep: fn(InstrumentFamily) -> bool| -> Vec<usize> {
        let free = pattern.tracks.iter().enumerate().filter(|(_, t)| !t.compose_lock && !t.notes.is_empty());
        free.filter(|(_, t)| keep(instrument_family(&t.name))).map(|(i, _)| i).collect()
    };
    if rng.chance(MUTE_CHANCE * intensity)
        && let Some(&t) = rng.pick(&tracks_of(InstrumentFamily::is_secondary_drum))
    {
        variation.push(Move::mute(t, whole.clone()));
    }
    if rng.chance(COLOR_CHANCE * intensity)
        && let Some(&t) = rng.pick(&tracks_of(|family| family != InstrumentFamily::Kick))
    {
        let target = if rng.chance(0.5) { AutomationTarget::Bitcrush } else { AutomationTarget::Saturation };
        if let Some(colour) = Move::level(t, whole, target, COLOR_LEVEL, COLOR_LEVEL) {
            variation.push(colour);
        }
    }
    variation
}

/// The random source of loop `index` of `pattern`.
fn loop_rng(pattern: &Pattern, index: u64) -> Rng {
    seeded_rng(pattern, index, LOOP_STREAM)
}

/// The random source of the notes the triggers of loop `index` of `pattern`
/// rework (the pairs of a swap, the drum a double plays on...), by hand or
/// by itself.
#[must_use]
pub fn trigger_rng(pattern: &Pattern, index: u64) -> Rng {
    seeded_rng(pattern, index, TRIGGER_STREAM)
}

/// The FNV-1a hash of `text`: a seed from a pattern's id.
fn fnv1a(text: &str) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x100_0000_01b3;
    text.bytes().fold(OFFSET_BASIS, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(PRIME))
}

/// Random stream `stream` of loop `index` of `pattern`: from its seed when it
/// has one, else its id, with the loop. The same loop draws the same.
fn seeded_rng(pattern: &Pattern, index: u64, stream: u64) -> Rng {
    let seed = pattern.extra.get(PATTERN_SEED).and_then(Value::as_f64).filter(|s| *s >= 1.0).map_or_else(
        || fnv1a(&pattern.id),
        // A seed is a whole number below 2^32 (`SEED_RANGE`): kept exactly.
        |s| s as u64,
    );
    Rng::new(seed.wrapping_mul(1_000_003).wrapping_add(index) ^ stream.wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::Structure;
    use ordrumbox_core::steps::TICK;
    use ordrumbox_core::{Library, MoveKind};

    /// Kick, snare, hat, perc and bass, each with a note, in Perform mode.
    fn pattern(extra: &str) -> Pattern {
        let text = format!(
            r#"{{"patterns":[{{"name":"p","beatCount":4,"autoPerform":true{extra},"tracks":[
                {{"name":"KICK","notes":[{{}}]}},{{"name":"SNARE","notes":[{{}}]}},{{"name":"CHH","notes":[{{}}]}},
                {{"name":"PERC","notes":[{{}}]}},{{"name":"BASS","notes":[{{}}]}}]}}]}}"#
        );
        Library::parse(&text).unwrap().0.patterns[0].clone()
    }

    fn element(section: Section, loop_in_element: u64, element_loop_count: u64) -> SectionElement {
        SectionElement {
            section,
            number: 1,
            loop_in_element,
            is_last_loop_before_change: loop_in_element + 1 == element_loop_count,
            element_loop_count,
        }
    }

    fn muted(variation: &LoopVariation) -> Vec<usize> {
        variation.moves().iter().filter(|m| m.kind() == MoveKind::Mute).map(Move::track_index).collect()
    }

    #[test]
    fn off_or_without_variation_nothing_moves() {
        let mut off = pattern("");
        toggle_perform(&mut off);
        assert!(!plays_perform(&off));
        assert!(plan_loop(&off, 0, &element(Section::Break, 0, 1)).is_empty());
        let still = pattern(r#","composeVariation":0"#);
        assert!(plan_loop(&still, 0, &element(Section::Break, 0, 1)).is_empty());
    }

    #[test]
    fn a_break_section_drops_the_kick_and_the_bass() {
        assert_eq!(muted(&plan_loop(&pattern(""), 0, &element(Section::Break, 0, 1))), [0, 4]);
    }

    #[test]
    fn the_intro_holds_the_melodic_tracks_back_then_lets_them_in() {
        let p = pattern("");
        assert!(muted(&plan_loop(&p, 0, &element(Section::Intro, 0, 4))).contains(&4), "the bass waits");
        assert!(!muted(&plan_loop(&p, 2, &element(Section::Intro, 2, 4))).contains(&4));
    }

    #[test]
    fn the_last_loop_of_a_section_sweeps_then_fills_at_full_variation() {
        let p = pattern(r#","composeVariation":100"#);
        let variation = plan_loop(&p, 7, &element(Section::Chorus, 7, 8));
        let sweeps = variation.moves().iter().filter(|m| matches!(m.kind(), MoveKind::Level { .. })).count();
        assert!(sweeps > 0, "a sweep, sure at full variation");
        assert!(variation.is_rolled_at(1, 4 * TICK - 1), "and the snare's fill on the last beat");
    }

    #[test]
    fn the_triggers_drawn_are_those_the_loop_plays() {
        let p = pattern(r#","composeVariation":100"#);
        let last = element(Section::Chorus, 7, 8);
        let triggers = plan_triggers(&p, 7, &last);
        assert_eq!(triggers.first(), Some(&Trigger::Sweep), "a sweep, sure at full variation");
        let mut expected = section_moves(&p, &last);
        expected.append(Trigger::variation(&triggers, &p, &mut trigger_rng(&p, 7)));
        assert_eq!(plan_loop(&p, 7, &last), expected);
        assert_eq!(plan_triggers(&p, 0, &element(Section::Break, 0, 1)), [Trigger::Drop]);
        let mut off = p.clone();
        toggle_perform(&mut off);
        assert!(plan_triggers(&off, 7, &last).is_empty());
    }

    #[test]
    fn inside_a_section_a_loop_now_and_then_reworks_its_notes() {
        let p = pattern(r#","composeVariation":100"#);
        let drawn: Vec<Vec<Trigger>> = (0..64).map(|i| plan_triggers(&p, i, &element(Section::Chorus, 3, 8))).collect();
        assert!(drawn.iter().all(|t| t.len() <= 1 && t.iter().all(|t| Trigger::NOTE_TRIGGERS.contains(t))));
        let reworked = drawn.iter().filter(|t| !t.is_empty()).count();
        assert!((4..32).contains(&reworked), "about a loop in four: {reworked}");
        let still = pattern(r#","composeVariation":0"#);
        assert!((0..64).all(|i| plan_triggers(&still, i, &element(Section::Chorus, 3, 8)).is_empty()));
    }

    #[test]
    fn a_trigger_on_locked_tracks_only_is_not_drawn() {
        let mut p = pattern("");
        p.tracks[0].compose_lock = true;
        p.tracks[4].compose_lock = true;
        assert!(plan_triggers(&p, 0, &element(Section::Break, 0, 1)).is_empty(), "no drop without kick and bass");
    }

    #[test]
    fn a_locked_track_never_moves() {
        let mut p = pattern("");
        p.tracks[0].compose_lock = true;
        let variation = plan_loop(&p, 0, &element(Section::Break, 0, 1));
        assert_eq!(muted(&variation), [4]);
    }

    #[test]
    fn the_same_loop_draws_the_same_moves_and_stays_in_the_pattern() {
        let p = pattern(r#","composeVariation":100"#);
        let structure = Structure::default();
        let ticks = 4 * TICK;
        for index in 0..structure.loop_count() * 2 {
            let element = structure.element(index);
            let variation = plan_loop(&p, index, &element);
            assert_eq!(variation, plan_loop(&p, index, &element), "loop {index}");
            for m in variation.moves() {
                assert!(m.track_index() < p.tracks.len() && m.ticks().end <= ticks && !m.ticks().is_empty());
            }
            let kick_and_bass = variation.is_muted_at(0, 0) && variation.is_muted_at(4, 0);
            assert!(!kick_and_bass || element.section == Section::Break, "loop {index}: kick and bass out together");
        }
    }

    #[test]
    fn inside_a_section_a_loop_now_and_then_mutes_a_secondary_drum_that_plays() {
        let mut p = pattern(r#","composeVariation":100"#);
        p.tracks[2].notes.clear();
        let is_muted: Vec<Vec<usize>> =
            (0..64).map(|i| muted(&plan_loop(&p, i, &element(Section::Chorus, 3, 8)))).collect();
        let count = is_muted.iter().filter(|m| m.contains(&3)).count();
        assert!((8..32).contains(&count), "about three loops in ten: {count}");
        assert!(is_muted.iter().all(|m| !m.contains(&2)), "the hat has no note to mute");
    }

    #[test]
    fn a_pattern_without_a_seed_draws_from_its_id() {
        let p = pattern(r#","composeVariation":100"#);
        let other = Pattern { id: "other".into(), ..p.clone() };
        let drawn =
            |p: &Pattern| -> Vec<_> { (0..64).map(|i| plan_triggers(p, i, &element(Section::Chorus, 3, 8))).collect() };
        assert_eq!(drawn(&p), drawn(&p.clone()));
        assert_ne!(drawn(&p), drawn(&other));
    }
}
