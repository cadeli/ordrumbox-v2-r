//! The pattern's groove, in the header's generation card: which steps of the
//! beat its tracks play late or hard, unless a track has its own.

use super::Session;
use ordrumbox_core::Groove;

impl Session {
    /// The header's groove list set to preset `name` (`Custom`, a table of
    /// the file's own, is no pick).
    pub(super) fn set_pattern_groove(&mut self, name: &str) {
        let Some(groove) = Groove::preset(name) else { return };
        if self.editor.set_pattern_groove(self.pattern_index, groove) {
            self.edited();
        }
    }

    /// The header's groove knob set to `amount`.
    pub(super) fn set_pattern_groove_amount(&mut self, amount: f64) {
        if self.editor.set_pattern_groove_amount(self.pattern_index, amount) {
            self.edited();
        }
    }
}
