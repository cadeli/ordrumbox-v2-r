//! The lasso of the song panel: a drag from the bare grid selects the clips
//! its rectangle of rows and measures touches, added to those selected when
//! Shift is held.

use super::Session;
use super::session_song_panel::DragSource;
use crate::song_view::SongLayout;

impl Session {
    /// A press on the bare grid, row `row` at `measure`: a drag from it
    /// selects, keeping the clips of `base`.
    pub(super) fn press_lasso(&mut self, base: &[usize], (row, measure): (usize, u32), (x, y): (i32, i32)) {
        self.song_panel.set_lasso_base(base);
        self.press_song_drag(DragSource::Lasso { row, measure }, x, y);
    }

    /// The lasso under way: the row and measure it was pressed on and those
    /// the pointer is on.
    pub(super) fn song_lasso(&self, layout: &SongLayout) -> Option<((usize, u32), (usize, u32))> {
        let drag = self.live_song_drag()?;
        let DragSource::Lasso { row, measure } = drag.source else { return None };
        let (first_measure, first_row) = self.song_scroll(layout, self.song_grid_rows());
        let last_row = self.song_rows().len().checked_sub(1)?;
        let to = (layout.drop_row(drag.y, first_row).min(last_row), layout.measure_at(drag.x, first_measure));
        Some(((row, measure), to))
    }

    /// The clips the lasso touches selected, with those it started with.
    pub(super) fn lasso_select(&mut self, layout: &SongLayout) {
        let Some(((a_row, a), (b_row, b))) = self.song_lasso(layout) else { return };
        let rows = self.song_rows();
        let Some(song) = self.song() else { return };
        let (low, high) = (f64::from(a.min(b)), f64::from(a.max(b)) + 1.0);
        let is_touched = |clip: &ordrumbox_core::SongClip| {
            let start = f64::from(clip.start_measure);
            let row = rows.iter().position(|row| row.id == clip.pattern_id);
            row.is_some_and(|row| (a_row.min(b_row)..=a_row.max(b_row)).contains(&row))
                && start < high
                && clip.end_measure() > low
        };
        let base = self.song_panel.lasso_base();
        let selected: Vec<usize> = song
            .clips
            .iter()
            .enumerate()
            .filter(|&(i, clip)| base.contains(&i) || is_touched(clip))
            .map(|(i, _)| i)
            .collect();
        self.select_clips(&selected);
    }
}
