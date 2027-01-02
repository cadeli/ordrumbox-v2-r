//! What the unit tests of several modules share.

use ordrumbox_core::json;
use ordrumbox_engine::SynthPresets;

use crate::canvas::Canvas;
use crate::render_caches::RenderCaches;
use crate::scale::Scale;
use crate::session::{PanelKey, Session};
use crate::ui_input::Button;

/// The window size of the session tests.
pub(crate) const SIZE: (i32, i32, Scale) = (1100, 732, Scale::ONE);

/// A press of the left button at `x`, `y` in a window of `SIZE`; whether the session took it.
pub(crate) fn click(session: &mut Session, x: i32, y: i32) -> bool {
    session.mouse_down(SIZE, x, y, Button::Left, false)
}

/// The pixels of a window of `size` that `session` draws, nothing kept of a frame before.
pub(crate) fn drawn(session: &Session, (width, height, scale): (i32, i32, Scale)) -> Vec<u32> {
    let (w, h) = (width as usize, height as usize);
    let mut pixels = vec![0; w * h];
    session.draw(&mut Canvas::new(&mut pixels, w, h), &mut RenderCaches::default(), scale);
    pixels
}

/// Option `i` of the open menu chosen with the keys: down `i` times, then Enter.
pub(crate) fn choose(session: &mut Session, i: usize) {
    for _ in 0..i {
        session.panel_key(SIZE, PanelKey::Down, false, false);
    }
    session.panel_key(SIZE, PanelKey::Enter, false, false);
}

/// The synth presets the app ships with, `assets/data/synth_presets.json`.
pub(crate) fn factory_synths() -> SynthPresets {
    SynthPresets::from_json(&json::parse(&ordrumbox_test_support::asset_text("synth_presets.json")).unwrap()).unwrap()
}
