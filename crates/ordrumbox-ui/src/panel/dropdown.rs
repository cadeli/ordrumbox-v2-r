//! The open drop-down list (and the right-click menu), drawn over everything.

use std::iter;

use super::*;
use crate::font;
use crate::menu_action::MenuAction;
use crate::panel::scroll_thumb;
use crate::shown_part::ShownPart;

mod filter;

/// Rows a drop-down list shows at once.
pub(super) const LIST_ROWS: usize = 14;

/// The scroll bar's width, in scale units: the kit table's.
const BAR: i32 = 8;
/// From a row's edges to its text, in scale units.
const TEXT_INSET: i32 = 6;
/// Between a line's label and its shortcut, in scale units.
const SHORTCUT_GAP: i32 = 16;
/// What a list adds to its widest line: its text insets and some air, in scale units.
const LIST_PAD: i32 = 20;

/// An open drop-down list (or a right-click menu, with a title).
#[derive(Debug, Clone, PartialEq)]
pub struct Dropdown {
    id: Id,
    /// A line over the options (`ContextMenu`'s title).
    title: Option<String>,
    /// The select's place: the list opens under it (or over it near the bottom).
    anchor: Rect,
    /// The lines shown, or searched by a typed filter.
    lines: Lines,
    /// First option shown.
    first: usize,
    /// The menu this one is a submenu of, still shown, its line that opened
    /// this one highlighted.
    parent: Option<Box<Dropdown>>,
    /// The control a `ControlMenu` is for.
    control: Option<Id>,
    /// The scroll bar's thumb is held by the mouse.
    bar_held: bool,
    /// The text typed to filter the lines; empty: every line is shown.
    filter: String,
    /// The lines shown, as indices of `labels`: those whose label holds the
    /// filter, in their order.
    matches: Vec<usize>,
    /// The lines a typed filter searches instead of the list's own (a menu's
    /// every leaf, flat); while a filter is typed, the list's own lines.
    other: Option<Box<Lines>>,
}

/// A list's lines: what each one stands for, its label, its key, the one
/// marked and the one highlighted. A typed filter swaps the list's own with
/// the other set (a menu's every leaf, flat).
#[derive(Debug, Clone, PartialEq)]
struct Lines {
    choices: Choices,
    labels: Vec<String>,
    /// The key of each line that has one, shown at its right end (a menu's
    /// lines only; empty: none).
    shortcuts: Vec<String>,
    /// The line marked as playing (`font::NEXT` at its right end).
    marked: Option<usize>,
    /// Highlighted option.
    at: usize,
}

/// What the options of an open list stand for, one each.
#[derive(Debug, Clone, PartialEq)]
pub enum Choices {
    /// A select's values, set as the select sets them.
    Values(Vec<String>),
    /// A menu's actions.
    Actions(Vec<MenuAction>),
}

/// The label end of a line that opens a submenu.
const SUBMENU_MARK: &str = " >";

/// The line of a group: `name`, then how many it holds: `rock (12)`.
#[must_use]
pub fn group_line(name: &str, count: usize) -> String {
    format!("{name} ({count})")
}

/// `action` and its line: `label`, with [`SUBMENU_MARK`] when it opens a submenu.
fn action_line(action: MenuAction, label: String) -> (MenuAction, String) {
    let label = if action.opens_submenu() { label + SUBMENU_MARK } else { label };
    (action, label)
}

/// The mark of what opens a list or a menu: a select's, and a name's under
/// the pointer when a right-click opens its menu.
pub const MENU_MARK: &str = "v";

impl Dropdown {
    /// The list of select `id` under `anchor`: its `values`, each shown by
    /// its label, `selected` highlighted.
    pub fn new(id: Id, anchor: Rect, values: Vec<String>, labels: Vec<String>, selected: usize) -> Self {
        Self::with_choices(id, anchor, Choices::Values(values), labels, selected)
    }

    /// A menu of actions under `anchor`, opened as a list: its `lines`, each
    /// an action and the label shown, `selected` highlighted.
    pub fn from_actions(
        id: Id,
        anchor: Rect,
        lines: impl IntoIterator<Item = (impl Into<MenuAction>, String)>,
        selected: usize,
    ) -> Self {
        let (actions, labels) = lines.into_iter().map(|(action, label)| action_line(action.into(), label)).unzip();
        Self::with_choices(id, anchor, Choices::Actions(actions), labels, selected)
    }

    fn with_choices(id: Id, anchor: Rect, choices: Choices, labels: Vec<String>, selected: usize) -> Self {
        let mut d = Self {
            id,
            title: None,
            anchor,
            lines: Lines { choices, labels, shortcuts: Vec::new(), marked: None, at: selected },
            first: 0,
            parent: None,
            control: None,
            bar_held: false,
            filter: String::new(),
            matches: Vec::new(),
            other: None,
        };
        d.show_all();
        d
    }

    /// A menu of actions at `(x, y)`, under `title`: its `lines`, each an
    /// action and the label shown.
    pub fn menu(
        id: Id,
        x: i32,
        y: i32,
        title: String,
        lines: impl IntoIterator<Item = (impl Into<MenuAction>, String)>,
    ) -> Self {
        Self { title: Some(title), ..Self::from_actions(id, Rect::new(x, y, 0, 0), lines, 0) }
    }

    /// The same where the window shows its anchor, `part` of the UI shown.
    #[must_use]
    pub fn shown_in(self, part: &ShownPart) -> Self {
        Self { anchor: part.rect_in_window(self.anchor), ..self }
    }

    /// The actions of a menu's lines; none for a select's list.
    #[cfg(test)]
    #[must_use]
    pub fn actions(&self) -> &[MenuAction] {
        match &self.lines.choices {
            Choices::Actions(actions) => actions,
            Choices::Values(_) => &[],
        }
    }

    /// The select or menu this list is for.
    #[must_use]
    pub fn id(&self) -> Id {
        self.id
    }

    /// The line over the options, if any.
    #[cfg(test)]
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// What the options stand for.
    #[must_use]
    pub fn choices(&self) -> &Choices {
        &self.lines.choices
    }

    /// The label of each option.
    #[cfg(test)]
    #[must_use]
    pub fn labels(&self) -> &[String] {
        &self.lines.labels
    }

    /// The control a `ControlMenu` is for.
    #[must_use]
    pub fn control(&self) -> Option<Id> {
        self.control
    }

    /// The same for control `control`.
    #[must_use]
    pub fn with_control(self, control: Id) -> Self {
        Self { control: Some(control), ..self }
    }

    /// The menu this one is a submenu of, still shown.
    #[must_use]
    pub fn parent(&self) -> Option<&Dropdown> {
        self.parent.as_deref()
    }

    /// The same under the title `title`.
    #[must_use]
    pub fn with_title(self, title: impl Into<String>) -> Self {
        Self { title: Some(title.into()), ..self }
    }

    /// The highlighted option.
    #[must_use]
    pub fn at(&self) -> usize {
        self.lines.at
    }

    /// The highlighted option, if it is shown: the one Enter picks (none
    /// when the filter keeps no line).
    #[must_use]
    pub fn picked(&self) -> Option<usize> {
        self.place().map(|_| self.lines.at)
    }

    /// The same with line `marked` marked as playing.
    #[must_use]
    pub fn with_marked(self, marked: Option<usize>) -> Self {
        Self { lines: Lines { marked, ..self.lines }, ..self }
    }

    /// The place of the highlighted option among the lines shown.
    fn place(&self) -> Option<usize> {
        self.matches.iter().position(|&i| i == self.lines.at)
    }

    /// The first option shown.
    #[cfg(test)]
    pub(super) fn first(&self) -> usize {
        self.first
    }

    /// Whether the mouse holds the scroll bar's thumb.
    #[must_use]
    pub fn is_bar_held(&self) -> bool {
        self.bar_held
    }

    /// The mouse holds the scroll bar's thumb, or lets it go.
    pub fn hold_bar(&mut self, held: bool) {
        self.bar_held = held;
    }

    /// The key of each line that has one.
    #[cfg(test)]
    #[must_use]
    pub fn shortcuts(&self) -> &[String] {
        &self.lines.shortcuts
    }

    /// The menu with `shortcuts`, the key of each line (empty: none), shown
    /// at the right end of its line.
    #[must_use]
    pub fn with_shortcuts(self, shortcuts: Vec<String>) -> Self {
        Self { lines: Lines { shortcuts, ..self.lines }, ..self }
    }

    /// Its lines, and those a filter swaps in or out.
    fn line_sets(&self) -> impl Iterator<Item = &Lines> {
        iter::once(&self.lines).chain(self.other.as_deref())
    }

    /// The width of the widest shortcut (or of the playing mark), with the
    /// gap before it; 0 without one.
    fn shortcut_width(&self, scale: Scale) -> i32 {
        let width = |lines: &Lines| {
            let mark = lines.marked.map(|_| text_width(font::NEXT, scale));
            lines.shortcuts.iter().map(|s| text_width(s, scale)).chain(mark).max()
        };
        let widest = self.line_sets().filter_map(width).max().unwrap_or(0);
        if widest > 0 { widest + SHORTCUT_GAP * scale } else { 0 }
    }

    /// A menu opened by the highlighted line of `parent`, beside it (on its
    /// right, or on its left where the window ends); `size` is the
    /// window's width and height, and the scale.
    pub fn submenu(
        parent: Dropdown,
        size: (i32, i32, Scale),
        id: Id,
        title: String,
        lines: impl IntoIterator<Item = (impl Into<MenuAction>, String)>,
    ) -> Self {
        let (width, height, scale) = size;
        let mut menu = Self::menu(id, 0, 0, title, lines);
        let beside = parent.rect(width, height, scale);
        let w = menu.rect(width, height, scale).w;
        let row = parent.place().unwrap_or(0).saturating_sub(parent.first) + parent.head();
        let y = beside.y + row as i32 * menu_row_height(scale);
        let right = beside.right();
        let x = if right + w <= width { right } else { (beside.x - w).max(0) };
        menu.anchor = Rect::new(x, y, 0, 0);
        menu.parent = Some(Box::new(parent));
        menu
    }

    /// Whether the highlighted line opens a submenu.
    pub fn opens_submenu(&self) -> bool {
        let Choices::Actions(actions) = &self.lines.choices else { return false };
        self.picked().and_then(|at| actions.get(at)).is_some_and(MenuAction::opens_submenu)
    }

    /// Back to the menu above, `None` when there is none.
    pub fn back(self) -> Option<Dropdown> {
        self.parent.map(|p| *p)
    }

    /// The menu above whose list is at `(x, y)` (the nearest first), and the
    /// option there: a click on it goes back to it.
    pub fn parent_at(self, width: i32, height: i32, scale: Scale, x: i32, y: i32) -> Option<(Dropdown, Option<usize>)> {
        let mut menu = self.back();
        while let Some(m) = menu {
            if m.rect(width, height, scale).contains(x, y) {
                let i = m.option_at(width, height, scale, x, y);
                return Some((m, i));
            }
            menu = m.back();
        }
        None
    }

    /// Rows over the options (the title).
    fn head(&self) -> usize {
        usize::from(self.title.is_some())
    }

    /// The rows of options: as many as the lines it opened with, up to
    /// `LIST_ROWS`. A filter does not change them: the list keeps its place as
    /// one types.
    fn shown(&self) -> usize {
        // While a filter is typed, the lines it opened with are the others.
        let opened = self.other.as_deref().filter(|_| !self.filter.is_empty()).unwrap_or(&self.lines);
        opened.labels.len().min(LIST_ROWS)
    }

    /// Whether the options shown are more than the rows: the list has a scroll bar.
    fn scrolls(&self) -> bool {
        self.matches.len() > self.shown()
    }

    /// The width kept for the scroll bar at the right of the rows, whether the
    /// lines a filter leaves need it or not; 0 when no line set does.
    fn bar_width(&self, scale: Scale) -> i32 {
        let may_scroll = self.line_sets().any(|lines| lines.labels.len() > self.shown());
        if may_scroll { BAR * scale } else { 0 }
    }

    /// The scroll bar, right of the options, in a `width` × `height` window;
    /// `None` when every option is shown.
    pub fn scroll_bar(&self, width: i32, height: i32, scale: Scale) -> Option<Rect> {
        if !self.scrolls() {
            return None;
        }
        let r = self.rect(width, height, scale);
        let row = menu_row_height(scale);
        let w = BAR * scale;
        let top = r.y + 2 * scale + self.head() as i32 * row;
        Some(Rect::new(r.right() - scale.px() - w, top, w, self.shown() as i32 * row))
    }

    /// Start and length of the thumb on the scroll `bar`.
    pub fn thumb(&self, bar: Rect, scale: Scale) -> (i32, i32) {
        scroll_thumb::thumb(
            (bar.y, bar.h),
            self.first,
            self.shown(),
            self.matches.len(),
            scroll_thumb::MIN_THUMB * scale,
        )
    }

    /// The thumb centred on height `y`, the highlight kept in view; whether
    /// the list moved.
    pub fn bar_to(&mut self, size: (i32, i32, Scale), y: i32) -> bool {
        let (width, height, scale) = size;
        let Some(bar) = self.scroll_bar(width, height, scale) else { return false };
        let first = scroll_thumb::first_at(
            (bar.y, bar.h),
            y,
            self.shown(),
            self.matches.len(),
            scroll_thumb::MIN_THUMB * scale,
        );
        let moved = first != self.first;
        self.scroll(first as isize - self.first as isize);
        moved
    }

    /// The same with option `at` highlighted, and shown, when there is one.
    #[must_use]
    pub fn with_highlight(mut self, at: Option<usize>) -> Self {
        if let Some(at) = at {
            self.highlight(at);
        }
        self
    }

    /// Option `at` highlighted, and shown.
    pub fn highlight(&mut self, at: usize) {
        self.lines.at = at.min(self.lines.labels.len().saturating_sub(1));
        self.show_at();
    }

    fn show_at(&mut self) {
        let Some(place) = self.place() else { return };
        if place < self.first {
            self.first = place;
        } else if place >= self.first + self.shown() {
            self.first = place + 1 - self.shown();
        }
    }

    /// The highlight moved by `delta` lines among those shown.
    pub fn step(&mut self, delta: isize) {
        let Some(last) = self.matches.len().checked_sub(1) else { return };
        let place = self.place().unwrap_or(0);
        let place = (place as isize).saturating_add(delta).clamp(0, last as isize) as usize;
        self.lines.at = self.matches[place];
        self.show_at();
    }

    /// The first (Home) or the last (End) line highlighted.
    pub fn step_to(&mut self, edge: crate::edge::Edge) {
        let Some(&at) = self.matches.get(edge.index_in(self.matches.len())) else { return };
        self.lines.at = at;
        self.show_at();
    }

    /// Scroll by `delta` rows (the wheel), the highlight kept in view.
    pub fn scroll(&mut self, delta: isize) {
        let max = self.matches.len().saturating_sub(self.shown());
        self.first = (self.first as isize + delta).clamp(0, max as isize) as usize;
        if let Some(place) = self.place() {
            let place = place.clamp(self.first, self.first + self.shown().saturating_sub(1));
            self.lines.at = self.matches[place];
        }
    }

    /// The list's place in a `width` × `height` window.
    pub fn rect(&self, width: i32, height: i32, scale: Scale) -> Rect {
        let row = menu_row_height(scale);
        // As wide as the lines a filter swaps in: the list stays put as one types.
        let labels = self.line_sets().flat_map(|lines| &lines.labels);
        let label = labels.map(|l| text_width(l, scale)).max().unwrap_or(0) + self.shortcut_width(scale);
        let longest = self.title.iter().map(|t| text_width(t, scale)).fold(label, i32::max);
        let w = (longest + LIST_PAD * scale + self.bar_width(scale)).max(self.anchor.w).min(width);
        let h = (self.shown() + self.head()) as i32 * row + 4 * scale;
        let x = self.anchor.x.min(width - w).max(0);
        let below = self.anchor.bottom();
        let y = if below + h <= height { below } else { (self.anchor.y - h).max(0) };
        Rect::new(x, y, w, h)
    }

    /// The option under `(x, y)`.
    pub fn option_at(&self, width: i32, height: i32, scale: Scale, x: i32, y: i32) -> Option<usize> {
        let r = self.rect(width, height, scale);
        if !r.contains(x, y) || self.scroll_bar(width, height, scale).is_some_and(|bar| x >= bar.x) {
            return None;
        }
        let row = row_at(y, r.y + 2 * scale, menu_row_height(scale))?.checked_sub(self.head())?;
        self.matches.get(self.first + row).copied()
    }

    /// The menus above first, then this one over them.
    pub fn draw(&self, canvas: &mut Canvas, scale: Scale) {
        if let Some(parent) = &self.parent {
            parent.draw(canvas, scale);
        }
        let r = self.rect(canvas.width(), canvas.height(), scale);
        super::shapes::draw_list_ground(canvas, r, scale);
        let row = menu_row_height(scale);
        if let Some(title) = &self.title {
            let y = font::line_top(r.y + 2 * scale, row, scale);
            canvas.text(
                r.x + TEXT_INSET * scale,
                y,
                &fit(title, r.w - 2 * TEXT_INSET * scale, scale),
                scale,
                theme::muted(),
            );
        }
        let top = r.y + 2 * scale + self.head() as i32 * row;
        let rows_w = r.w - self.bar_width(scale);
        for (place, &k) in self.matches.iter().enumerate().skip(self.first).take(self.shown()) {
            let y = top + (place - self.first) as i32 * row;
            if k == self.lines.at {
                canvas.fill_rect(r.x + scale.px(), y, rows_w - 2 * scale, row, theme::selected_row());
            }
            let color = if k == self.lines.at { theme::on_ground(TITLE) } else { theme::text() };
            let text_y = font::line_top(y, row, scale);
            let tail = match self.lines.shortcuts.get(k).filter(|s| !s.is_empty()) {
                Some(shortcut) => Some((shortcut.as_str(), theme::muted())),
                None => (self.lines.marked == Some(k)).then_some((font::NEXT, theme::LIVE)),
            };
            let room = rows_w - 2 * TEXT_INSET * scale - tail.map_or(0, |_| self.shortcut_width(scale));
            canvas.text(r.x + TEXT_INSET * scale, text_y, &fit(&self.lines.labels[k], room, scale), scale, color);
            if let Some((tail, tail_color)) = tail {
                let x = r.x + rows_w - TEXT_INSET * scale - text_width(tail, scale);
                canvas.text(x, text_y, tail, scale, tail_color);
            }
        }
        if !self.filter.is_empty() {
            self.draw_filter(canvas, (r, top), scale);
        }
        if let Some(bar) = self.scroll_bar(canvas.width(), canvas.height(), scale) {
            scroll_thumb::draw(canvas, bar, self.thumb(bar, scale), scale);
        }
    }
}

/// The height of a row of a menu or a list.
#[must_use]
pub(crate) fn menu_row_height(scale: Scale) -> i32 {
    12 * scale
}
