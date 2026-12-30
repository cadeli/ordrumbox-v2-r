//! Where the parts of the demo browser are in a window.

use crate::font;
use crate::panel::scroll_thumb;
use crate::rect::Rect;
use crate::scale::Scale;

/// Tiles in a row of the grid.
pub(super) const TILE_COLUMNS: usize = 4;
/// Rows of tiles shown at once in a window high enough (more scroll).
const MAX_TILE_ROWS: i32 = 4;
/// The lowest a tile gets, in scale units: its name, its counts and a sketch.
const MIN_TILE_HEIGHT: i32 = 44;
/// The height of a list row, in scale units.
const ROW_HEIGHT: i32 = 15;
/// Lines of a description in the summary, under its two heading lines.
pub(super) const DESCRIPTION_LINES: usize = 5;
/// The widest and tallest the panel gets, in scale units.
const MAX_SIZE: (i32, i32) = (760, 470);
/// The width of the scroll bar, in scale units.
const BAR_WIDTH: i32 = 6;

/// Where the panel's parts are in a window.
#[derive(Debug, Clone, Copy)]
pub struct DemoLayout {
    pub(super) panel: Rect,
    /// The grid of tiles, or the list of a style.
    pub(super) area: Rect,
    /// The scroll bar, in the margin at the right of the area.
    pub(super) bar: Rect,
    /// The summary of the tile or the item chosen, under the area.
    pub(super) summary: Rect,
    /// Rows of tiles shown at once.
    pub(super) tile_rows: usize,
    /// Rows of the list shown at once.
    pub(super) list_rows: usize,
    /// The height of a line of text.
    pub(super) line: i32,
    /// The height of a row of the list.
    pub(super) row_h: i32,
    pub(super) scale: Scale,
}

impl DemoLayout {
    #[must_use]
    pub fn new(width: i32, height: i32, scale: Scale) -> Self {
        let margin = 24 * scale;
        let w = (width - 2 * margin).clamp(160 * scale, MAX_SIZE.0 * scale);
        let h = (height - 2 * margin).clamp(160 * scale, MAX_SIZE.1 * scale);
        let panel = Rect::new((width - w) / 2, (height - h) / 2, w, h);
        let line = font::READING_LINE * scale;
        let row_h = ROW_HEIGHT * scale;
        let pad = 12 * scale;
        let gap = 6 * scale;
        // Title, then the back line (its place kept on the tiles), then the area.
        let area_top = panel.y + pad + 2 * line + 2 * scale;
        let bottom = panel.bottom() - pad - line - 4 * scale;
        let summary_h = (2 + DESCRIPTION_LINES as i32) * line;
        let area_h = (bottom - summary_h - 2 * gap - area_top).max(row_h);
        let bar_w = BAR_WIDTH * scale;
        let area = Rect::new(panel.x + pad, area_top, w - 2 * pad, area_h);
        let bar = Rect::new(area.right() + (pad - bar_w) / 2, area.y, bar_w, area.h);
        let summary = Rect::new(area.x, area.bottom() + 2 * gap, w - 2 * pad, summary_h);
        let tile_rows = (area_h / (MIN_TILE_HEIGHT * scale)).clamp(1, MAX_TILE_ROWS) as usize;
        let list_rows = (area_h / row_h).max(1) as usize;
        Self { panel, area, bar, summary, tile_rows, list_rows, line, row_h, scale }
    }

    /// The rectangle of the tile at `slot` of the grid shown (row by row, from 0).
    pub(super) fn tile_rect(&self, slot: usize) -> Rect {
        let gap = 8 * self.scale;
        let (columns, rows) = (TILE_COLUMNS as i32, self.tile_rows as i32);
        let (column, row) = ((slot % TILE_COLUMNS) as i32, (slot / TILE_COLUMNS) as i32);
        let w = (self.area.w - gap * (columns - 1)) / columns;
        let h = (self.area.h - gap * (rows - 1)) / rows;
        Rect::new(self.area.x + column * (w + gap), self.area.y + row * (h + gap), w, h)
    }

    /// Tiles shown at once.
    pub(super) fn shown_tile_count(&self) -> usize {
        self.tile_rows * TILE_COLUMNS
    }

    /// The tile under `(x, y)`, the grid scrolled to row `first`.
    pub(super) fn tile_at(&self, first: usize, x: i32, y: i32) -> Option<usize> {
        let slot = (0..self.shown_tile_count()).find(|&slot| self.tile_rect(slot).contains(x, y))?;
        Some(first * TILE_COLUMNS + slot)
    }

    /// Start and length of the bar's thumb: `shown` rows of `total` from `first`.
    pub(super) fn thumb(&self, first: usize, shown: usize, total: usize) -> (i32, i32) {
        scroll_thumb::thumb((self.bar.y, self.bar.h), first, shown, total, scroll_thumb::MIN_THUMB * self.scale)
    }

    /// The first row shown once the bar is clicked at `y`: `shown` rows of `total`.
    pub(super) fn first_at(&self, y: i32, shown: usize, total: usize) -> usize {
        scroll_thumb::first_at((self.bar.y, self.bar.h), y, shown, total, scroll_thumb::MIN_THUMB * self.scale)
    }

    /// The line above the list that goes back to the tiles.
    pub(super) fn back_line(&self) -> Rect {
        Rect::new(self.area.x, self.area.y - self.line - 4 * self.scale, self.area.w, self.line)
    }

    /// The rectangle of the list row at `slot` of those shown.
    pub(super) fn row_rect(&self, slot: usize) -> Rect {
        Rect::new(self.area.x, self.area.y + slot as i32 * self.row_h, self.area.w, self.row_h)
    }

    /// The item under `(x, y)`, the list scrolled to `first`.
    pub(super) fn row_at(&self, first: usize, x: i32, y: i32) -> Option<usize> {
        let slot = (0..self.list_rows).find(|&slot| self.row_rect(slot).contains(x, y))?;
        Some(first + slot)
    }
}
