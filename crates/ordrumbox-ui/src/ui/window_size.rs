//! The window's size as the UI asks for it: the layout whole when the screen
//! has the room, at start and after a larger text size is chosen.

use super::Ui;
use crate::scale::Scale;
use crate::scroll::MIN_WINDOW;
use crate::view;

/// The height, in scale units at the display's scale, a screen keeps for the
/// window's title and the system's own bars.
const SYSTEM_BARS: i32 = 90;

impl Ui {
    /// The size, in physical pixels, of the first window on a display at
    /// `display` whose screen has `screen` pixels, if the system tells it: the
    /// whole layout, every panel shown, or as much of it as the screen holds.
    #[must_use]
    pub fn first_size(&mut self, display: Scale, screen: Option<(i32, i32)>) -> (i32, i32) {
        self.session.set_display_scale(display);
        let needed = view::min_window_size(self.session.wanted_scale(), view::Shown::all());
        within(needed, screen, display)
    }

    /// The size the window grows to after a larger text size was chosen, on
    /// a screen of `screen` pixels; `None` when it is large enough, or was not asked.
    pub fn take_grown_size(&mut self, screen: Option<(i32, i32)>) -> Option<(i32, i32)> {
        if !self.session.take_text_size_change() {
            return None;
        }
        let needed = within(self.needed_size(), screen, self.display);
        let grown = (needed.0.max(self.window.0), needed.1.max(self.window.1));
        (grown != self.window).then_some(grown)
    }
}

/// `size` on a `screen` at the scale `display`: no larger than its room, no
/// smaller than the smallest window.
fn within(size: (i32, i32), screen: Option<(i32, i32)>, display: Scale) -> (i32, i32) {
    let least = MIN_WINDOW.map(|side| side * display);
    let (width, height) = screen.map_or(size, |(w, h)| (size.0.min(w), size.1.min(h - SYSTEM_BARS * display)));
    (width.max(least[0]), height.max(least[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    #[test]
    fn the_window_holds_the_layout_at_the_display_s_scale_or_what_the_screen_can() {
        let mut ui = Ui::new(Session::for_tests(ordrumbox_core::Library::default()));
        for quarters in [4, 5, 7, 8] {
            let scale = Scale::from_quarters(quarters);
            let (width, height) = ui.first_size(scale, None);
            ui.set_size(width, height, scale);
            assert!(!ui.viewport((width, height)).scrolls(), "x{scale}: nothing scrolls");
        }
        let low = ui.first_size(Scale::ONE, Some((1366, 768)));
        assert_eq!(low, (1280, 768 - SYSTEM_BARS));
        ui.set_size(low.0, low.1, Scale::ONE);
        assert_eq!(ui.take_grown_size(None), None, "nothing asked");
    }

    #[test]
    fn a_larger_text_makes_the_window_grow_once() {
        let mut ui = Ui::new(Session::for_tests(ordrumbox_core::Library::default()));
        let (width, height) = ui.first_size(Scale::ONE, None);
        ui.set_size(width, height, Scale::ONE);
        // Without a settings file the size is not kept, and said so: it is used all the same.
        ui.session.choose_text_size(crate::text_size::TextSize::Large);
        let grown = ui.take_grown_size(Some((2560, 1440))).expect("the layout needs more room");
        assert!(grown.0 > width && grown.1 > height);
        assert_eq!(ui.take_grown_size(Some((2560, 1440))), None);
    }
}
