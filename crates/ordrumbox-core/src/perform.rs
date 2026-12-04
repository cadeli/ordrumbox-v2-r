//! What Perform mode changes in one loop of a pattern: tracks muted for a
//! span of ticks, a track's sound rolled over a span (a fill), and controls
//! of a track's strip set or swept over a span (a filter rising, an echo
//! thrown). The notes of the pattern stay as written; only how the loop
//! plays changes.
//!
//! Ticks are the pattern's, from its start ([`crate::steps::TICK`] a beat).
//! Levels are 0–1, as an automation lane's ([`AutomationTarget::to_control`]).

mod trigger;

use std::ops::Range;

use crate::automation::{AutomationKind, AutomationTarget};

pub use trigger::Trigger;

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
}

/// One change of one track over a span of ticks.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    track_index: usize,
    ticks: Range<u32>,
    kind: MoveKind,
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
            kind: MoveKind::Level { target, from: from.clamp(0.0, 1.0), to: to.clamp(0.0, 1.0) },
        })
    }

    /// Track `track_index` rolled over `ticks`: `hits` hits, their velocity
    /// rising from `from` to `to` of the track's (clamped to 0–1).
    #[must_use]
    pub fn roll(track_index: usize, ticks: Range<u32>, hits: u32, from: f64, to: f64) -> Self {
        let kind = MoveKind::Roll { hits, from: from.clamp(0.0, 1.0), to: to.clamp(0.0, 1.0) };
        Self { track_index, ticks, kind }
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
        self.moves.iter().any(|m| m.kind == MoveKind::Mute && m.track_index == track_index && m.ticks.contains(&tick))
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
        self.moves
            .iter()
            .any(|m| matches!(m.kind, MoveKind::Roll { .. }) && m.track_index == track_index && m.ticks.contains(&tick))
    }

    /// Whether it sets `target` of track `track_index` anywhere.
    #[must_use]
    pub fn sets(&self, track_index: usize, target: AutomationTarget) -> bool {
        self.moves.iter().any(|m| {
            m.track_index == track_index && matches!(m.kind, MoveKind::Level { target: own, .. } if own == target)
        })
    }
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
    fn the_tracks_changed_are_listed_once() {
        let mut variation = LoopVariation::new();
        variation.push(Move::mute(3, 0..1));
        variation.push(Move::mute(1, 0..1));
        variation.push(Move::level(3, 0..1, AutomationTarget::Pan, 0.0, 0.0).unwrap());
        assert_eq!(variation.track_indices(), [1, 3]);
    }
}
