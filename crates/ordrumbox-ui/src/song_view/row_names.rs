//! The rows' names in the frozen column, each with the mute and the solo of
//! its row, and a line under each row of the patterns' part of the grid.

use super::draw::Page;
use super::*;
use ordrumbox_core::RowSwitch;

/// A row's switch: its side, and the gap after it (scale units).
const SWITCH: i32 = 12;
const SWITCH_GAP: i32 = 2;
const SWITCHES: [(RowSwitch, &str); 2] = [(RowSwitch::Mute, "M"), (RowSwitch::Solo, "S")];

impl SongLayout {
    /// Where `switch` of row `row` is, `first` being the first row shown:
    /// left of the room for the mark of the row's menu.
    fn row_switch_rect(&self, row: usize, first: usize, switch: RowSwitch) -> Rect {
        let s = self.scale;
        let end = self.body_left() - 4 * s - text_width(MENU_MARK, s) - 6 * s;
        let from_end = match switch {
            RowSwitch::Mute => 2,
            RowSwitch::Solo => 1,
        };
        let x = end - from_end * (SWITCH + SWITCH_GAP) * s;
        Rect::new(x, self.row_y(row, first) + (self.row_height() - SWITCH * s) / 2, SWITCH * s, SWITCH * s)
    }

    /// The switch of row `row` at `(x, y)`; a missing pattern's row has none.
    pub(super) fn row_switch_at(&self, view: &SongView, row: usize, x: i32, y: i32) -> Option<RowSwitch> {
        if view.rows.get(row).is_none_or(|row| row.orphan) {
            return None;
        }
        SWITCHES
            .into_iter()
            .map(|(switch, _)| switch)
            .find(|&switch| self.row_switch_rect(row, view.scroll.1, switch).contains(x, y))
    }
}

/// The rows: the name in the frozen column, its switches, a line under each,
/// and one under the row of the add-pattern button.
pub(super) fn draw(canvas: &mut Canvas, view: &SongView, layout: &SongLayout, page: &Page) {
    let s = layout.scale;
    let line_w = layout.label_width() + page.body_w;
    let line = |canvas: &mut Canvas, k: usize| {
        let y = layout.row_y(k, page.first_row) + layout.row_height() - s.px();
        canvas.fill_rect(layout.grid.x, y, line_w, s.px(), theme::line());
    };
    for (k, row) in view.rows.iter().enumerate().skip(page.first_row).take(page.shown_rows) {
        let y = layout.row_y(k, page.first_row);
        line(canvas, k);
        let text_y = y + (layout.row_height() - 8 * s) / 2;
        if matches!(view.hovered, Some(SongSpot::RowName(r) | SongSpot::RowSwitch(r, _)) if r == k) {
            draw_hovered_name(canvas, layout, (y, layout.row_height() - s.px()), text_y);
        }
        let name_end = layout.row_switch_rect(k, page.first_row, RowSwitch::Mute).x - 2 * s;
        let name = fit(&row.name, name_end - layout.grid.x, s);
        let is_current = view.current_pattern == Some(row.id.as_str());
        if is_current {
            // In the margin left of the names: nothing moves.
            canvas.fill_rect(layout.grid.x - 6 * s, y + 2 * s, 2 * s, layout.row_height() - 5 * s, theme::ACCENT);
        }
        let color = match (row.orphan, is_current) {
            (true, _) => ORPHAN,
            (false, true) => theme::ACCENT,
            (false, false) => theme::text(),
        };
        canvas.text(layout.grid.x, text_y, &name, s, color);
        if !row.orphan {
            draw_switches(canvas, view, layout, (k, &row.id), page.first_row);
        }
    }
    // The add-pattern button's row, closed off from the lanes.
    let add_row = view.rows.len();
    if (page.first_row..page.first_row + page.shown_rows).contains(&add_row) {
        line(canvas, add_row);
    }
}

/// A name of the frozen column under the pointer, its row at `(top, height)`:
/// a lighter cell and, at its right end, the mark of its menu.
pub(super) fn draw_hovered_name(canvas: &mut Canvas, layout: &SongLayout, (top, height): (i32, i32), text_y: i32) {
    let s = layout.scale;
    let w = layout.label_width() - 4 * s;
    canvas.fill_rect(layout.grid.x - 2 * s, top, w, height, theme::highlight());
    canvas.text(layout.grid.x + w - 4 * s - text_width(MENU_MARK, s), text_y, MENU_MARK, s, theme::muted());
}

/// The mute and the solo of row `k`, of pattern `id`, lit when on.
fn draw_switches(canvas: &mut Canvas, view: &SongView, layout: &SongLayout, (k, id): (usize, &str), first: usize) {
    let s = layout.scale;
    for (switch, label) in SWITCHES {
        let r = layout.row_switch_rect(k, first, switch);
        let is_on = view.song.is_some_and(|song| song.is_row_switched(id, switch));
        let lit = match switch {
            RowSwitch::Mute => theme::ALERT,
            RowSwitch::Solo => theme::VALUE,
        };
        let is_hovered = view.hovered == Some(SongSpot::RowSwitch(k, switch));
        let back = match (is_on, is_hovered) {
            (true, _) => lit,
            (false, true) => theme::highlight(),
            (false, false) => theme::line(),
        };
        canvas.fill_rect(r.x, r.y, r.w, r.h, back);
        let ink = if is_on { theme::bg() } else { theme::muted() };
        canvas.text(r.x + (r.w - text_width(label, s)) / 2, r.y + (r.h - 8 * s) / 2, label, s, ink);
    }
}
