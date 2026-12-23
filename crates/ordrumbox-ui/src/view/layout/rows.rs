//! The rows of the grid's [`Layout`] when they do not all fit: which are
//! shown, and the vertical scroll bar in the margin right of the steps.

use std::ops::Range;

use super::Layout;
use crate::panel::Rect;
use crate::panel::scroll_thumb;

/// The width of the rows' bar, per scale unit.
const BAR_WIDTH: i32 = 8;
/// The gap left of the rows' bar, per scale unit.
const BAR_GAP: i32 = 4;

impl Layout {
    /// The layout with its rows from track `first`, kept so that the last
    /// page is full.
    #[must_use]
    pub fn scrolled(mut self, first: usize) -> Self {
        self.first_track = first.min(self.total_tracks.saturating_sub(self.tracks));
        self
    }

    /// The tracks shown.
    #[must_use]
    pub fn rows(&self) -> Range<usize> {
        self.first_track..self.first_track + self.tracks
    }

    /// The pattern's tracks.
    #[must_use]
    pub const fn total_tracks(&self) -> usize {
        self.total_tracks
    }

    /// The rows' scroll bar, when they do not all fit. It sits in the
    /// window's margin: nothing moves when it appears.
    #[must_use]
    pub fn row_bar(&self) -> Option<Rect> {
        (self.tracks > 0 && self.tracks < self.total_tracks).then(|| {
            let x = self.grid_left + self.grid_width + BAR_GAP * self.scale;
            Rect::new(x, self.top, BAR_WIDTH * self.scale, self.tracks as i32 * self.row)
        })
    }

    /// The rows' bar thumb `(start, len)`, down its bar.
    #[must_use]
    pub fn row_thumb(&self, bar: Rect) -> (i32, i32) {
        scroll_thumb::thumb(
            (bar.y, bar.h),
            self.first_track,
            self.tracks,
            self.total_tracks,
            scroll_thumb::MIN_THUMB * self.scale,
        )
    }

    /// The first row that puts the thumb centred on `y`.
    #[must_use]
    pub fn first_row_at(&self, bar: Rect, y: i32) -> usize {
        scroll_thumb::first_at((bar.y, bar.h), y, self.tracks, self.total_tracks, scroll_thumb::MIN_THUMB * self.scale)
    }

    /// The area whose wheel scrolls the rows: from the switches to the bar.
    #[must_use]
    pub fn rows_area(&self) -> Rect {
        let right = self.grid_left + self.grid_width + (BAR_GAP + BAR_WIDTH) * self.scale;
        Rect::new(self.left, self.top, right - self.left, self.tracks as i32 * self.row)
    }
}
