//! The lasso of the song panel: a drag from the bare grid selects the clips
//! its rectangle of rows and measures touches, added to those selected when
//! Shift is held.

use super::Session;
use crate::song_panel::{DragSource, LassoArea};
use crate::song_view::SongLayout;

impl Session {
    /// A press on the bare grid, row `row` at `measure`: a drag from it
    /// selects, keeping the clips of `base`.
    pub(super) fn press_lasso(&mut self, base: &[usize], (row, measure): (usize, u32), (x, y): (i32, i32)) {
        self.song_panel.clips_mut().start_lasso(base);
        self.press_song_drag(DragSource::Lasso { row, measure }, x, y);
    }

    /// The lasso under way: the row and measure it was pressed on and those
    /// the pointer is on.
    pub(super) fn song_lasso(&self, layout: &SongLayout) -> Option<LassoArea> {
        let drag = self.live_song_drag()?;
        drag.lasso(layout, self.song_scroll(layout, self.song_grid_rows()), self.song_rows().len())
    }

    /// The clips the lasso touches selected, with those it started with.
    pub(super) fn lasso_select(&mut self, layout: &SongLayout) {
        let (Some(area), Some(song)) = (self.song_lasso(layout), self.song()) else { return };
        let selected = self.song_panel.clips().lassoed(song, &self.song_rows(), area);
        self.select_clips(&selected);
    }
}
