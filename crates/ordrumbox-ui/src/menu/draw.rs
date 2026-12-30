//! Where the menu bar goes and how it is drawn, the library field
//! included.

use super::{Item, Menu, Open};
use crate::canvas::{Canvas, char_width, fit, text_width};
use crate::font;
use crate::panel::{draw_bubble, stroke};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, ACCENT, Look, Rgb};

// ─── Geometry ────────────────────────────────────────────────────────────────

/// Height of the menu bar.
pub fn bar_height(scale: Scale) -> i32 {
    14 * scale
}

pub(super) fn item_height(scale: Scale) -> i32 {
    13 * scale
}

pub(super) fn separator_height(scale: Scale) -> i32 {
    7 * scale
}

/// From a title's or a row's edge to its text (at scale 1).
pub(super) const TEXT_PAD: i32 = 8;
/// From a row's left edge to its label, past the check mark (at scale 1).
pub(super) const LABEL_X: i32 = 18;

/// Left edge and width of each title in the bar.
pub(super) fn titles(menus: &[Menu], scale: Scale) -> Vec<(i32, i32)> {
    let mut x = TEXT_PAD * scale;
    menus
        .iter()
        .map(|m| {
            let w = text_width(m.title, scale) + 2 * TEXT_PAD * scale;
            let at = (x, w);
            x += w;
            at
        })
        .collect()
}

/// What the bar's last word opens: the search of the menus.
const SEARCH_TITLE: &str = "Search";

/// Left edge and width of the word that opens the search, after the titles.
pub(super) fn search_title(menus: &[Menu], scale: Scale) -> (i32, i32) {
    let x = titles(menus, scale).last().map_or(TEXT_PAD * scale, |&(x, w)| x + w);
    (x, text_width(SEARCH_TITLE, scale) + 2 * TEXT_PAD * scale)
}

/// Where the open menu's panel goes: what its hit test and its drawing share.
#[derive(Debug)]
pub(super) struct MenuPanel {
    /// The panel's frame, its border included.
    pub(super) rect: Rect,
    /// Each item's row, separators included.
    pub(super) rows: Vec<Rect>,
}

impl MenuPanel {
    /// The panel of the open menu, under its title.
    pub(super) fn new(menus: &[Menu], open: Open, scale: Scale) -> Self {
        let (x, _) = titles(menus, scale)[open.menu];
        let items = &menus[open.menu].items;
        let commands = items.iter().filter_map(|item| match item {
            Item::Command { label, shortcut, .. } => Some((text_width(label, scale), text_width(shortcut, scale))),
            Item::Separator => None,
        });
        let (label_w, shortcut_w) = commands.fold((0, 0), |(l, s), (lw, sw)| (l.max(lw), s.max(sw)));
        let width = LABEL_X * scale + label_w + 24 * scale + shortcut_w + TEXT_PAD * scale;
        let top = bar_height(scale);
        let mut y = top + 2 * scale;
        let rows = items
            .iter()
            .map(|item| {
                let h = if matches!(item, Item::Separator) { separator_height(scale) } else { item_height(scale) };
                let row = Rect::new(x, y, width, h);
                y += h;
                row
            })
            .collect();
        Self { rect: Rect::new(x, top, width, y + 2 * scale - top), rows }
    }
}

/// What the mouse is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Title(usize),
    /// The word that opens the search of the menus.
    Search,
    /// An item of the open menu.
    Item(usize),
    /// Inside the open panel, but on no item (a separator, the border).
    Panel,
    Bar,
}

pub fn spot_at(menus: &[Menu], open: Option<Open>, scale: Scale, x: i32, y: i32) -> Option<Spot> {
    if (0..bar_height(scale)).contains(&y) {
        let title = titles(menus, scale).iter().position(|&(tx, w)| (tx..tx + w).contains(&x));
        let (search_x, search_w) = search_title(menus, scale);
        let elsewhere = if (search_x..search_x + search_w).contains(&x) { Spot::Search } else { Spot::Bar };
        return Some(title.map_or(elsewhere, Spot::Title));
    }
    let open = open?;
    let panel = MenuPanel::new(menus, open, scale);
    if !panel.rect.contains(x, y) {
        return None;
    }
    let items = &menus[open.menu].items;
    let found = panel.rows.iter().position(|row| row.contains(x, y));
    Some(found.filter(|&i| !matches!(items[i], Item::Separator)).map_or(Spot::Panel, Spot::Item))
}

// ─── The library ─────────────────────────────────────────────────────────────

/// Where the library's edits stand, shown after its name at the right of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryState {
    /// The file holds every edit.
    Saved,
    /// The library will be saved at the first edit: its file does not exist yet.
    New,
    /// Edits wait to be saved (a moment after the last one).
    Modified,
    /// The last save failed; the next edit, or File > Save, tries again.
    Failed,
    /// No file: edits are lost on quit (the footer says why).
    NotSaved,
}

impl LibraryState {
    /// Every state, the longest label setting the column's width.
    const ALL: [Self; 5] = [Self::Saved, Self::New, Self::Modified, Self::Failed, Self::NotSaved];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Saved => "saved",
            Self::New => "new",
            Self::Modified => "modified",
            Self::Failed => "save failed",
            Self::NotSaved => "not saved",
        }
    }

    /// What the window's title says after the project's name: nothing while
    /// every edit is on disk or will be at the first one.
    #[must_use]
    pub const fn title_mark(self) -> Option<&'static str> {
        match self {
            Self::Saved | Self::New => None,
            Self::Modified | Self::Failed | Self::NotSaved => Some(self.label()),
        }
    }

    fn color(self) -> Rgb {
        match self {
            Self::Saved => theme::LIVE,
            Self::Modified => theme::VALUE,
            Self::Failed | Self::NotSaved => theme::ALERT,
            Self::New => theme::muted(),
        }
    }
}

/// Characters of the library's place in the bar, its state included.
pub(super) const LIBRARY_CHARS: i32 = 44;

/// The library's place at the right of the bar: left edge and width, the
/// same whatever its name and state; empty when the words leave no room.
pub(super) fn library_field(menus: &[Menu], width: i32, scale: Scale) -> (i32, i32) {
    let (search_x, search_w) = search_title(menus, scale);
    let titles_end = search_x + search_w;
    let right = width - TEXT_PAD * scale;
    let field = (LIBRARY_CHARS * char_width(scale)).min(right - titles_end - 16 * scale).max(0);
    (right - field, field)
}

/// The library's name and state at the right of the bar: the state in a
/// column of its own, the name fitted to what is left.
pub fn draw_library(canvas: &mut Canvas, menus: &[Menu], name: &str, state: LibraryState, scale: Scale) {
    let (x, field) = library_field(menus, canvas.width(), scale);
    let longest = LibraryState::ALL.iter().map(|s| text_width(s.label(), scale)).max().unwrap_or(0);
    let dot = 4 * scale;
    let state_w = dot + 4 * scale + longest;
    let name_w = field - state_w - 12 * scale;
    if name_w <= 0 {
        return;
    }
    let text_y = (bar_height(scale) - font::SIZE * scale) / 2;
    canvas.text(x, text_y, &fit(name, name_w, scale), scale, theme::text());
    let state_x = x + field - state_w;
    canvas.fill_rect(state_x, text_y + 2 * scale, dot, dot, theme::on_ground(state.color()));
    canvas.text(state_x + dot + 4 * scale, text_y, state.label(), scale, theme::on_ground(state.color()));
}

// ─── Drawing ─────────────────────────────────────────────────────────────────

/// The check box of a command at (`x`, `y`): filled when `on`, an outline
/// when off; greyed out when the command is not enabled.
fn draw_check(canvas: &mut Canvas, (x, y): (i32, i32), on: bool, enabled: bool, scale: Scale) {
    let b = 6 * scale;
    if on {
        canvas.fill_rect(x, y, b, b, if enabled { ACCENT } else { theme::disabled() });
        return;
    }
    let line = scale.px();
    let c = if enabled { theme::muted() } else { theme::disabled() };
    stroke(canvas, Rect::new(x, y, b, b), line, c);
}

/// The bar, and the open menu over everything.
pub fn draw(canvas: &mut Canvas, menus: &[Menu], open: Option<Open>, scale: Scale) {
    let bar = bar_height(scale);
    canvas.fill_rect(0, 0, canvas.width(), bar, theme::panel());
    canvas.fill_rect(0, bar - scale.px(), canvas.width(), scale.px(), theme::line());
    let text_y = (bar - font::SIZE * scale) / 2;
    for (i, (menu, (x, w))) in menus.iter().zip(titles(menus, scale)).enumerate() {
        let is_open = open.is_some_and(|o| o.menu == i);
        if is_open {
            draw_highlight(canvas, Rect::new(x, 0, w, bar - scale.px()), scale);
        }
        canvas.text(
            x + TEXT_PAD * scale,
            text_y,
            menu.title,
            scale,
            if is_open { theme::on_accent(ACCENT) } else { theme::text() },
        );
    }
    let (search_x, _) = search_title(menus, scale);
    canvas.text(search_x + TEXT_PAD * scale, text_y, SEARCH_TITLE, scale, theme::muted());
    let Some(open) = open else { return };
    let panel = MenuPanel::new(menus, open, scale);
    let Rect { x: px, w: width, .. } = panel.rect;
    draw_panel_ground(canvas, panel.rect, scale);
    for (i, (item, row)) in menus[open.menu].items.iter().zip(&panel.rows).enumerate() {
        match item {
            Item::Separator => {
                canvas.fill_rect(px + 6 * scale, row.y + row.h / 2, width - 12 * scale, scale.px(), theme::line());
            }
            Item::Command { label, shortcut, enabled, checked, .. } => {
                let is_hovered = open.item == Some(i);
                draw_command(canvas, *row, (label, shortcut), *checked, *enabled, is_hovered, scale);
            }
        }
    }
}

/// The ground of an open menu: a bubble in the cartoon look.
fn draw_panel_ground(canvas: &mut Canvas, r: Rect, scale: Scale) {
    if theme::look() == Look::Cartoon {
        return draw_bubble(canvas, r, scale);
    }
    canvas.fill(r, theme::line());
    // No line at the top: it goes on from the bar.
    let t = scale.px();
    canvas.fill_rect(r.x + t, r.y, r.w - 2 * t, r.h - t, theme::panel_2());
}

/// The ground of the title open or of the command hovered: a pill in the
/// cartoon look, inside the menu's outline.
fn draw_highlight(canvas: &mut Canvas, r: Rect, scale: Scale) {
    let color = theme::highlight();
    match theme::look() {
        Look::Flat => canvas.fill(r, color),
        Look::Cartoon => {
            let (x, w) = (r.x + 3 * scale, r.w - 6 * scale);
            canvas.fill_rounded_gradient(x, r.y, w, r.h, (color, color), r.h / 2);
        }
    }
}

/// A command's row: its check box, its label and its shortcut, highlighted
/// when hovered and greyed out when not enabled.
pub(super) fn draw_command(
    canvas: &mut Canvas,
    row: Rect,
    (label, shortcut): (&str, &str),
    checked: Option<bool>,
    enabled: bool,
    is_hovered: bool,
    scale: Scale,
) {
    if is_hovered && enabled {
        draw_highlight(canvas, Rect::new(row.x + scale.px(), row.y, row.w - 2 * scale, row.h), scale);
    }
    let ty = row.text_top(scale);
    if let Some(on) = checked {
        draw_check(canvas, (row.x + 5 * scale, ty + scale.px()), on, enabled, scale);
    }
    let color = match (enabled, is_hovered) {
        (false, _) => theme::disabled(),
        (true, true) => theme::on_accent(ACCENT),
        (true, false) => theme::text(),
    };
    canvas.text(row.x + LABEL_X * scale, ty, label, scale, color);
    let shortcut_x = row.right() - TEXT_PAD * scale - text_width(shortcut, scale);
    canvas.text(shortcut_x, ty, shortcut, scale, if enabled { theme::muted() } else { theme::disabled() });
}
