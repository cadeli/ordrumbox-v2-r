//! The moves of Perform mode a pattern pass plays with, set by pass number
//! ahead of its build: the UI decides them, the controller only applies them
//! ([`crate::pass::Pass::apply_variation`]). Forgotten on Stop.

use ordrumbox_core::LoopVariation;

use super::Controller;

impl Controller {
    /// Pattern pass `number` plays with `variation` (an empty one: as
    /// written), in place of any set before for it. A pass already built
    /// keeps what it was built with until a [`Self::refresh`] builds it again.
    pub fn set_variation(&mut self, number: u64, variation: LoopVariation) {
        self.variations.retain(|(n, _)| *n != number);
        if !variation.is_empty() {
            self.variations.push_back((number, variation));
        }
    }

    /// The moves pass `number` plays with, if any.
    pub(super) fn variation_of(&self, number: u64) -> Option<&LoopVariation> {
        self.variations.iter().find(|(n, _)| *n == number).map(|(_, variation)| variation)
    }
}
