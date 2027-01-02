//! The zoom of the UI: Ctrl++ and Ctrl+- show it a quarter of a scale unit
//! bigger or smaller (×1, ×1.25, ×1.5… up to [`Scale::MAX`]), Ctrl+0 at the
//! display's scale with the text size again (`text_size.rs`), View > Zoom:
//! fit to window at the biggest scale the window shows whole. The zoom does not depend on the window's size: a
//! window too small for the layout scrolls (`scroll.rs`). The choice is kept
//! in `settings.json` (`uiZoom`, the scale units added to the display's
//! and the text size's: `0.5`, `-1`), the text size too (`textSize`).

use ordrumbox_core::json;

use super::Session;
use crate::scale::Scale;
use crate::text_size::{self, TextSize};
use crate::view;

/// The key of the zoom in `settings.json`.
const ZOOM_KEY: &str = "uiZoom";

/// Quarters in a scale unit, as `uiZoom` counts them.
const QUARTERS: f64 = 4.0;

/// The zoom: the display's scale, the text size over it, what Ctrl++ and
/// Ctrl+- add to them, and the window "Zoom: fit to window" fits.
#[derive(Debug, Clone, Copy)]
pub(super) struct Zoom {
    /// The display's scale factor (at least ×1), to the nearest quarter.
    display: Scale,
    /// The text size the user chose.
    text: TextSize,
    /// Quarters of a scale unit added to the display's.
    quarters: i32,
    /// The window's size in physical pixels.
    window: (i32, i32),
    /// The text size was changed since the window last asked.
    is_text_changed: bool,
}

impl Default for Zoom {
    fn default() -> Self {
        Self { display: Scale::ONE, text: TextSize::Normal, quarters: 0, window: (0, 0), is_text_changed: false }
    }
}

impl Zoom {
    /// The scale Ctrl+0 comes back to: the display's with the text size.
    fn base(self) -> Scale {
        self.display.step(self.text.quarters(), Scale::ONE, Scale::MAX)
    }

    /// The scale the UI shows at: the base with the zoom, from ×1 to [`Scale::MAX`].
    fn scale(self) -> Scale {
        self.base().step(self.quarters, Scale::ONE, Scale::MAX)
    }
}

/// A step of View > Zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ZoomStep {
    /// A quarter bigger.
    In,
    /// A quarter smaller.
    Out,
    /// Back to the display's scale.
    Reset,
}

impl Session {
    /// The text size the user chose.
    pub(super) fn text_size(&self) -> TextSize {
        self.chrome.zoom.text
    }

    /// The text size `text`, the zoom over it kept; saved, or why it is not.
    /// A message says the size.
    pub(super) fn set_text_size(&mut self, text: TextSize) -> Result<(), String> {
        self.chrome.zoom.text = text;
        self.chrome.zoom.is_text_changed = true;
        self.message = format!("text size: {}, zoom x{}", text.label(), self.wanted_scale());
        self.saving.save_setting("text size", text_size::KEY, json::Value::from(text.setting()))
    }

    /// Whether the text size was changed since the last call: the window grows with it.
    pub(crate) fn take_text_size_change(&mut self) -> bool {
        std::mem::take(&mut self.chrome.zoom.is_text_changed)
    }

    /// The text size `text` chosen, as Preferences does.
    #[cfg(test)]
    pub(crate) fn choose_text_size(&mut self, text: TextSize) {
        self.set_text_size(text).expect("no settings file to write");
    }

    /// The zoom and the text size of the settings file, if it has them.
    pub(super) fn load_zoom(&mut self) {
        if let Some(value) = self.saving.setting(text_size::KEY) {
            match value.as_str().and_then(TextSize::from_setting) {
                Some(text) => self.chrome.zoom.text = text,
                None => self.status.push(format!(
                    "settings.json: {}: {} is not a text size (normal, large, larger), normal used",
                    text_size::KEY,
                    value.to_json()
                )),
            }
        }
        if let Some(value) = self.saving.setting(ZOOM_KEY) {
            let top = Scale::MAX.quarters() - Scale::ONE.quarters();
            let quarters =
                value.as_f64().map(|units| units * QUARTERS).filter(|q| q.fract() == 0.0 && q.abs() <= f64::from(top));
            match quarters {
                // Whole and within ±`top`: the cast is exact.
                Some(quarters) => self.chrome.zoom.quarters = quarters as i32,
                None => self.status.push(format!(
                    "settings.json: {ZOOM_KEY}: {} is not a zoom (a multiple of 0.25 from -{top} to {top}), none used",
                    value.to_json(),
                    top = f64::from(top) / QUARTERS,
                )),
            }
        }
    }

    /// The display's scale factor (at least ×1), which the zoom starts from.
    pub fn set_display_scale(&mut self, scale: Scale) {
        self.chrome.zoom.display = scale.max(Scale::ONE);
    }

    /// The scale the UI shows at: the display's with the zoom, from ×1 to
    /// [`Scale::MAX`], whatever the window's size (it scrolls when too small).
    pub fn wanted_scale(&self) -> Scale {
        self.chrome.zoom.scale()
    }

    /// The window's size in physical pixels, which "Zoom: fit to window" fits.
    pub fn set_window_size(&mut self, width: i32, height: i32) {
        self.chrome.zoom.window = (width, height);
    }

    /// Ctrl++, Ctrl+- and Ctrl+0 (the display's scale): zoom a quarter at a
    /// time, say the scale, and save the zoom.
    pub(super) fn zoom(&mut self, zoom: ZoomStep) {
        let before = self.wanted_scale();
        let step = match zoom {
            ZoomStep::In => 1,
            ZoomStep::Out => -1,
            ZoomStep::Reset => {
                let base = self.chrome.zoom.base();
                return self.set_zoom(base, format!("zoom x{base}"));
            }
        };
        let wanted = before.step(step, Scale::ONE, Scale::MAX);
        let limit = if wanted == before { ", the limit" } else { "" };
        self.set_zoom(wanted, format!("zoom x{wanted}{limit}"));
    }

    /// View > Zoom: fit to window: the biggest scale whose layout the window
    /// shows whole, without scrollbars; ×1 when even that one scrolls.
    pub(super) fn zoom_to_fit(&mut self) {
        let (width, height) = self.chrome.zoom.window;
        let fits = |scale: &Scale| {
            let (w, h) = view::min_window_size(*scale, self.shown());
            w <= width && h <= height
        };
        let fitting = (Scale::ONE.quarters()..=Scale::MAX.quarters()).map(Scale::from_quarters).rfind(fits);
        let message = match fitting {
            Some(scale) => format!("zoom x{scale}, fit to the window"),
            None => format!("zoom x1, the window ({width}x{height}) is smaller than the layout: it scrolls"),
        };
        self.set_zoom(fitting.unwrap_or(Scale::ONE), message);
    }

    /// Show the UI at `wanted`, say `message`, and save the zoom.
    fn set_zoom(&mut self, wanted: Scale, message: String) {
        self.chrome.zoom.quarters = wanted.quarters() - self.chrome.zoom.base().quarters();
        self.message = message;
        let units = f64::from(self.chrome.zoom.quarters) / QUARTERS;
        if let Err(e) = self.saving.save_setting("zoom", ZOOM_KEY, json::Value::from(units)) {
            self.message = e;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use ordrumbox_core::Library;
    use ordrumbox_system::store;

    fn session(display: Scale) -> Session {
        let mut s = Session::for_tests(Library::default());
        s.set_display_scale(display);
        s
    }

    #[test]
    fn ctrl_plus_and_minus_zoom_by_quarters_whatever_the_window() {
        let mut s = session(Scale::ONE);
        s.set_size((10, 10, Scale::ONE));
        s.run(Command::ZoomIn);
        assert_eq!((s.message.as_str(), s.wanted_scale()), ("zoom x1.25", Scale::from_quarters(5)));
        s.run(Command::ZoomIn);
        assert_eq!((s.message.as_str(), s.wanted_scale()), ("zoom x1.5", Scale::from_quarters(6)));
        for _ in 0..12 {
            s.run(Command::ZoomIn);
        }
        assert_eq!((s.message.as_str(), s.wanted_scale()), ("zoom x4, the limit", Scale::MAX));
        s.run(Command::ZoomReset);
        assert_eq!((s.message.as_str(), s.wanted_scale()), ("zoom x1", Scale::ONE));
        s.run(Command::ZoomOut);
        assert_eq!(s.message, "zoom x1, the limit");
    }

    #[test]
    fn every_quarter_scale_needs_a_window_at_least_as_big_as_the_one_below() {
        let sizes: Vec<_> = (Scale::ONE.quarters()..=Scale::MAX.quarters())
            .map(|q| view::min_window_size(Scale::from_quarters(q), view::Shown::all()))
            .collect();
        for pair in sizes.windows(2) {
            assert!(pair[0].0 <= pair[1].0 && pair[0].1 <= pair[1].1, "{pair:?}");
        }
        let one = sizes[0];
        assert_eq!(sizes[4], (2 * one.0, 2 * one.1), "whole scales stay exact");
    }

    #[test]
    fn a_display_at_150_percent_shows_at_1_5_and_zooms_out_to_1() {
        let mut s = session(Scale::from_factor(1.5));
        assert_eq!(s.wanted_scale(), Scale::from_quarters(6));
        s.run(Command::ZoomOut);
        s.run(Command::ZoomOut);
        assert_eq!((s.message.as_str(), s.wanted_scale()), ("zoom x1", Scale::ONE));
    }

    #[test]
    fn fit_to_window_picks_the_biggest_scale_the_window_shows_whole() {
        let mut s = session(Scale::ONE);
        let (w, h) = view::min_window_size(Scale::from_quarters(6), view::Shown::all());
        s.set_window_size(w + 1, h + 1);
        s.run(Command::ZoomToFit);
        assert_eq!((s.message.as_str(), s.wanted_scale()), ("zoom x1.5, fit to the window", Scale::from_quarters(6)));
        let (big_w, big_h) = view::min_window_size(Scale::MAX, view::Shown::all());
        s.set_window_size(big_w * 2, big_h * 2);
        s.run(Command::ZoomToFit);
        assert_eq!(s.wanted_scale(), Scale::MAX, "never over the biggest scale");
        s.set_window_size(320, 200);
        s.run(Command::ZoomToFit);
        assert_eq!(
            (s.message.as_str(), s.wanted_scale()),
            ("zoom x1, the window (320x200) is smaller than the layout: it scrolls", Scale::ONE)
        );
        // From a display at ×2, the zoom saved is the units under it.
        let mut hidpi = session(Scale::whole(2));
        hidpi.set_window_size(w, h);
        hidpi.run(Command::ZoomToFit);
        assert_eq!(hidpi.wanted_scale(), Scale::from_quarters(6));
        assert_eq!(hidpi.chrome.zoom.quarters, -2);
    }

    #[test]
    fn the_zoom_is_saved_and_read_back() {
        let dir = ordrumbox_test_support::scratch_dir("zoom");
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"colorScheme":2}"#).unwrap();
        let mut s = session(Scale::ONE);
        s.open_settings(Some(path.clone()));
        s.load_zoom();
        s.run(Command::ZoomIn);
        s.run(Command::ZoomIn);
        assert_eq!(store::load_setting(&path, ZOOM_KEY), Ok(Some(json::Value::from(0.5))));
        assert!(store::load_setting(&path, "colorScheme").unwrap().is_some(), "the other settings are kept");
        let mut again = session(Scale::whole(2));
        again.open_settings(Some(path.clone()));
        again.load_zoom();
        assert_eq!(again.wanted_scale(), Scale::from_quarters(10), "units from the display's scale");
        // A whole number of units, as earlier versions wrote it, still reads.
        std::fs::write(&path, r#"{"uiZoom":1}"#).unwrap();
        let mut whole = session(Scale::ONE);
        whole.open_settings(Some(path.clone()));
        whole.load_zoom();
        assert_eq!(whole.wanted_scale(), Scale::whole(2));
        for wrong in ["9", "0.3"] {
            std::fs::write(&path, format!(r#"{{"uiZoom":{wrong}}}"#)).unwrap();
            let mut s = session(Scale::ONE);
            s.open_settings(Some(path.clone()));
            s.load_zoom();
            let expected =
                format!("settings.json: uiZoom: {wrong} is not a zoom (a multiple of 0.25 from -3 to 3), none used");
            assert_eq!(s.status, [expected]);
            assert_eq!(s.wanted_scale(), Scale::ONE);
        }
    }

    #[test]
    fn the_text_size_is_the_base_the_zoom_adds_to_and_comes_back_to() {
        let dir = ordrumbox_test_support::scratch_dir("text-size");
        let path = dir.join("settings.json");
        let mut s = session(Scale::ONE);
        s.open_settings(Some(path.clone()));
        s.set_text_size(TextSize::Large).unwrap();
        assert_eq!(
            (s.message.as_str(), s.wanted_scale()),
            ("text size: large (+25 %), zoom x1.25", Scale::from_quarters(5))
        );
        s.run(Command::ZoomIn);
        assert_eq!(s.wanted_scale(), Scale::from_quarters(6), "the zoom over it");
        s.run(Command::ZoomReset);
        assert_eq!(s.wanted_scale(), Scale::from_quarters(5), "Ctrl+0: back to the text size");
        let mut again = session(Scale::whole(2));
        again.open_settings(Some(path.clone()));
        again.load_zoom();
        assert_eq!((again.text_size(), again.wanted_scale()), (TextSize::Large, Scale::from_quarters(9)));
        std::fs::write(&path, r#"{"textSize":"huge"}"#).unwrap();
        let mut wrong = session(Scale::ONE);
        wrong.open_settings(Some(path.clone()));
        wrong.load_zoom();
        assert_eq!(
            wrong.status,
            [r#"settings.json: textSize: "huge" is not a text size (normal, large, larger), normal used"#]
        );
        assert_eq!(wrong.wanted_scale(), Scale::ONE);
    }
}
