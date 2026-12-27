//! The grid's vertical scroll, when its tracks do not all fit: the wheel
//! over the rows, a drag of the bar right of the steps, and the cursor's
//! row brought in sight.

use super::Session;
use super::session_chrome::GridHold;
use crate::scale::Scale;
use crate::stage_view::StageLayout;

/// The rows a notch of the wheel scrolls.
const WHEEL_ROWS: isize = 1;

impl Session {
    /// A press at `(x, y)` on the rows' scroll bar takes hold of it; whether
    /// it was on it.
    pub fn grid_rows_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let on_bar = self.grid_layout(size).and_then(|l| l.row_bar()).is_some_and(|bar| bar.contains(x, y));
        if on_bar {
            self.chrome.grid_hold = Some(GridHold::Rows);
            self.grid_rows_held(size, y);
        }
        on_bar
    }

    /// The rows' bar held, moved to `y`; whether to redraw.
    pub(super) fn grid_rows_held(&mut self, size: (i32, i32, Scale), y: i32) -> bool {
        let Some(layout) = self.grid_layout(size) else { return false };
        let Some(bar) = layout.row_bar() else { return false };
        let before = self.chrome.row_window;
        self.chrome.row_window.scroll_to(layout.first_row_at(bar, y), layout.tracks(), layout.total_tracks());
        before != self.chrome.row_window
    }

    /// The plain wheel over the rows scrolls them, when they do not all fit;
    /// whether it did.
    pub(super) fn grid_rows_wheel(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32), lines: isize) -> bool {
        let Some(layout) = self.grid_layout(size) else { return false };
        if lines == 0 || layout.row_bar().is_none() || !layout.rows_area().contains(x, y) {
            return false;
        }
        // The rows shown from the layout's first one: it is kept within the pattern.
        self.chrome.row_window.scroll_to(layout.rows().start, layout.tracks(), layout.total_tracks());
        self.chrome.row_window.scroll_by(-lines * WHEEL_ROWS, layout.tracks(), layout.total_tracks());
        true
    }

    /// Bring the cursor's row in sight of the grid, its ring of Orbit or its line by the stage.
    pub(super) fn follow_rows(&mut self, size: (i32, i32, Scale)) {
        let shown = self.grid_layout(size).map(|grid| (grid.tracks(), grid.total_tracks()));
        let shown = shown.or_else(|| self.orbit_layout(size).map(|orbit| (orbit.tracks().len(), orbit.track_count())));
        let list_of = |stage: StageLayout| stage.list().map(|list| (list.tracks().len(), list.track_count()));
        let shown = shown.or_else(|| self.stage_layout(size).and_then(list_of));
        let Some((shown, total)) = shown else { return };
        let cursor = self.selection.cursor.map(|c| c.track);
        self.chrome.row_window.follow(cursor, shown, total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::session_types::WheelMode;
    use crate::test_support::SIZE;
    use crate::view::Spot;
    use ordrumbox_core::Library;

    /// More tracks than the window has rows for.
    fn session() -> Session {
        let tracks: Vec<String> = (0..64).map(|i| format!(r#"{{"name":"T{i}"}}"#)).collect();
        let json = format!(r#"{{"patterns":[{{"name":"p","tracks":[{}]}}]}}"#, tracks.join(","));
        let mut s = Session::for_tests(Library::parse(&json).unwrap().0);
        s.set_size(SIZE);
        s
    }

    #[test]
    fn the_wheel_the_bar_and_the_cursor_scroll_the_rows() {
        let mut s = session();
        let layout = s.grid_layout(SIZE).unwrap();
        let bar = layout.row_bar().expect("a bar");
        assert!(bar.right() <= s.body(SIZE).main_w, "in the margin");
        let area = layout.rows_area();
        assert!(s.grid_wheel(SIZE, (area.x + 2, area.y + 2), (0, -3), WheelMode::Plain));
        let scrolled = s.grid_layout(SIZE).unwrap();
        assert_eq!(scrolled.rows().start, 3);
        assert_eq!(scrolled.add_track_rect(), layout.add_track_rect(), "nothing moves");
        let name = scrolled.name_rect(3);
        assert_eq!(s.grid_spot_at(SIZE, name.x + 1, name.y + 1), Some(Spot::Name(3)));
        assert!(s.grid_rows_press(SIZE, bar.x + 1, bar.bottom() - 1));
        s.mouse_up();
        assert_eq!(s.grid_layout(SIZE).unwrap().rows().end, 64);
        s.selection.cursor = Some(ordrumbox_logic::block::StepAt { track: 1, beat: 0, step: 0 });
        s.follow_rows(SIZE);
        assert_eq!(s.grid_layout(SIZE).unwrap().rows().start, 1);
    }
}
