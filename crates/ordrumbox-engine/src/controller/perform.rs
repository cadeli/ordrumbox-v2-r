//! The moves of Perform mode a pattern pass plays with, set by pass number
//! ahead of its build: the UI decides them, the controller only applies them
//! ([`crate::pass::Pass::apply_variation`]). Forgotten on Stop.

use ordrumbox_core::LoopVariation;

use super::Controller;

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

    /// The moves pass `number` plays with, if any.
    pub(super) fn variation_of(&self, number: u64) -> Option<&LoopVariation> {
        self.variations.iter().find(|(n, _)| *n == number).map(|(_, variation)| variation)
    }
}
