//! File > Demos: the demo styles as one row of coloured tiles, scrolled by
//! the arrows at its sides and the bar under it, the chosen one summed up
//! below; then the songs and patterns of the style opened, each with its
//! description. The browser only chooses: `session_demo_browser.rs` loads
//! what is chosen.
//!
//! The panel keeps one size and one place whatever it shows: the row and
//! the list share the same area, the summary its fixed lines.

use ordrumbox_logic::demo_catalog::{DemoItem, DemoStyle};

use crate::canvas::{self, Canvas, fit};
use crate::panel::{Rect, Step};
use crate::scale::Scale;
use crate::session::OverlayKey;
use crate::song_view::wrap;
use crate::theme::{self, ACCENT, FOCUS};

/// Tiles the row shows at once (more scroll).
const VISIBLE_TILES: usize = 4;
/// Lines of a description in the summary, under its two heading lines.
const DESCRIPTION_LINES: usize = 3;
/// The widest and tallest the panel gets, in scale units.
const MAX_SIZE: (i32, i32) = (720, 400);
/// The width of an arrow button at a side of the row, in scale units.
const ARROW_WIDTH: i32 = 30;
/// The height of the scroll bar under the row, in scale units.
const BAR_HEIGHT: i32 = 8;
/// The shortest the scroll bar's thumb gets, in scale units.
const MIN_THUMB: i32 = 16;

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
/// of a style; the tile and the row chosen, and the first of each shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemoBrowser {
    style: Option<usize>,
    tile: usize,
    row: usize,
    first_tile: usize,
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

    /// The row scrolled by `pages` of tiles (negative: to the left), as
    /// far as it goes; the tile chosen stays among those shown.
    fn page(&mut self, pages: isize, count: usize) {
        let last_first = count.saturating_sub(VISIBLE_TILES);
        self.first_tile = self.first_tile.saturating_add_signed(pages * VISIBLE_TILES as isize).min(last_first);
        let last_shown = (self.first_tile + VISIBLE_TILES).min(count).saturating_sub(1);
        self.tile = self.tile.clamp(self.first_tile, last_shown.max(self.first_tile));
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
            // Up and down, and the wheel: one row of tiles, so along it.
            (None, OverlayKey::Move(delta)) => self.tile = moved(self.tile, delta.signum(), styles.len()),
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
    /// an arrow or the bar beside its thumb scrolls a page, on the back line
    /// goes back, on an item loads it.
    pub fn click(&mut self, layout: &DemoLayout, styles: &[DemoStyle], x: i32, y: i32) -> Outcome {
        if !layout.panel.contains(x, y) {
            return Outcome::Close;
        }
        match self.style {
            None => self.tiles_click(layout, styles.len(), x, y),
            Some(s) => {
                if layout.back_line().contains(x, y) {
                    self.back();
                } else if let Some(row) = layout.row_at(self.first_row, x, y) {
                    let item = styles.get(s).and_then(|style| style.item(row));
                    if let Some(item) = item {
                        self.row = row;
                        return Outcome::Load { style: s, item };
                    }
                }
            }
        }
        Outcome::Browsing
    }

    /// A click on the row of `count` tiles, its arrows or its bar.
    fn tiles_click(&mut self, layout: &DemoLayout, count: usize, x: i32, y: i32) {
        if layout.previous.contains(x, y) {
            self.page(-1, count);
        } else if layout.next.contains(x, y) {
            self.page(1, count);
        } else if layout.bar.contains(x, y) {
            let thumb = layout.thumb(self.first_tile, count);
            if x < thumb.x {
                self.page(-1, count);
            } else if x >= thumb.x + thumb.w {
                self.page(1, count);
            }
        } else if let Some(tile) = layout.tile_at(self.first_tile, x, y).filter(|&t| t < count) {
            self.open(tile);
        }
    }

    /// The first tile and list row shown, so that the chosen ones are:
    /// after a key or a click, before the panel is drawn.
    pub fn follow(&mut self, layout: &DemoLayout) {
        self.first_tile = scrolled_to(self.first_tile, self.tile, VISIBLE_TILES);
        self.first_row = scrolled_to(self.first_row, self.row, layout.list_rows);
    }
}

/// `index` moved by `delta`, kept among `count`.
fn moved(index: usize, delta: isize, count: usize) -> usize {
    index.saturating_add_signed(delta).min(count.saturating_sub(1))
}

/// The first of `shown` rows from `first`, moved as little as can be so
/// that row `at` is among them.
fn scrolled_to(first: usize, at: usize, shown: usize) -> usize {
    first.min(at).max((at + 1).saturating_sub(shown.max(1)))
}

fn item_count(styles: &[DemoStyle], s: usize) -> usize {
    styles.get(s).map_or(0, DemoStyle::item_count)
}

/// Where the panel's parts are in a window.
#[derive(Debug, Clone, Copy)]
pub struct DemoLayout {
    panel: Rect,
    /// The list of a style; on the tiles, the arrows, the row and the bar.
    area: Rect,
    /// The tiles shown, between the arrows.
    row: Rect,
    previous: Rect,
    next: Rect,
    /// The scroll bar, under the row.
    bar: Rect,
    /// The summary of the tile or the item chosen, under the area.
    summary: Rect,
    list_rows: usize,
    line: i32,
    scale: Scale,
}

impl DemoLayout {
    #[must_use]
    pub fn new(width: i32, height: i32, scale: Scale) -> Self {
        let margin = 24 * scale;
        let w = (width - 2 * margin).clamp(160 * scale, MAX_SIZE.0 * scale);
        let h = (height - 2 * margin).clamp(160 * scale, MAX_SIZE.1 * scale);
        let panel = Rect::new((width - w) / 2, (height - h) / 2, w, h);
        let line = 12 * scale;
        let pad = 12 * scale;
        let gap = 6 * scale;
        // Title, then the back line (its place kept on the tiles), then the area.
        let area_top = panel.y + pad + 2 * line;
        let bottom = panel.y + h - pad - line - 4 * scale;
        let summary_h = (2 + DESCRIPTION_LINES as i32) * line;
        let area_h = (bottom - summary_h - 2 * gap - area_top).max(line);
        let area = Rect::new(panel.x + pad, area_top, w - 2 * pad, area_h);
        let summary = Rect::new(area.x, area.y + area.h + 2 * gap, area.w, summary_h);
        let (arrow_w, bar_h) = (ARROW_WIDTH * scale, BAR_HEIGHT * scale);
        let row_h = (area.h - bar_h - gap).max(line);
        let row = Rect::new(area.x + arrow_w + gap, area.y, area.w - 2 * (arrow_w + gap), row_h);
        let previous = Rect::new(area.x, row.y, arrow_w, row.h);
        let next = Rect::new(area.x + area.w - arrow_w, row.y, arrow_w, row.h);
        let bar = Rect::new(row.x, row.y + row.h + gap, row.w, bar_h);
        let list_rows = usize::try_from(area_h / line).unwrap_or(1).max(1);
        Self { panel, area, row, previous, next, bar, summary, list_rows, line, scale }
    }

    /// The rectangle of the tile at `slot` of the row shown (from 0, left to right).
    fn tile_rect(&self, slot: usize) -> Rect {
        let gap = 8 * self.scale;
        let columns = VISIBLE_TILES as i32;
        let w = (self.row.w - gap * (columns - 1)) / columns;
        Rect::new(self.row.x + slot as i32 * (w + gap), self.row.y, w, self.row.h)
    }

    /// The tile under `(x, y)`, the row scrolled to tile `first`.
    fn tile_at(&self, first: usize, x: i32, y: i32) -> Option<usize> {
        (0..VISIBLE_TILES).find(|&slot| self.tile_rect(slot).contains(x, y)).map(|slot| first + slot)
    }

    /// The thumb of the bar, the row scrolled to tile `first` of `count`:
    /// as long as the share of the tiles shown, the whole bar when all are.
    fn thumb(&self, first: usize, count: usize) -> Rect {
        let bar = self.bar;
        let hidden = count.saturating_sub(VISIBLE_TILES);
        if hidden == 0 {
            return bar;
        }
        let count = i32::try_from(count).unwrap_or(i32::MAX);
        let length = (bar.w * VISIBLE_TILES as i32 / count).max(MIN_THUMB * self.scale).min(bar.w);
        let (first, hidden) = (i32::try_from(first.min(hidden)).unwrap_or(0), i32::try_from(hidden).unwrap_or(1));
        Rect::new(bar.x + (bar.w - length) * first / hidden, bar.y, length, bar.h)
    }

    /// The line above the list that goes back to the tiles.
    fn back_line(&self) -> Rect {
        Rect::new(self.area.x, self.area.y - self.line - 2 * self.scale, self.area.w, self.line)
    }

    /// The item under `(x, y)`, the list scrolled to `first`.
    fn row_at(&self, first: usize, x: i32, y: i32) -> Option<usize> {
        if !self.area.contains(x, y) {
            return None;
        }
        let row = usize::try_from((y - self.area.y) / self.line).ok().filter(|&r| r < self.list_rows)?;
        Some(first + row)
    }
}

/// The panel drawn: the row of tiles or the list of the style open, and
/// the summary of the one chosen.
pub fn draw(canvas: &mut Canvas, browser: &DemoBrowser, styles: &[DemoStyle], layout: &DemoLayout) {
    let s = layout.scale;
    let p = layout.panel;
    canvas.fill_rect(p.x - 4 * s, p.y - 4 * s, p.w + 8 * s, p.h + 8 * s, theme::shade());
    canvas.fill_rect(p.x, p.y, p.w, p.h, theme::line());
    canvas.fill_rect(p.x + s.px(), p.y + s.px(), p.w - 2 * s, p.h - 2 * s, theme::panel());
    let x = layout.area.x;
    let open = browser.style.and_then(|i| styles.get(i));
    let title = open.map_or("Demos", DemoStyle::name);
    let (chosen, count) = match open {
        None => (browser.tile, styles.len()),
        Some(style) => (browser.row, style.item_count()),
    };
    // The place of the chosen one, right-aligned in a width that fits the longest.
    let position = format!("{:>9}", format!("{} / {count}", (chosen + 1).min(count)));
    let position_w = canvas::text_width(&position, s);
    let title_w = layout.area.w - position_w - 8 * s;
    canvas.text(x, p.y + 10 * s, &fit(title, title_w, s.title()), s.title(), ACCENT);
    canvas.text(x + layout.area.w - position_w, p.y + 10 * s, &position, s, theme::muted());
    let summary = match open {
        None => {
            draw_tiles(canvas, browser, styles, layout);
            styles.get(browser.tile).map(|style| (style.name(), counts(style), style.description()))
        }
        Some(style) => {
            canvas.text(x, layout.back_line().y, "< all styles", s, theme::muted());
            draw_items(canvas, browser, style, layout);
            style.item(browser.row).map(|item| {
                let (kind, length) = item_kind_and_length(style, item);
                (style.item_name(item), format!("{kind}, {length}"), style.item_description(item))
            })
        }
    };
    let (name, detail, description) = summary.unwrap_or(("", String::new(), ""));
    draw_summary(canvas, (name, &detail, description), layout);
    let hint = if open.is_some() {
        "Up/Down: choose   ENTER or click: load into your library   BACKSPACE: styles   ESC: close"
    } else {
        "Left/Right: choose   ENTER or click: open   arrows, bar: scroll   ESC: close"
    };
    canvas.text(x, p.y + p.h - 12 * s - layout.line / 2, &fit(hint, layout.area.w, s), s, theme::muted());
}

/// How many songs and patterns `style` holds.
fn counts(style: &DemoStyle) -> String {
    let library = style.library();
    let patterns = library.patterns.len();
    match library.songs.len() {
        0 => format!("{patterns} patterns"),
        n => format!("{n} song{}, {patterns} patterns", if n == 1 { "" } else { "s" }),
    }
}

/// The arrows, the tiles shown and the bar under them.
fn draw_tiles(canvas: &mut Canvas, browser: &DemoBrowser, styles: &[DemoStyle], layout: &DemoLayout) {
    let s = layout.scale;
    let count = styles.len();
    let can_go_back = browser.first_tile > 0;
    let can_go_on = browser.first_tile + VISIBLE_TILES < count;
    draw_side_arrow(canvas, layout.previous, Step::Previous, can_go_back, s);
    draw_side_arrow(canvas, layout.next, Step::Next, can_go_on, s);
    let shown = styles.iter().enumerate().skip(browser.first_tile).take(VISIBLE_TILES);
    for (slot, (index, style)) in shown.enumerate() {
        draw_tile(canvas, layout.tile_rect(slot), (index, style), index == browser.tile, layout);
    }
    let bar = layout.bar;
    canvas.fill_rounded_gradient(bar.x, bar.y, bar.w, bar.h, (theme::cell(), theme::cell()), bar.h / 2);
    let thumb = layout.thumb(browser.first_tile, count);
    let color = if count > VISIBLE_TILES { theme::text() } else { theme::disabled() };
    canvas.fill_rounded_gradient(thumb.x, thumb.y, thumb.w, thumb.h, (color, theme::muted()), bar.h / 2);
}

/// A button at a side of the row: a big triangle pointing that way, dimmed
/// when the row goes no further.
fn draw_side_arrow(canvas: &mut Canvas, r: Rect, toward: Step, is_live: bool, s: Scale) {
    let fill = theme::mix(theme::panel(), theme::text(), if is_live { 0.16 } else { 0.06 });
    canvas.fill_rounded_gradient(r.x, r.y, r.w, r.h, (fill, theme::mix(fill, theme::panel(), 0.5)), 4 * s);
    let color = if is_live { theme::text() } else { theme::disabled() };
    // From the tip, one column wider on each side per column across.
    let depth = (r.w / 2).max(1);
    let (left, cy) = (r.x + (r.w - depth) / 2, r.y + r.h / 2);
    for column in 0..depth {
        let half = match toward {
            Step::Previous => column,
            Step::Next => depth - 1 - column,
        };
        canvas.fill_rect(left + column, cy - half, 1, 2 * half + 1, color);
    }
}

/// The tile of style `index`: its colour, its name, its songs and patterns.
fn draw_tile(canvas: &mut Canvas, r: Rect, (index, style): (usize, &DemoStyle), chosen: bool, layout: &DemoLayout) {
    let s = layout.scale;
    let color = theme::track(index);
    if chosen {
        canvas.fill_rounded_gradient(r.x - 3 * s, r.y - 3 * s, r.w + 6 * s, r.h + 6 * s, (FOCUS, FOCUS), 6 * s);
    }
    let fill = theme::mix(theme::panel(), color, if chosen { 0.6 } else { 0.32 });
    canvas.fill_rounded_gradient(r.x, r.y, r.w, r.h, (fill, theme::mix(fill, theme::panel(), 0.55)), 5 * s);
    canvas.fill_rect(r.x + 4 * s, r.y + 4 * s, r.w - 8 * s, 4 * s, color);
    let (left, room) = (r.x + 8 * s, r.w - 16 * s);
    let name_color = if chosen { theme::WHITE } else { theme::text() };
    canvas.text(left, r.y + 14 * s, &fit(style.name(), room, s.title()), s.title(), name_color);
    // What it holds, as many names as fit above its counts.
    let small_line = canvas::small_cell(s) + 2 * s;
    let counts_y = r.y + r.h - layout.line - 2 * s;
    let small_chars = usize::try_from(room / canvas::small_char_width(s).max(1)).unwrap_or(0);
    let names = (0..style.item_count()).filter_map(|i| style.item(i)).map(|item| style.item_name(item));
    let mut y = r.y + 14 * s + layout.line + 4 * s;
    for name in names {
        if y + small_line > counts_y {
            break;
        }
        let name: String = name.chars().take(small_chars).collect();
        canvas.small_text(left, y, &name, s, if chosen { theme::text() } else { theme::muted() });
        y += small_line;
    }
    canvas.text(left, counts_y, &fit(&counts(style), room, s), s, theme::muted());
}

/// What an item is and its length: ("song", "32 measures"), ("pattern", "8 beats"),
/// ("group", "12 patterns").
fn item_kind_and_length(style: &DemoStyle, item: DemoItem) -> (&'static str, String) {
    let library = style.library();
    match item {
        DemoItem::Song(i) => {
            let measures = library.songs.get(i).map_or(0.0, |song| song.length_measures());
            ("song", format!("{measures} measures"))
        }
        DemoItem::Pattern(i) => {
            let beats = library.patterns.get(i).map_or(0, |pattern| pattern.beat_count);
            ("pattern", format!("{beats} beats"))
        }
        DemoItem::AllPatterns => ("group", format!("{} patterns", library.patterns.len())),
    }
}

/// An item's line: "song" for a song, its name, and its length.
fn item_line(style: &DemoStyle, item: DemoItem, chars: usize) -> String {
    let (kind, length) = item_kind_and_length(style, item);
    let kind = if matches!(item, DemoItem::Song(_)) { kind } else { "" };
    let length = format!("{length:>12}");
    let name_chars = chars.saturating_sub(6 + length.chars().count() + 1);
    let name: String = style.item_name(item).chars().take(name_chars).collect();
    format!("{kind:<6}{name:<name_chars$} {length}")
}

fn draw_items(canvas: &mut Canvas, browser: &DemoBrowser, style: &DemoStyle, layout: &DemoLayout) {
    let s = layout.scale;
    let chars = canvas::chars_in(layout.area.w - 8 * s, s);
    let shown = (browser.first_row..style.item_count()).take(layout.list_rows);
    for (row, (index, item)) in shown.filter_map(|index| style.item(index).map(|item| (index, item))).enumerate() {
        let y = layout.area.y + row as i32 * layout.line;
        let chosen = index == browser.row;
        if chosen {
            canvas.fill_rect(layout.area.x - 4 * s, y - 2 * s, layout.area.w + 8 * s, layout.line, theme::highlight());
        }
        let color = if chosen { ACCENT } else { theme::text() };
        canvas.text(layout.area.x, y, &item_line(style, item, chars), s, color);
    }
}

/// The summary of the one chosen: its name, what it holds or is, and its
/// description on its fixed lines, under a rule.
fn draw_summary(canvas: &mut Canvas, (name, detail, description): (&str, &str, &str), layout: &DemoLayout) {
    let s = layout.scale;
    let r = layout.summary;
    canvas.fill_rect(r.x, r.y - 6 * s, r.w, s.px(), theme::line());
    canvas.text(r.x, r.y, &fit(name, r.w, s.title()), s.title(), theme::text());
    canvas.text(r.x, r.y + layout.line, &fit(detail, r.w, s), s, ACCENT);
    let lines = description_lines(description, canvas::chars_in(r.w, s));
    for (i, line) in lines.iter().enumerate() {
        let y = r.y + (2 + i as i32) * layout.line;
        canvas.text(r.x, y, line, s, theme::muted());
    }
}

/// `text` wrapped to `chars`, cut to the summary's lines, the last ending
/// in "..." when some is left out.
fn description_lines(text: &str, chars: usize) -> Vec<String> {
    let mut lines = wrap(text, chars.max(1));
    if lines.len() > DESCRIPTION_LINES {
        lines.truncate(DESCRIPTION_LINES);
        if let Some(last) = lines.last_mut() {
            let kept: String = last.chars().take(chars.saturating_sub(3)).collect();
            *last = format!("{kept}...");
        }
    }
    lines
}

#[cfg(test)]
mod tests;
