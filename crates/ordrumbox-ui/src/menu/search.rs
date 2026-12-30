//! The search of the menus: a few letters typed find every command that has
//! them in its name or its menu's, best first; Enter or a click runs it.
//! This only finds and draws: `session_menu_search.rs` runs what is chosen.
//!
//! The panel keeps one size and one place whatever is found.

use super::draw::{LABEL_X, TEXT_PAD, bar_height, draw_command};
use super::{Item, Menu};
use crate::canvas::{Canvas, char_width, fit, text_width};
use crate::command::Command;
use crate::font;
use crate::overlay_key::OverlayKey;
use crate::panel::{self, in_sight};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, ACCENT};

/// The most characters a search takes.
const MAX_QUERY_CHARS: usize = 60;
/// The most rows shown at once (more scroll).
const MAX_ROWS: i32 = 14;
/// The panel's widest, in scale units.
const MAX_WIDTH: i32 = 460;
/// The padding around the panel's parts, in scale units.
const PAD: i32 = 10;
/// The height of the box typed in, in scale units.
const FIELD_HEIGHT: i32 = 12;
/// Characters of the column of the menus' names.
const MENU_CHARS: i32 = 10;
/// What the empty box says.
const PLACEHOLDER: &str = "Type what you want to do: export, quantize, kit...";

/// A command found: its line of a menu, and the menu it is in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found<'a> {
    menu: &'static str,
    item: &'a Item,
    command: Command,
}

impl Found<'_> {
    /// The command, if it can run now.
    #[must_use]
    pub fn runnable(&self) -> Option<Command> {
        self.item.runnable()
    }
}

/// How well a command answers a search, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// Its name starts with what is typed.
    Start,
    /// Every word typed starts a word of its name.
    Words,
    /// Every word typed starts a word of its name or of its menu's.
    MenuWords,
    /// Every word typed is somewhere in them.
    Inside,
}

/// The rank of the command named `label` in menu `menu` for the lower-case
/// `query`; `None` when a word typed is in neither name.
fn rank(menu: &str, label: &str, query: &str) -> Option<Rank> {
    let label = label.to_lowercase();
    let both = format!("{} {label}", menu.to_lowercase());
    let all = |test: &dyn Fn(&str) -> bool| query.split_whitespace().all(test);
    let starts_a_word = |text: &str, typed: &str| text.split_whitespace().any(|word| word.starts_with(typed));
    if label.starts_with(query) {
        Some(Rank::Start)
    } else if all(&|typed| starts_a_word(&label, typed)) {
        Some(Rank::Words)
    } else if all(&|typed| starts_a_word(&both, typed)) {
        Some(Rank::MenuWords)
    } else {
        all(&|typed| both.contains(typed)).then_some(Rank::Inside)
    }
}

/// The commands of `menus` that answer `query`, best first, those that can
/// run before the others, then in the menus' order; every one when nothing is typed. A command in two menus is
/// found once, and the search itself never.
#[must_use]
pub fn find<'a>(menus: &'a [Menu], query: &str) -> Vec<Found<'a>> {
    let query = query.trim().to_lowercase();
    let mut ranked: Vec<(Rank, Found<'a>)> = Vec::new();
    for menu in menus {
        for item in &menu.items {
            let Item::Command { label, command, .. } = item else { continue };
            if *command == Command::SearchMenus {
                continue;
            }
            if let Some(rank) = rank(menu.title, label, &query) {
                ranked.push((rank, Found { menu: menu.title, item, command: *command }));
            }
        }
    }
    ranked.sort_by_key(|(rank, line)| (*rank, line.runnable().is_none()));
    let mut found: Vec<Found<'a>> = Vec::with_capacity(ranked.len());
    for (_, line) in ranked {
        if !found.iter().any(|other| other.command == line.command) {
            found.push(line);
        }
    }
    found
}

/// What a key or a click asks of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Searching,
    Close,
    Run(Command),
}

/// The search as it stands: the text typed, the row chosen among those
/// found and the first one shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuSearch {
    query: String,
    row: usize,
    first_row: usize,
}

impl MenuSearch {
    /// A key: a character joins the search, Backspace takes the last one
    /// off, the arrows choose, Enter runs, Esc closes.
    pub fn key(&mut self, key: &OverlayKey, menus: &[Menu], layout: &SearchLayout) -> Outcome {
        match key {
            OverlayKey::Escape => return Outcome::Close,
            OverlayKey::Enter => {
                let chosen = find(menus, &self.query).get(self.row).and_then(Found::runnable);
                return chosen.map_or(Outcome::Searching, Outcome::Run);
            }
            OverlayKey::Letter(c) if self.query.chars().count() < MAX_QUERY_CHARS => {
                self.query.push(*c);
                self.row = 0;
            }
            OverlayKey::Back => {
                self.query.pop();
                self.row = 0;
            }
            OverlayKey::Move(delta) => {
                let last = find(menus, &self.query).len().saturating_sub(1);
                self.row = self.row.saturating_add_signed(*delta).min(last);
            }
            OverlayKey::Edge(edge) => self.row = edge.index_in(find(menus, &self.query).len()),
            OverlayKey::Letter(_) | OverlayKey::Side(_) => {}
        }
        self.first_row = in_sight(self.first_row, self.row, layout.row_count);
        Outcome::Searching
    }

    /// A click at `(x, y)`: outside the panel closes, on a command runs it
    /// (one that cannot run is only chosen).
    pub fn click(&mut self, menus: &[Menu], layout: &SearchLayout, x: i32, y: i32) -> Outcome {
        if !layout.panel.contains(x, y) {
            return Outcome::Close;
        }
        let found = find(menus, &self.query);
        let Some(slot) = (0..layout.row_count).find(|&slot| layout.row(slot).contains(x, y)) else {
            return Outcome::Searching;
        };
        let row = self.first_row + slot;
        let Some(line) = found.get(row) else { return Outcome::Searching };
        self.row = row;
        line.runnable().map_or(Outcome::Searching, Outcome::Run)
    }
}

/// Where the panel's parts are in a window.
#[derive(Debug, Clone, Copy)]
pub struct SearchLayout {
    panel: Rect,
    field: Rect,
    rows: Rect,
    row_count: usize,
    scale: Scale,
}

impl SearchLayout {
    /// The panel under the menu bar, in the middle of a `width` × `height`
    /// window, as high as its rows, fewer in a low window.
    #[must_use]
    pub fn new(width: i32, height: i32, scale: Scale) -> Self {
        let (pad, line) = (PAD * scale, font::READING_LINE * scale);
        let top = bar_height(scale) + 2 * pad;
        // The box, the rows and the hint, each with its padding.
        let around = pad + FIELD_HEIGHT * scale + pad + pad + line + pad;
        let row_count = ((height - top - 2 * pad - around) / line).clamp(1, MAX_ROWS);
        let w = (width - 2 * pad).min(MAX_WIDTH * scale);
        let panel = Rect::new((width - w) / 2, top, w, around + row_count * line);
        let field = Rect::new(panel.x + pad, panel.y + pad, w - 2 * pad, FIELD_HEIGHT * scale);
        let rows = Rect::new(field.x, field.bottom() + pad, field.w, row_count * line);
        // Between 1 and `MAX_ROWS`.
        Self { panel, field, rows, row_count: row_count as usize, scale }
    }

    /// The row at `slot` of those shown.
    fn row(&self, slot: usize) -> Rect {
        let line = font::READING_LINE * self.scale;
        Rect::new(self.rows.x, self.rows.y + slot as i32 * line, self.rows.w, line)
    }
}

/// The panel drawn: what is typed, the commands found, those that cannot
/// run greyed out, and what the keys do.
pub fn draw(canvas: &mut Canvas, search: &MenuSearch, menus: &[Menu], layout: &SearchLayout) {
    let s = layout.scale;
    panel::draw_popup_frame(canvas, layout.panel, s);
    let field = layout.field;
    panel::draw_field(canvas, field, &search.query, true, s);
    if search.query.is_empty() {
        let text = fit(PLACEHOLDER, field.w - 12 * s, s);
        canvas.text(field.x + 8 * s, field.y + 2 * s, &text, s, theme::muted());
    }
    let found = find(menus, &search.query);
    let shown = found.iter().enumerate().skip(search.first_row).take(layout.row_count);
    for (slot, (row, line)) in shown.enumerate() {
        draw_found(canvas, layout.row(slot), line, row == search.row, s);
    }
    let hint = match found.get(search.row) {
        None => "No command has these words   Backspace: erase   Esc: close",
        Some(line) if line.runnable().is_none() => {
            "This command has nothing to act on now   Up/Down: choose   Esc: close"
        }
        Some(_) => "Up/Down: choose   Enter or click: run   Esc: close",
    };
    let hint_y = layout.rows.bottom() + PAD * s + 2 * s;
    canvas.text(field.x, hint_y, &fit(hint, field.w, s), s, theme::muted());
}

/// A command found: the name of its menu, then its line as the menu draws it.
fn draw_found(canvas: &mut Canvas, row: Rect, found: &Found, is_chosen: bool, s: Scale) {
    let Item::Command { label, shortcut, enabled, checked, .. } = found.item else { return };
    // Also on a command that cannot run, which its menu never highlights.
    if is_chosen {
        canvas.fill_rect(row.x, row.y, 2 * s, row.h, ACCENT);
    }
    let menu_w = MENU_CHARS * char_width(s);
    canvas.text(row.x + 4 * s, row.text_top(s), found.menu, s, theme::muted());
    let line = Rect::new(row.x + menu_w, row.y, row.w - menu_w, row.h);
    let label_w = line.w - (LABEL_X + 2 * TEXT_PAD) * s - text_width(shortcut, s);
    draw_command(canvas, line, (&fit(label, label_w, s), shortcut), *checked, *enabled, is_chosen, s);
}

#[cfg(test)]
#[path = "search/tests.rs"]
mod tests;
