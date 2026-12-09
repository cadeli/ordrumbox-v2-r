//! What the unit tests of several modules share.

use ordrumbox_core::json;
use ordrumbox_engine::SynthPresets;

use crate::scale::Scale;
use crate::session::Session;
use crate::ui_input::Button;

/// The window size of the session tests.
pub(crate) const SIZE: (i32, i32, Scale) = (1100, 732, Scale::ONE);

/// A press of the left button at `x`, `y` in a window of `SIZE`; whether the session took it.
pub(crate) fn click(session: &mut Session, x: i32, y: i32) -> bool {
    session.mouse_down(SIZE, x, y, Button::Left, false)
}

/// The synth presets the app ships with, `assets/data/synth_presets.json`.
pub(crate) fn factory_synths() -> SynthPresets {
    SynthPresets::from_json(&json::parse(&ordrumbox_test_support::asset_text("synth_presets.json")).unwrap()).unwrap()
}
