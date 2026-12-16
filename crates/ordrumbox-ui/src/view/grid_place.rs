//! What of the session places the grid in the main editor: the one source
//! of its layout for the drawing, the hit tests and the panel's items.

use super::beat_window::BeatWindow;
use super::body::Body;
use super::layout::Layout;
use crate::scale::Scale;
use ordrumbox_core::Pattern;

/// The beats, the lane's height and the first track row the grid shows.
#[derive(Debug, Clone, Copy, Default)]
pub struct GridPlace {
    /// The beats of the pattern the grid shows.
    pub beat_window: BeatWindow,
    /// The lane's height the user set, in scale units; `None`: automatic.
    pub lane_height: Option<i32>,
    /// The first track row the grid shows.
    pub first_row: usize,
}

impl GridPlace {
    /// The grid of `pattern` in the main editor of `body`, with
    /// `status_count` message lines in the footer.
    #[must_use]
    pub fn layout(self, body: &Body, scale: Scale, pattern: &Pattern, status_count: usize) -> Layout {
        Layout::new(body.main_w, body.editor_h, scale, pattern, status_count, self.beat_window, self.lane_height)
            .scrolled(self.first_row)
    }
}
