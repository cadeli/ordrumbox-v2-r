//! File > Demos: every demo style as a tile of one grid, the chosen one
//! summed up below; then the songs and patterns of the style opened, each
//! with a sketch of what it plays, and its description. The browser only
//! chooses: `session_demo_browser.rs` loads what is chosen.
//!
//! The panel keeps one size and one place whatever it shows: the grid and
//! the list share the same area and its scroll bar, the summary its fixed
//! lines.

use ordrumbox_logic::demo_catalog::{DemoItem, DemoStyle};

use crate::overlay_key::OverlayKey;
use crate::panel::{Step, in_sight};

mod draw;
mod layout;
mod sketch;
pub use draw::draw;
pub use layout::DemoLayout;
use layout::TILE_COLUMNS;

/// What a key or a click asks of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Browsing,
    Close,
    /// Load `item` of style `style` into the library.
    Load {
        style: usize,
        item: DemoItem,
    },
}

/// Where the browser is: on the tiles (`style` is `None`), or in the list
/// of a style; the tile and the list row chosen, and the first row of tiles
/// and of the list shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemoBrowser {
    style: Option<usize>,
    tile: usize,
    row: usize,
    first_tile_row: usize,
    first_row: usize,
}

impl DemoBrowser {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Open style `index`, on its first item.
    fn open(&mut self, index: usize) {
        self.style = Some(index);
        self.tile = index;
        self.row = 0;
        self.first_row = 0;
    }

    /// Back to the tiles, on the style that was open.
    fn back(&mut self) {
        self.style = None;
    }

    /// A key: arrows move, Enter opens or loads, Backspace goes back, Esc closes.
    pub fn key(&mut self, key: &OverlayKey, styles: &[DemoStyle]) -> Outcome {
        match (self.style, key) {
            (_, OverlayKey::Escape) => return Outcome::Close,
            (None, OverlayKey::Enter) if self.tile < styles.len() => self.open(self.tile),
            (None, OverlayKey::Side(step)) => {
                let delta = match step {
                    Step::Previous => -1,
                    Step::Next => 1,
                };
                self.tile = moved(self.tile, delta, styles.len());
            }
            // Up and down, and the wheel: one row of tiles.
            (None, OverlayKey::Move(delta)) => self.tile = moved_by_row(self.tile, delta.signum(), styles.len()),
            (None, OverlayKey::Edge(edge)) => self.tile = edge.index_in(styles.len()),
            (Some(s), OverlayKey::Enter) => {
                let item = styles.get(s).and_then(|style| style.item(self.row));
                if let Some(item) = item {
                    return Outcome::Load { style: s, item };
                }
            }
            (Some(_), OverlayKey::Back | OverlayKey::Side(Step::Previous)) => self.back(),
            (Some(s), OverlayKey::Move(delta)) => {
                self.row = moved(self.row, *delta, item_count(styles, s));
            }
            (Some(s), OverlayKey::Edge(edge)) => self.row = edge.index_in(item_count(styles, s)),
            _ => {}
        }
        Outcome::Browsing
    }

    /// A click at `(x, y)`: outside the panel closes, on a tile opens it, on
    /// the scroll bar brings what is there in sight, on the back line goes
    /// back, on an item loads it.
    pub fn click(&mut self, layout: &DemoLayout, styles: &[DemoStyle], x: i32, y: i32) -> Outcome {
        if !layout.panel.contains(x, y) {
            return Outcome::Close;
        }
        if layout.bar.contains(x, y) {
            self.scroll_to(layout, styles, y);
            return Outcome::Browsing;
        }
        let Some(s) = self.style else {
            if let Some(tile) = layout.tile_at(self.first_tile_row, x, y).filter(|&t| t < styles.len()) {
                self.open(tile);
            }
            return Outcome::Browsing;
        };
        if layout.back_line().contains(x, y) {
            self.back();
        } else if let Some(row) = layout.row_at(self.first_row, x, y) {
            let item = styles.get(s).and_then(|style| style.item(row));
            if let Some(item) = item {
                self.row = row;
                return Outcome::Load { style: s, item };
            }
        }
        Outcome::Browsing
    }

    /// The grid or the list scrolled to `y` of the bar; the one chosen comes
    /// along, so that it stays among those shown.
    fn scroll_to(&mut self, layout: &DemoLayout, styles: &[DemoStyle], y: i32) {
        match self.style {
            None => {
                let rows = tile_row_count(styles.len());
                self.first_tile_row = layout.first_at(y, layout.tile_rows, rows);
                let column = self.tile % TILE_COLUMNS;
                let row = shown_nearest(self.tile / TILE_COLUMNS, self.first_tile_row, layout.tile_rows);
                self.tile = (row * TILE_COLUMNS + column).min(styles.len().saturating_sub(1));
            }
            Some(s) => {
                self.first_row = layout.first_at(y, layout.list_rows, item_count(styles, s));
                self.row = shown_nearest(self.row, self.first_row, layout.list_rows);
            }
        }
    }

    /// The first rows of tiles and of the list shown, so that the chosen
    /// ones are: after a key or a click, before the panel is drawn.
    pub fn follow(&mut self, layout: &DemoLayout) {
        self.first_tile_row = in_sight(self.first_tile_row, self.tile / TILE_COLUMNS, layout.tile_rows);
        self.first_row = in_sight(self.first_row, self.row, layout.list_rows);
    }
}

/// The row nearest to `row` among the `shown` ones from `first`.
fn shown_nearest(row: usize, first: usize, shown: usize) -> usize {
    row.clamp(first, first + shown.saturating_sub(1))
}

/// How many rows `count` tiles take.
fn tile_row_count(count: usize) -> usize {
    count.div_ceil(TILE_COLUMNS)
}

/// Tile `index` moved by `rows` in its column, kept among `count` tiles: it
/// stays where it is at the first and the last row, and goes to the last
/// tile of a last row too short for its column.
fn moved_by_row(index: usize, rows: isize, count: usize) -> usize {
    let row = moved(index / TILE_COLUMNS, rows, tile_row_count(count));
    (row * TILE_COLUMNS + index % TILE_COLUMNS).min(count.saturating_sub(1))
}

/// `index` moved by `delta`, kept among `count`.
fn moved(index: usize, delta: isize, count: usize) -> usize {
    index.saturating_add_signed(delta).min(count.saturating_sub(1))
}

fn item_count(styles: &[DemoStyle], s: usize) -> usize {
    styles.get(s).map_or(0, DemoStyle::item_count)
}

#[cfg(test)]
mod tests;
