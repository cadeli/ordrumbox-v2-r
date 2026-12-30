//! What plays now, and where it is: the pass, its pattern and the tick, each
//! read from one position the engine published.

use super::{Controller, Mode};
use crate::engine::Position;
use crate::pass::Pass;

/// The pass of a pattern playing now. All of it is of one moment: asked one
/// by one, the pass and the tick could be those of two loops.
#[derive(Debug, Clone, Copy)]
pub struct PatternPlaying<'a> {
    pass: &'a Pass,
    position: Position,
    pattern_index: usize,
    sample_rate: f64,
}

impl PatternPlaying<'_> {
    /// The pass and its frame.
    #[must_use]
    pub fn position(&self) -> Position {
        self.position
    }

    /// The pattern the pass was built from.
    #[must_use]
    pub fn pattern_index(&self) -> usize {
        self.pattern_index
    }

    /// The tick of its pattern it is at.
    #[must_use]
    pub fn tick(&self) -> u32 {
        pattern_tick_at(self.pass, self.position)
    }

    /// [`Self::tick`] with its fraction.
    #[must_use]
    pub fn exact_tick(&self) -> f64 {
        self.pass.place_in(self.position.frame, self.position.frames)
    }

    /// The tick of its pattern the pass ends at.
    #[must_use]
    pub fn end_tick(&self) -> u32 {
        self.pass.offset_ticks + self.pass.ticks
    }

    /// The first tick of its pattern on the grid of `every` ticks (a beat's
    /// [`TICK`](ordrumbox_core::steps::TICK): the beats) that the pass
    /// reaches `lead_seconds` from now or later: where a move played by hand
    /// starts, or stops, in time. `None` when the pass ends first.
    #[must_use]
    pub fn next_tick(&self, lead_seconds: f64, every: u32) -> Option<u32> {
        let (pass, position) = (self.pass, self.position);
        // Saturating: a lead past the pass finds no beat in it anyway.
        let lead_frames = (lead_seconds * self.sample_rate).max(0.0) as u64;
        let at = position.frame.saturating_add(lead_frames);
        let in_pass = u128::from(at) * u128::from(pass.ticks) / u128::from(position.frames.max(1));
        let tick = u32::try_from(in_pass).ok()?.saturating_add(pass.offset_ticks);
        let every = every.max(1);
        let next = tick.div_ceil(every).saturating_mul(every);
        (next < self.end_tick()).then_some(next)
    }
}

/// The tick of its pattern that `pass` is at.
fn pattern_tick_at(pass: &Pass, at: Position) -> u32 {
    let in_pass = u32::try_from(pass.tick_in(at.frame, at.frames)).unwrap_or(u32::MAX);
    pass.offset_ticks + in_pass.min(pass.ticks.saturating_sub(1))
}

impl Controller {
    /// Playback position, `None` when stopped.
    #[must_use]
    pub fn position(&self) -> Option<Position> {
        self.link.published.read().position
    }

    /// The pass of a pattern playing now; `None` when stopped, in song mode,
    /// or before the first pass has started.
    #[must_use]
    pub fn pattern_playing(&self) -> Option<PatternPlaying<'_>> {
        if !self.playing || !matches!(self.mode, Mode::Pattern(_)) {
            return None;
        }
        let (pass, position) = self.playing_pass()?;
        let pattern_index = self.pattern_of(pass.number)?;
        Some(PatternPlaying { pass, position, pattern_index, sample_rate: self.sample_rate() })
    }

    /// The pattern of the pass playing now (pattern mode); `None` when
    /// stopped, in song mode, or before the first pass has started.
    #[must_use]
    pub fn playing_pattern(&self) -> Option<usize> {
        self.pattern_playing().map(|playing| playing.pattern_index)
    }

    /// The pattern pass `number` was last built from.
    pub(super) fn pattern_of(&self, number: u64) -> Option<usize> {
        self.pass_patterns.iter().rev().find(|(n, _)| *n == number).map(|(_, p)| *p)
    }

    /// The transport tick playing now (what the track LFOs are at); `None` when stopped.
    #[must_use]
    pub fn tick(&self) -> Option<u64> {
        let (pass, at) = self.playing_pass()?;
        Some(pass.first_tick + pass.tick_in(at.frame, at.frames))
    }

    /// The pass the engine plays and where it is in it. The latest build of
    /// that pass: a rebuild replaced the earlier ones. The pass it was not
    /// given in time is the one before, played again.
    fn playing_pass(&self) -> Option<(&Pass, Position)> {
        let position = self.position()?;
        let mut newest_first = self.sent.iter().rev();
        let given = newest_first.clone().find(|p| p.number == position.pass);
        // Before a jump is taken, the position is not about the passes sent since.
        let replayed = || newest_first.find(|p| p.number < position.pass).filter(|_| self.waiting_play().is_none());
        let pass = given.or_else(replayed)?;
        Some((pass, position))
    }

    /// The tick of its pattern the playing pass is at; `None` when stopped.
    /// Only a pattern's passes are about this.
    #[must_use]
    pub fn pattern_tick(&self) -> Option<u32> {
        let (pass, at) = self.playing_pass()?;
        Some(pattern_tick_at(pass, at))
    }
}
