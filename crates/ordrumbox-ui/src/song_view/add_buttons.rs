//! The song's two add buttons: + NEW PATTERN on a row of its own between the
//! pattern rows and the automation lanes, + NEW AUTOMATION under the rows and
//! the lanes. The automation button's room is kept whether it shows, so a
//! song without clips does not move the rows.

use super::*;
use crate::panel::{self, Item, Kind, draw_label_in};

/// An add button, as the grid's add-track button.
const ADD_HEIGHT: i32 = 14;
/// The gap above the add-automation button.
const ADD_GAP: i32 = 4;
const ADD_PATTERN_LABEL: &str = "+ NEW PATTERN";
const ADD_AUTOMATION_LABEL: &str = "+ NEW AUTOMATION";

impl SongLayout {
    /// What the add-automation button takes under the rows and the lanes.
    pub(super) fn add_automation_height(&self) -> i32 {
        (ADD_GAP + ADD_HEIGHT) * self.scale
    }

    /// The add-pattern button, on the row after the pattern rows; `None` when
    /// that row is off the page.
    #[must_use]
    pub fn add_pattern_rect(&self, view: &SongView) -> Option<Rect> {
        let row = view.rows.len();
        let first = view.scroll.1;
        if row < first || row >= first + self.visible_rows() {
            return None;
        }
        let s = self.scale;
        let y = self.row_y(row, first) + (self.row_height() - ADD_HEIGHT * s) / 2;
        Some(Rect::new(self.grid.x, y, self.add_button_width(), ADD_HEIGHT * s))
    }

    /// The add-automation button, under the last row shown.
    #[must_use]
    pub fn add_automation_rect(&self, view: &SongView) -> Rect {
        let s = self.scale;
        let shown = self.visible_rows().min(view.row_count().saturating_sub(view.scroll.1));
        let y = self.body_top() + shown as i32 * self.row_height() + ADD_GAP * s;
        Rect::new(self.grid.x, y, self.add_button_width(), ADD_HEIGHT * s)
    }

    /// The width of an add button: the row names' column, less a margin.
    fn add_button_width(&self) -> i32 {
        self.label_width() - 4 * self.scale
    }
}

/// The buttons: the add-pattern one on its row of the flow, then the
/// add-automation one once the song has clips.
pub(super) fn draw_add_buttons(canvas: &mut Canvas, view: &SongView, layout: &SongLayout) {
    if let Some(rect) = layout.add_pattern_rect(view) {
        draw_button(canvas, rect, ADD_PATTERN_LABEL, layout);
    }
    if view.song.is_some_and(|song| !song.clips.is_empty()) {
        draw_button(canvas, layout.add_automation_rect(view), ADD_AUTOMATION_LABEL, layout);
    }
}

/// A button at `r`: its frame, its label centred.
fn draw_button(canvas: &mut Canvas, r: Rect, label: &str, layout: &SongLayout) {
    if theme::look() == theme::Look::Cartoon {
        let button = Item::new(None, r, Kind::Button { label: label.into(), on: false }).on_card();
        return panel::draw(canvas, &[button], None, layout.scale);
    }
    canvas.fill_rect(r.x, r.y, r.w, r.h, theme::line());
    draw_label_in(canvas, r, label, theme::text(), layout.scale);
}
