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
use crate::steps::TICK;
use crate::{Pattern, Rng, Track};

use super::Move;
use super::swap::is_line;

/// An octave, in semitones.
const OCTAVE: i32 = 12;
/// The velocity of a doubled note's copy, as a share of the note's.
const DOUBLE_SHARE: f64 = 0.6;
/// The chance of a ghost note on an empty step of a percussion.
const GHOST_CHANCE: f64 = 0.2;
/// The velocity of a ghost note, as a share of the track's.
const GHOST_SHARE: f64 = 0.45;

/// The step grid of a track over one loop of its pattern.
#[derive(Debug, Clone, Copy)]
struct Grid {
    step_ticks: u32,
    step_count: u32,
}

impl Grid {
    fn of(pattern: &Pattern, track: &Track) -> Self {
        let steps_per_beat = u32::try_from(track.steps_per_beat).unwrap_or(1).max(1);
        let beats = u32::try_from(pattern.beat_count()).unwrap_or(1);
        Self { step_ticks: (TICK / steps_per_beat).max(1), step_count: beats.saturating_mul(steps_per_beat) }
    }

    /// The ticks of step `step`.
    const fn ticks(self, step: u32) -> Range<u32> {
        let start = step.saturating_mul(self.step_ticks);
        start..start.saturating_add(self.step_ticks)
    }
}

/// The steps of the pattern's loop where `track` has a note, in order, each
/// once; a track shorter than the pattern repeats.
fn note_steps(pattern: &Pattern, track: &Track) -> Vec<u32> {
    let steps_per_beat = track.steps_per_beat.max(1);
    let track_beats = track.beat_count.max(1);
    let mut steps: Vec<u32> = (0..pattern.beat_count())
        .flat_map(|beat| {
            let own = beat.rem_euclid(track_beats);
            let on_beat = track.notes.iter().filter(move |n| n.beat == own && (0..steps_per_beat).contains(&n.step));
            on_beat.filter_map(move |n| u32::try_from(beat * steps_per_beat + n.step).ok())
        })
        .collect();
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
    vec![Move::double(t, span.clone(), (grid.step_ticks / 2).max(1), DOUBLE_SHARE)]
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
            Some(Move::replay(t, ticks, grid.ticks(source).start, grid.step_ticks))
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
                moves.push(Move::ghost(t, grid.ticks(step).start, GHOST_SHARE));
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
            let ticks = grid.ticks(2 * step).start..grid.ticks(2 * step + 1).end;
            moves.push(Move::replay(t, ticks, grid.ticks(step).start, grid.step_ticks));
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
        .map(|step| Move::replay(t, grid.ticks(step), grid.ticks(last - step).start, grid.step_ticks))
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
        assert_eq!(note_steps(&p, &short), [0, 8], "two beats, repeated: beat 0 twice, beat 2 not in the track");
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
