//! What Perform mode changes in one loop of a pattern: tracks muted for a
//! span of ticks, a track's sound rolled over a span (a fill), controls of a
//! track's strip set or swept over a span (a filter rising, an echo thrown),
//! and the notes a track plays reworked: two trading places, some an octave
//! up, doubled, ghost notes added, a span played from another (a beat
//! repeated, the loop reversed, shuffled or at half time, a stutter held). The notes of the
//! pattern stay as written; only how the loop plays changes.
//!
//! Ticks are the pattern's, from its start ([`crate::steps::TICK`] a beat).
//! Levels are 0–1, as an automation lane's ([`AutomationTarget::to_control`]).

mod note_moves;
mod stutter;
mod swap;
mod trigger;

use std::ops::Range;

use crate::automation::{AutomationKind, AutomationTarget};
use crate::pattern_engine::{pattern_ticks, played_steps};
use crate::steps::{TICK, absolute_step};
use crate::{Note, Pattern, Track};

pub use stutter::Stutter;
pub use trigger::{Cue, Trigger, TriggerReach};

/// What a [`Move`] does to its track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MoveKind {
    /// Silent, tails cut, its notes not sent.
    Mute,
    /// A strip control swept from level `from`, on the span's first tick, to
    /// level `to`, on its last.
    Level { target: AutomationTarget, from: f64, to: f64 },
    /// Its notes over the span replaced by `hits` evenly spaced, its own
    /// sound played louder and louder: from `from` of its velocity on the
    /// first to `to` on the last.
    Roll { hits: u32, from: f64, to: f64 },
    /// The last note of each of the two `beats` (of the pattern, from 0)
    /// plays what the other's plays, at its own place: pitch, velocity and
    /// length trade, the rhythm stays.
    Swap { beats: [u32; 2] },
    /// The notes starting over the span played `semitones` higher.
    Transpose { semitones: i32 },
    /// Each note starting over the span followed, `offset_ticks` later, by
    /// a copy at `share` of its velocity.
    Double { offset_ticks: u32, share: f64 },
    /// One more hit of the track's sound on the span's first tick, at
    /// `share` of its velocity: a ghost note.
    Ghost { share: f64 },
    /// Over the span, the notes the track plays over `from..from +
    /// source_ticks`, moved by as much as the span starts after `from`; its
    /// own notes over the span left out.
    Replay { from: u32, source_ticks: u32 },
}

/// One change of one track over a span of ticks.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    track_index: usize,
    ticks: Range<u32>,
    kind: MoveKind,
}

/// `x` clamped to 0–1: the levels and shares of the moves.
fn unit(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

impl Move {
    /// Track `track_index` muted over `ticks`.
    #[must_use]
    pub const fn mute(track_index: usize, ticks: Range<u32>) -> Self {
        Self { track_index, ticks, kind: MoveKind::Mute }
    }

    /// Control `target` of track `track_index` swept from level `from` to
    /// level `to` over `ticks` (held at one level when they are equal).
    /// `None` for a switch (mute, solo) or a control of each note
    /// ([`AutomationTarget::is_per_note`]): Perform sets only the strip's.
    #[must_use]
    pub fn level(track_index: usize, ticks: Range<u32>, target: AutomationTarget, from: f64, to: f64) -> Option<Self> {
        let is_strip_level = target.kind() == AutomationKind::Level && !target.is_per_note();
        is_strip_level.then(|| Self {
            track_index,
            ticks,
            kind: MoveKind::Level { target, from: unit(from), to: unit(to) },
        })
    }

    /// Track `track_index` rolled over `ticks`: `hits` hits, their velocity
    /// rising from `from` to `to` of the track's (clamped to 0–1).
    #[must_use]
    pub fn roll(track_index: usize, ticks: Range<u32>, hits: u32, from: f64, to: f64) -> Self {
        let kind = MoveKind::Roll { hits, from: unit(from), to: unit(to) };
        Self { track_index, ticks, kind }
    }

    /// The last notes of beats `beats` of track `track_index` swapped, the
    /// move heard over `ticks`.
    #[must_use]
    pub const fn swap(track_index: usize, ticks: Range<u32>, beats: [u32; 2]) -> Self {
        Self { track_index, ticks, kind: MoveKind::Swap { beats } }
    }

    /// The notes of track `track_index` starting over `ticks` played `semitones` higher.
    #[must_use]
    pub const fn transpose(track_index: usize, ticks: Range<u32>, semitones: i32) -> Self {
        Self { track_index, ticks, kind: MoveKind::Transpose { semitones } }
    }

    /// The notes of track `track_index` starting over `ticks` doubled
    /// `offset_ticks` later, at `share` of their velocity (clamped to 0–1).
    #[must_use]
    pub fn double(track_index: usize, ticks: Range<u32>, offset_ticks: u32, share: f64) -> Self {
        Self { track_index, ticks, kind: MoveKind::Double { offset_ticks, share: unit(share) } }
    }

    /// A ghost note of track `track_index` on tick `tick`, at `share` of its velocity (clamped to 0–1).
    #[must_use]
    pub fn ghost(track_index: usize, tick: u32, share: f64) -> Self {
        let ticks = tick..tick.saturating_add(1);
        Self { track_index, ticks, kind: MoveKind::Ghost { share: unit(share) } }
    }

    /// Over `ticks`, track `track_index` plays what it plays over `from..from + source_ticks`.
    #[must_use]
    pub const fn replay(track_index: usize, ticks: Range<u32>, from: u32, source_ticks: u32) -> Self {
        Self { track_index, ticks, kind: MoveKind::Replay { from, source_ticks } }
    }

    /// Whether it acts on track `track_index` on `tick`.
    fn covers(&self, track_index: usize, tick: u32) -> bool {
        self.track_index == track_index && self.ticks.contains(&tick)
    }

    /// The hits of a roll: the tick of each, and its share of the track's
    /// velocity; none for another move.
    #[must_use]
    pub fn hits(&self) -> Vec<(u32, f64)> {
        let MoveKind::Roll { hits, from, to } = self.kind else { return Vec::new() };
        let span = u64::from(self.ticks.end.saturating_sub(self.ticks.start));
        let last = hits.saturating_sub(1).max(1);
        (0..hits)
            .map(|i| {
                // `i < hits`: the offset stays inside the span, below `u32::MAX`.
                let offset = u32::try_from(span * u64::from(i) / u64::from(hits)).unwrap_or(u32::MAX);
                (self.ticks.start + offset, from + (to - from) * f64::from(i) / f64::from(last))
            })
            .collect()
    }

    #[must_use]
    pub const fn track_index(&self) -> usize {
        self.track_index
    }

    #[must_use]
    pub fn ticks(&self) -> Range<u32> {
        self.ticks.clone()
    }

    #[must_use]
    pub const fn kind(&self) -> MoveKind {
        self.kind
    }

    /// What it does over `ticks` only; `None` when none of it falls there.
    /// A move over a span keeps its levels and hits over what is left of it
    /// (a sweep opens over less time), a replay keeps its notes where they
    /// were; a swap is kept whole, its two beats inside `ticks`, or not at all.
    #[must_use]
    pub fn within(&self, ticks: &Range<u32>) -> Option<Self> {
        if let MoveKind::Swap { beats } = self.kind {
            let is_inside = |beat: u32| {
                let start = beat.saturating_mul(TICK);
                ticks.start <= start && start.saturating_add(TICK) <= ticks.end
            };
            return beats.into_iter().all(is_inside).then(|| self.clone());
        }
        let (start, end) = (self.ticks.start.max(ticks.start), self.ticks.end.min(ticks.end));
        if start >= end {
            return None;
        }
        let kind = match self.kind {
            MoveKind::Replay { from, source_ticks } => {
                let cut = start - self.ticks.start;
                let source_ticks = source_ticks.saturating_sub(cut).min(end - start);
                MoveKind::Replay { from: from.saturating_add(cut), source_ticks }
            }
            kind => kind,
        };
        Some(Self { track_index: self.track_index, ticks: start..end, kind })
    }

    /// The level it sets `target` of `track_index` to on `tick`, if it does.
    fn level_at(&self, track_index: usize, target: AutomationTarget, tick: u32) -> Option<f64> {
        let MoveKind::Level { target: own, from, to } = self.kind else { return None };
        if own != target || self.track_index != track_index || !self.ticks.contains(&tick) {
            return None;
        }
        let last = self.ticks.end - 1 - self.ticks.start;
        if last == 0 {
            return Some(from);
        }
        let share = f64::from(tick - self.ticks.start) / f64::from(last);
        Some(from + (to - from) * share)
    }
}

/// The moves of one loop of a pattern in Perform mode; empty, the loop
/// plays as written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoopVariation {
    moves: Vec<Move>,
}

impl LoopVariation {
    /// No move.
    #[must_use]
    pub const fn new() -> Self {
        Self { moves: Vec::new() }
    }

    /// Add `added`: where two moves set the same control, the later wins.
    pub fn push(&mut self, added: Move) {
        self.moves.push(added);
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }

    /// Keep only the moves `keep` accepts.
    pub fn retain(&mut self, keep: impl FnMut(&Move) -> bool) {
        self.moves.retain(keep);
    }

    /// Add the moves of `other` after its own.
    pub fn append(&mut self, other: Self) {
        self.moves.extend(other.moves);
    }

    /// Its moves over `ticks` only ([`Move::within`]).
    #[must_use]
    pub fn within(&self, ticks: &Range<u32>) -> Self {
        Self { moves: self.moves.iter().filter_map(|m| m.within(ticks)).collect() }
    }

    #[must_use]
    pub fn moves(&self) -> &[Move] {
        &self.moves
    }

    /// The tracks it changes, each once, in order.
    #[must_use]
    pub fn track_indices(&self) -> Vec<usize> {
        let mut indices: Vec<usize> = self.moves.iter().map(Move::track_index).collect();
        indices.sort_unstable();
        indices.dedup();
        indices
    }

    /// Whether track `track_index` is muted on `tick`.
    #[must_use]
    pub fn is_muted_at(&self, track_index: usize, tick: u32) -> bool {
        self.moves.iter().any(|m| m.kind == MoveKind::Mute && m.covers(track_index, tick))
    }

    /// The level (0–1) it sets `target` of track `track_index` to on `tick`;
    /// `None` where it leaves the track's own.
    #[must_use]
    pub fn level_at(&self, track_index: usize, target: AutomationTarget, tick: u32) -> Option<f64> {
        self.moves.iter().rev().find_map(|m| m.level_at(track_index, target, tick))
    }

    /// Whether a roll replaces the notes of track `track_index` on `tick`.
    #[must_use]
    pub fn is_rolled_at(&self, track_index: usize, tick: u32) -> bool {
        self.moves.iter().any(|m| matches!(m.kind, MoveKind::Roll { .. }) && m.covers(track_index, tick))
    }

    /// Whether a replay replaces the notes of track `track_index` on `tick`.
    #[must_use]
    pub fn is_replayed_at(&self, track_index: usize, tick: u32) -> bool {
        self.moves.iter().any(|m| matches!(m.kind, MoveKind::Replay { .. }) && m.covers(track_index, tick))
    }

    /// Whether it sets `target` of track `track_index` anywhere.
    #[must_use]
    pub fn sets(&self, track_index: usize, target: AutomationTarget) -> bool {
        self.moves.iter().any(|m| {
            m.track_index == track_index && matches!(m.kind, MoveKind::Level { target: own, .. } if own == target)
        })
    }
}

impl Extend<Move> for LoopVariation {
    /// Add `moves`, each as [`LoopVariation::push`] does.
    fn extend<I: IntoIterator<Item = Move>>(&mut self, moves: I) {
        self.moves.extend(moves);
    }
}

/// Each note `track` plays over one loop of `pattern`, with the step of
/// the pattern it plays on: written ones, and those its loop repeats.
fn played_notes<'a>(pattern: &Pattern, track: &'a Track) -> Vec<(u32, &'a Note)> {
    let steps_per_beat = track.steps_per_beat();
    let ticks = pattern_ticks(pattern);
    track
        .notes
        .iter()
        .flat_map(|note| {
            let step = absolute_step(note.beat, note.step, steps_per_beat);
            played_steps(track, step, ticks).into_iter().filter_map(move |at| Some((u32::try_from(at).ok()?, note)))
        })
        .collect()
}

/// Whether track `t` of `pattern` is heard as it is written: it has notes and
/// its mute and solo let it play (no song lane acts on a pattern alone).
fn is_heard(pattern: &Pattern, t: usize) -> bool {
    // No song lanes, so the step does not matter: 0.
    pattern.tracks.get(t).is_some_and(|track| !track.notes.is_empty())
        && !crate::automation::is_silent(&pattern.tracks, t, &[], 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mute_holds_over_its_span_only() {
        let mut variation = LoopVariation::new();
        variation.push(Move::mute(1, 96..192));
        assert!(!variation.is_muted_at(1, 95));
        assert!(variation.is_muted_at(1, 96) && variation.is_muted_at(1, 191));
        assert!(!variation.is_muted_at(1, 192), "its end is out");
        assert!(!variation.is_muted_at(0, 100), "another track plays");
    }

    #[test]
    fn a_level_sweeps_from_its_first_tick_to_its_last() {
        let sweep = Move::level(0, 0..11, AutomationTarget::Cutoff, 0.2, 0.7).unwrap();
        let mut variation = LoopVariation::new();
        variation.push(sweep);
        let at = |tick| variation.level_at(0, AutomationTarget::Cutoff, tick);
        assert_eq!((at(0), at(10), at(11)), (Some(0.2), Some(0.7), None));
        assert!((at(5).unwrap() - 0.45).abs() < 1e-12, "half way");
        assert_eq!(variation.level_at(0, AutomationTarget::Q, 5), None, "another control");
        assert!(variation.sets(0, AutomationTarget::Cutoff) && !variation.sets(1, AutomationTarget::Cutoff));
    }

    #[test]
    fn a_one_tick_level_holds_its_first_value() {
        let held = Move::level(0, 4..5, AutomationTarget::EchoSend, 0.9, 0.1).unwrap();
        assert_eq!(held.level_at(0, AutomationTarget::EchoSend, 4), Some(0.9));
    }

    #[test]
    fn the_later_move_wins() {
        let mut variation = LoopVariation::new();
        variation.push(Move::level(0, 0..10, AutomationTarget::Volume, 1.0, 1.0).unwrap());
        variation.push(Move::level(0, 5..10, AutomationTarget::Volume, 0.5, 0.5).unwrap());
        assert_eq!(variation.level_at(0, AutomationTarget::Volume, 4), Some(1.0));
        assert_eq!(variation.level_at(0, AutomationTarget::Volume, 5), Some(0.5));
    }

    #[test]
    fn levels_stay_within_a_lane_s_range() {
        let wild = Move::level(0, 0..2, AutomationTarget::Bitcrush, -1.0, 3.0).unwrap();
        assert_eq!(wild.kind(), MoveKind::Level { target: AutomationTarget::Bitcrush, from: 0.0, to: 1.0 });
    }

    #[test]
    fn switches_and_controls_of_each_note_are_refused() {
        for target in AutomationTarget::ALL {
            let refused = matches!(target, AutomationTarget::Mute | AutomationTarget::Solo) || target.is_per_note();
            assert_eq!(Move::level(0, 0..1, target, 0.5, 0.5).is_none(), refused, "{target:?}");
        }
    }

    #[test]
    fn a_roll_spaces_its_hits_evenly_and_rises() {
        let roll = Move::roll(2, 96..192, 4, 0.4, 1.0);
        let hits = roll.hits();
        let ticks: Vec<u32> = hits.iter().map(|&(tick, _)| tick).collect();
        assert_eq!(ticks, [96, 120, 144, 168]);
        assert_eq!((hits[0].1, hits[3].1), (0.4, 1.0));
        assert!(hits.windows(2).all(|pair| pair[0].1 < pair[1].1), "louder and louder");
        assert!(Move::mute(0, 0..1).hits().is_empty() && Move::roll(0, 0..9, 0, 0.5, 0.5).hits().is_empty());
        let mut variation = LoopVariation::new();
        variation.push(roll);
        assert!(variation.is_rolled_at(2, 96) && !variation.is_rolled_at(2, 192) && !variation.is_rolled_at(1, 100));
        assert!(!variation.is_muted_at(2, 100), "a roll is no mute");
    }

    #[test]
    fn a_replay_replaces_the_notes_of_its_span_only() {
        let mut variation = LoopVariation::new();
        variation.push(Move::replay(0, 288..384, 0, 96));
        assert!(variation.is_replayed_at(0, 288) && variation.is_replayed_at(0, 383));
        assert!(!variation.is_replayed_at(0, 0) && !variation.is_replayed_at(1, 300), "its source plays");
        assert!(!variation.is_muted_at(0, 300) && !variation.is_rolled_at(0, 300));
    }

    #[test]
    fn shares_stay_within_a_velocity() {
        assert_eq!(Move::ghost(0, 7, 2.0).kind(), MoveKind::Ghost { share: 1.0 });
        assert_eq!(Move::ghost(0, 7, 0.5).ticks(), 7..8);
        assert_eq!(Move::double(0, 0..9, 12, -1.0).kind(), MoveKind::Double { offset_ticks: 12, share: 0.0 });
    }

    #[test]
    fn a_move_is_cut_to_the_ticks_it_plays_over() {
        let mute = Move::mute(1, 96..384);
        assert_eq!(mute.within(&(192..u32::MAX)).map(|m| m.ticks()), Some(192..384));
        assert_eq!(mute.within(&(0..192)).map(|m| m.ticks()), Some(96..192));
        assert_eq!(mute.within(&(384..u32::MAX)), None, "over before");
        let sweep = Move::level(0, 0..384, AutomationTarget::Cutoff, 0.2, 1.0).unwrap();
        let rest = sweep.within(&(192..u32::MAX)).unwrap();
        assert_eq!((rest.ticks(), rest.kind()), (192..384, sweep.kind()), "the sweep opens over what is left");
        let mut variation = LoopVariation::new();
        variation.push(mute);
        variation.push(Move::ghost(2, 10, 0.5));
        let cut = variation.within(&(96..u32::MAX));
        assert_eq!(cut.moves().len(), 1, "the ghost note before is gone");
    }

    #[test]
    fn a_replay_cut_keeps_its_notes_where_they_were() {
        let replay = Move::replay(0, 288..384, 0, 96);
        let cut = replay.within(&(312..u32::MAX)).unwrap();
        assert_eq!((cut.ticks(), cut.kind()), (312..384, MoveKind::Replay { from: 24, source_ticks: 72 }));
        let ended = replay.within(&(0..300)).unwrap();
        assert_eq!((ended.ticks(), ended.kind()), (288..300, MoveKind::Replay { from: 0, source_ticks: 12 }));
    }

    #[test]
    fn a_swap_is_kept_whole_or_not_at_all() {
        let swap = Move::swap(0, 0..4 * TICK, [1, 3]);
        assert_eq!(swap.within(&(TICK..u32::MAX)), Some(swap.clone()), "both beats ahead");
        assert_eq!(swap.within(&(2 * TICK..u32::MAX)), None, "beat 1 has played");
        assert_eq!(swap.within(&(0..3 * TICK)), None, "beat 3 is cut");
    }

    #[test]
    fn the_tracks_changed_are_listed_once() {
        let mut variation = LoopVariation::new();
        variation.push(Move::mute(3, 0..1));
        variation.push(Move::mute(1, 0..1));
        variation.push(Move::level(3, 0..1, AutomationTarget::Pan, 0.0, 0.0).unwrap());
        assert_eq!(variation.track_indices(), [1, 3]);
    }
}
