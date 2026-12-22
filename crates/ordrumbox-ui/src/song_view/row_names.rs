//! The rows' names in the frozen column, each with the mute and the solo of
//! its row, and a line under each row of the patterns' part of the grid.

use super::cartoon::draw_row as draw_cartoon_row;
use super::draw::Page;
use super::*;
use crate::theme::Look;
use ordrumbox_core::Switch;

/// A row's switch: its side, and the gap after it (scale units).
const SWITCH: i32 = 12;
const SWITCH_GAP: i32 = 2;
const SWITCHES: [(Switch, &str); 2] = [(Switch::Mute, "M"), (Switch::Solo, "S")];

impl SongLayout {
    /// Where the mark of a row's menu starts, at the right end of its name's cell.
    pub(super) fn menu_mark_x(&self) -> i32 {
        let s = self.scale;
        self.body_left() - 8 * s - text_width(MENU_MARK, s)
    }

    /// Row `row`'s name cell, its top at `top`: the whole height of the row.
    pub(super) fn name_cell(&self, top: i32) -> Rect {
        Rect::new(self.grid.x, top, self.label_width(), self.row_height())
    }

    /// Where `switch` of row `row` is, `first` being the first row shown:
    /// left of the mark of the row's menu.
    pub(super) fn row_switch_rect(&self, row: usize, first: usize, switch: Switch) -> Rect {
        let s = self.scale;
        let end = self.menu_mark_x() - 2 * s;
        let from_end = match switch {
            Switch::Mute => 2,
            Switch::Solo => 1,
        };
        let x = end - from_end * (SWITCH + SWITCH_GAP) * s;
        Rect::new(x, self.row_y(row, first) + (self.row_height() - SWITCH * s) / 2, SWITCH * s, SWITCH * s)
    }

    /// The switch of row `row` at `(x, y)`; a missing pattern's row has none.
    pub(super) fn row_switch_at(&self, view: &SongView, row: usize, x: i32, y: i32) -> Option<Switch> {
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
        let is_hovered = matches!(view.hovered, Some(SongSpot::RowName(r) | SongSpot::RowSwitch(r, _)) if r == k);
        if theme::look() == Look::Cartoon {
            draw_cartoon_row(canvas, view, layout, (k, is_hovered), page);
            continue;
        }
        line(canvas, k);
        let text_y = layout.name_cell(y).text_top(s);
        if is_hovered {
            draw_hovered_name(canvas, layout, y);
        }
        let name_end = layout.row_switch_rect(k, page.first_row, Switch::Mute).x - 2 * s;
        let name = fit(&row.name, name_end - layout.grid.x, s);
        let is_current = view.current_pattern == Some(row.id.as_str());
        if is_current {
            // In the margin left of the names: nothing moves.
            canvas.fill_rect(layout.grid.x - 6 * s, y + 2 * s, 2 * s, layout.row_height() - 5 * s, theme::ACCENT);
        }
        let color = match (row.orphan, is_current) {
            (true, _) => theme::on_ground(ORPHAN),
            (false, true) => theme::on_ground(theme::ACCENT),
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

/// A name of the frozen column under the pointer, its row's top at `top`:
/// a lighter cell, over the row's line, and at its right end the mark of its menu.
pub(super) fn draw_hovered_name(canvas: &mut Canvas, layout: &SongLayout, top: i32) {
    let s = layout.scale;
    let cell = layout.name_cell(top);
    canvas.fill_rect(cell.x - 2 * s, top, cell.w - 4 * s, cell.h - s.px(), theme::highlight());
    canvas.text(layout.menu_mark_x(), cell.text_top(s), MENU_MARK, s, theme::muted());
}

/// The mute and the solo of row `k`, of pattern `id`, lit when on.
pub(super) fn draw_switches(
    canvas: &mut Canvas,
    view: &SongView,
    layout: &SongLayout,
    (k, id): (usize, &str),
    first: usize,
) {
    let s = layout.scale;
    for (switch, label) in SWITCHES {
        let r = layout.row_switch_rect(k, first, switch);
        let is_on = view.song.is_some_and(|song| song.is_row_switched(id, switch));
        let lit = match switch {
            Switch::Mute => theme::ALERT,
            Switch::Solo => theme::VALUE,
        };
        let is_hovered = view.hovered == Some(SongSpot::RowSwitch(k, switch));
        let back = match (is_on, is_hovered) {
            (true, _) => lit,
            (false, true) => theme::highlight(),
            (false, false) => theme::line(),
        };
        match theme::look() {
            Look::Flat => canvas.fill_rect(r.x, r.y, r.w, r.h, back),
            Look::Cartoon => super::cartoon::draw_switch(canvas, r, if is_on { lit } else { theme::panel() }, s),
        }
        let ink = if is_on { theme::on_accent(theme::bg()) } else { theme::muted() };
        canvas.text(r.x + (r.w - text_width(label, s)) / 2, r.text_top(s), label, s, ink);
    }
}
