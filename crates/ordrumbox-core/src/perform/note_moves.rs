//! The moves of the triggers that rework the notes a loop plays, on the
//! step grid of each track:
//!
//! - **Octave**: every other note of the bass or of the lead an octave up;
//! - **Double**: each note of a drum (the kick aside) doubled half a step later, softer;
//! - **Shuffle**: the steps of a hat, clap, cowbell or percussion shuffled, its notes kept;
//! - **Percs**: ghost notes now and then on the empty steps of the percussions;
//! - **Repeat**: the first beat played again on the last, on every track;
//! - **Half**: the drums at half time, the loop's first half stretched over it;
//! - **Reverse**: the steps of a drum played back to front.

use std::ops::Range;

use crate::automation::is_silent;
use crate::drum_taxonomy::{InstrumentFamily, instrument_family};
use crate::steps::{TICK, step_to_tick};
use crate::{Pattern, Rng, Track};

use super::swap::is_line;
use super::{Move, played_notes};

/// An octave, in semitones.
const OCTAVE: i32 = 12;
/// The velocity of a doubled note's copy, as a share of the note's.
const DOUBLE_SHARE: f64 = 0.6;
/// The chance of a ghost note on an empty step of a percussion.
const GHOST_CHANCE: f64 = 0.2;
/// The velocity of a ghost note, as a share of the track's.
const GHOST_SHARE: f64 = 0.45;

/// The step grid of a track over one loop of its pattern: its steps where
/// the engine plays them ([`step_to_tick`], each step rounded on its own,
/// so a grid of 5 or 7 steps a beat does not drift).
#[derive(Debug, Clone, Copy)]
struct Grid {
    steps_per_beat: i32,
    step_count: u32,
}

impl Grid {
    fn of(pattern: &Pattern, track: &Track) -> Self {
        let steps_per_beat = track.steps_per_beat();
        let step_count = pattern.beat_count().saturating_mul(steps_per_beat);
        Self { steps_per_beat, step_count: u32::try_from(step_count).unwrap_or(0) }
    }

    /// The tick step `step` starts at.
    fn start(self, step: u32) -> u32 {
        // A step of the pattern's loop: its tick fits.
        u32::try_from(step_to_tick(i64::from(step), self.steps_per_beat)).unwrap_or(u32::MAX)
    }

    /// The ticks of step `step`.
    fn ticks(self, step: u32) -> Range<u32> {
        self.start(step)..self.start(step.saturating_add(1))
    }

    /// The length of step `step`, in ticks.
    fn length(self, step: u32) -> u32 {
        self.start(step.saturating_add(1)).saturating_sub(self.start(step))
    }
}

/// The steps of the pattern's loop where `track` plays a note, in order,
/// each once: its notes repeated by its loop as the engine plays them
/// ([`played_notes`]).
fn note_steps(pattern: &Pattern, track: &Track) -> Vec<u32> {
    let mut steps: Vec<u32> = played_notes(pattern, track).into_iter().map(|(step, _)| step).collect();
    steps.sort_unstable();
    steps.dedup();
    steps
}

/// The tracks heard with notes whose family `keep` accepts.
fn heard(pattern: &Pattern, keep: impl Fn(InstrumentFamily) -> bool) -> Vec<usize> {
    let tracks = pattern.tracks.iter().enumerate();
    tracks
        .filter(|&(t, track)| {
            !track.notes.is_empty() && !is_silent(&pattern.tracks, t, &[], 0) && keep(instrument_family(&track.name))
        })
        .map(|(t, _)| t)
        .collect()
}

fn is_secondary_drum(family: InstrumentFamily) -> bool {
    matches!(
        family,
        InstrumentFamily::Hat | InstrumentFamily::Clap | InstrumentFamily::Cowbell | InstrumentFamily::Perc
    )
}

/// Every other note of one line (drawn by `rng`) an octave up.
pub(super) fn octave_moves(pattern: &Pattern, rng: &mut Rng) -> Vec<Move> {
    let lines: Vec<usize> = (0..pattern.tracks.len()).filter(|&t| is_line(pattern, t, &pattern.tracks[t])).collect();
    let Some(&t) = rng.pick(&lines) else { return Vec::new() };
    let track = &pattern.tracks[t];
    let grid = Grid::of(pattern, track);
    let steps = note_steps(pattern, track);
    steps.into_iter().skip(1).step_by(2).map(|step| Move::transpose(t, grid.ticks(step), OCTAVE)).collect()
}

/// The notes of one drum (the kick aside, drawn by `rng`) doubled half a step later.
pub(super) fn double_moves(pattern: &Pattern, span: &Range<u32>, rng: &mut Rng) -> Vec<Move> {
    let drums = heard(pattern, |family| family.is_drum() && family != InstrumentFamily::Kick);
    let Some(&t) = rng.pick(&drums) else { return Vec::new() };
    let grid = Grid::of(pattern, &pattern.tracks[t]);
    vec![Move::double(t, span.clone(), (grid.length(0) / 2).max(1), DOUBLE_SHARE)]
}

/// The steps of one secondary drum (drawn by `rng`) shuffled: each step plays another's.
pub(super) fn shuffle_moves(pattern: &Pattern, rng: &mut Rng) -> Vec<Move> {
    let Some(&t) = rng.pick(&heard(pattern, is_secondary_drum)) else { return Vec::new() };
    let grid = Grid::of(pattern, &pattern.tracks[t]);
    let mut sources: Vec<u32> = (0..grid.step_count).collect();
    rng.shuffle(&mut sources);
    let replays = sources.into_iter().enumerate();
    replays
        .filter_map(|(step, source)| {
            let ticks = grid.ticks(u32::try_from(step).ok()?);
            Some(Move::replay(t, ticks, grid.start(source), grid.length(source)))
        })
        .collect()
}

/// Ghost notes on the empty steps of the percussions, claps and cowbells, each drawn by `rng`.
pub(super) fn ghost_moves(pattern: &Pattern, rng: &mut Rng) -> Vec<Move> {
    let percussions = heard(pattern, |family| {
        matches!(family, InstrumentFamily::Perc | InstrumentFamily::Cowbell | InstrumentFamily::Clap)
    });
    let mut moves = Vec::new();
    for t in percussions {
        let track = &pattern.tracks[t];
        let grid = Grid::of(pattern, track);
        let played = note_steps(pattern, track);
        for step in (0..grid.step_count).filter(|step| !played.contains(step)) {
            if rng.chance(GHOST_CHANCE) {
                moves.push(Move::ghost(t, grid.start(step), GHOST_SHARE));
            }
        }
    }
    moves
}

/// The first beat played again on the last `span`, on every track heard.
pub(super) fn repeat_moves(pattern: &Pattern, span: &Range<u32>) -> Vec<Move> {
    if span.start < TICK {
        return Vec::new();
    }
    let tracks = heard(pattern, |_| true);
    tracks.into_iter().map(|t| Move::replay(t, span.clone(), 0, span.end - span.start)).collect()
}

/// The drums at half time: step `s` of the loop's first half played on step
/// `2 s`, the step after it empty.
pub(super) fn half_moves(pattern: &Pattern) -> Vec<Move> {
    let mut moves = Vec::new();
    for t in heard(pattern, InstrumentFamily::is_drum) {
        let grid = Grid::of(pattern, &pattern.tracks[t]);
        for step in 0..grid.step_count / 2 {
            let ticks = grid.start(2 * step)..grid.start(2 * step + 2);
            moves.push(Move::replay(t, ticks, grid.start(step), grid.length(step)));
        }
    }
    moves
}

/// The steps of one drum (drawn by `rng`) played back to front.
pub(super) fn reverse_moves(pattern: &Pattern, rng: &mut Rng) -> Vec<Move> {
    let Some(&t) = rng.pick(&heard(pattern, InstrumentFamily::is_drum)) else { return Vec::new() };
    let grid = Grid::of(pattern, &pattern.tracks[t]);
    let last = grid.step_count.saturating_sub(1);
    (0..grid.step_count)
        .map(|step| Move::replay(t, grid.ticks(step), grid.start(last - step), grid.length(last - step)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Library, MoveKind};

    /// Four beats at four steps: a kick, a snare, a hat on the off-steps, a perc, a bass of four notes.
    fn pattern() -> Pattern {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[
                {"name":"KICK","notes":[{"beat":0},{"beat":2}]},
                {"name":"SNARE","notes":[{"beat":1},{"beat":3}]},
                {"name":"CHH","notes":[{"beat":0,"step":2},{"beat":1,"step":2},{"beat":2,"step":2},{"beat":3,"step":2}]},
                {"name":"PERC","notes":[{"beat":3,"step":1}]},
                {"name":"BASS","notes":[{"beat":0},{"beat":1,"pitch":3},{"beat":2,"pitch":5},{"beat":3,"pitch":7}]}]}]}"#,
        )
        .unwrap();
        library.patterns[0].clone()
    }

    fn spans(moves: &[Move]) -> Vec<(usize, Range<u32>, MoveKind)> {
        moves.iter().map(|m| (m.track_index(), m.ticks(), m.kind())).collect()
    }

    #[test]
    fn the_notes_of_a_track_are_found_on_its_grid() {
        let p = pattern();
        assert_eq!(note_steps(&p, &p.tracks[2]), [2, 6, 10, 14]);
        let mut short = p.tracks[0].clone();
        short.beat_count = 2;
        assert_eq!(note_steps(&p, &short), [0, 8], "two beats looped: beat 0 twice, beat 2 played once past the loop");
    }

    #[test]
    fn a_grid_of_seven_steps_a_beat_stays_on_the_engine_ticks() {
        let mut p = pattern();
        p.tracks[2].steps_per_beat = 7;
        let grid = Grid::of(&p, &p.tracks[2]);
        // Step 21 (beat 3, step 0) plays at tick 288; the whole loop is covered, no gap at its end.
        assert_eq!(grid.ticks(21), 288..302);
        assert_eq!(grid.start(grid.step_count), 4 * TICK);
        let covered: u32 = (0..grid.step_count).map(|step| grid.length(step)).sum();
        assert_eq!(covered, 4 * TICK);
    }

    #[test]
    fn the_notes_past_the_loop_point_are_not_played() {
        let p = pattern();
        let mut looped = p.tracks[2].clone();
        // A loop of one beat: the hat of beat 0 four times; those written later never play.
        looped.loop_steps = Some(4);
        assert_eq!(note_steps(&p, &looped), [2, 6, 10, 14]);
        looped.notes.retain(|n| n.beat > 0);
        assert_eq!(note_steps(&p, &looped), [6, 10, 14], "past the loop: each played once");
        looped.notes = vec![p.tracks[2].notes[0].clone()];
        looped.loop_steps = Some(8);
        assert_eq!(note_steps(&p, &looped), [2, 10]);
    }

    #[test]
    fn an_octave_lifts_every_other_note_of_the_line() {
        let moves = octave_moves(&pattern(), &mut Rng::new(1));
        let up = MoveKind::Transpose { semitones: OCTAVE };
        assert_eq!(spans(&moves), [(4, 96..120, up), (4, 288..312, up)]);
    }

    #[test]
    fn a_double_follows_a_drum_half_a_step_later_never_the_kick() {
        for seed in 0..16 {
            let moves = double_moves(&pattern(), &(0..384), &mut Rng::new(seed));
            let [(t, ticks, kind)] = &spans(&moves)[..] else { panic!("one drum") };
            assert!([1, 2, 3].contains(t) && *ticks == (0..384));
            let kind = *kind;
            assert_eq!(kind, MoveKind::Double { offset_ticks: 12, share: DOUBLE_SHARE });
        }
    }

    #[test]
    fn a_shuffle_plays_each_step_of_a_secondary_drum_from_another() {
        let moves = shuffle_moves(&pattern(), &mut Rng::new(4));
        assert_eq!(moves.len(), 16);
        let t = moves[0].track_index();
        assert!(t == 2 || t == 3, "a hat or a perc");
        let mut sources: Vec<u32> = moves
            .iter()
            .map(|m| match m.kind() {
                MoveKind::Replay { from, source_ticks: 24 } => from,
                other => panic!("{other:?}"),
            })
            .collect();
        sources.sort_unstable();
        assert_eq!(sources, (0..16).map(|s| s * 24).collect::<Vec<_>>(), "every step once");
    }

    #[test]
    fn ghost_notes_land_on_the_empty_steps_of_the_percussions() {
        let p = pattern();
        let ghosts: Vec<Move> = (0..8).flat_map(|seed| ghost_moves(&p, &mut Rng::new(seed))).collect();
        assert!(!ghosts.is_empty());
        assert!(ghosts.iter().all(|m| m.track_index() == 3 && m.ticks().start != 3 * TICK + 24));
        assert!(ghosts.iter().all(|m| m.kind() == MoveKind::Ghost { share: GHOST_SHARE }));
    }

    #[test]
    fn a_repeat_plays_the_first_beat_on_the_last_on_every_track() {
        let moves = repeat_moves(&pattern(), &(288..384));
        let replay = MoveKind::Replay { from: 0, source_ticks: TICK };
        assert_eq!(spans(&moves), (0..5).map(|t| (t, 288..384, replay)).collect::<Vec<_>>());
        assert!(repeat_moves(&pattern(), &(0..96)).is_empty(), "a one-beat loop has nothing to repeat");
    }

    #[test]
    fn half_time_stretches_the_first_half_of_the_drums() {
        let moves = half_moves(&pattern());
        assert!(moves.iter().all(|m| m.track_index() < 4), "the bass plays on");
        let kick: Vec<(Range<u32>, MoveKind)> =
            moves.iter().filter(|m| m.track_index() == 0).map(|m| (m.ticks(), m.kind())).collect();
        assert_eq!(kick.len(), 8);
        assert_eq!(kick[1], (48..96, MoveKind::Replay { from: 24, source_ticks: 24 }), "step 1 on steps 2 and 3");
    }

    #[test]
    fn a_reverse_plays_a_drum_back_to_front() {
        let moves = reverse_moves(&pattern(), &mut Rng::new(2));
        assert_eq!(moves.len(), 16);
        assert_eq!(moves[0].kind(), MoveKind::Replay { from: 15 * 24, source_ticks: 24 });
        assert_eq!(moves[15].kind(), MoveKind::Replay { from: 0, source_ticks: 24 });
        assert!(moves.iter().all(|m| m.track_index() == moves[0].track_index() && m.track_index() < 4));
    }
}
