//! The moves of Perform mode a pattern pass plays with, set by pass number
//! ahead of its build: the UI decides them, the controller only applies them
//! ([`crate::pass::Pass::apply_variation`]). Forgotten on Stop.

use super::Controller;
use ordrumbox_core::LoopVariation;

impl Controller {
    /// Pattern pass `number` plays with `variation` (an empty one: as
    /// written), in place of any set before for it. The next pass, already
    /// posted, is built again by the next [`Self::update`]; the pass playing
    /// keeps what it was built with until a [`Self::refresh`].
    pub fn set_variation(&mut self, number: u64, variation: LoopVariation) {
        let old = self.variations.iter().position(|(n, _)| *n == number).map(|i| self.variations.remove(i));
        let changed = old.flatten().map(|(_, v)| v).unwrap_or_default() != variation;
        if !variation.is_empty() {
            self.variations.push_back((number, variation));
        }
        let is_next_posted = self.position().is_some_and(|at| at.pass + 1 == number)
            && self.sent.back().is_some_and(|pass| pass.number == number);
        if changed && is_next_posted {
            self.varied_next = Some(number);
        }
    }

    /// The first tick of its pattern on the grid of `every` ticks (a beat's
    /// [`TICK`](ordrumbox_core::steps::TICK): the beats) that the pass
    /// playing reaches `lead_seconds` from now or later: where a move played by hand starts, or stops, in time. `None`
    /// when stopped, or when that pass ends first.
    #[must_use]
    pub fn next_tick(&self, lead_seconds: f64, every: u32) -> Option<u32> {
        let position = self.position()?;
        let pass = self.sent.iter().rev().find(|p| p.number == position.pass)?;
        // Saturating: a lead past the pass finds no beat in it anyway.
        let lead_frames = (lead_seconds * self.sample_rate()).max(0.0) as u64;
        let at = position.frame.saturating_add(lead_frames);
        let in_pass = u128::from(at) * u128::from(pass.ticks) / u128::from(position.frames.max(1));
        let tick = u32::try_from(in_pass).ok()?.saturating_add(pass.offset_ticks);
        let every = every.max(1);
        let next = tick.div_ceil(every).saturating_mul(every);
        (next < pass.offset_ticks.saturating_add(pass.ticks)).then_some(next)
    }

    /// The moves pass `number` plays with, if any.
    pub(super) fn variation_of(&self, number: u64) -> Option<&LoopVariation> {
        self.variations.iter().find(|(n, _)| *n == number).map(|(_, variation)| variation)
    }
}
