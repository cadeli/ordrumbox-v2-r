//! Edit > MIDI controls: every control a knob or a pad can move, a line
//! each, with what it is bound to, LEARN and CLEAR. Drawing and the mouse
//! share the layout.

use crate::canvas::{Canvas, fit};
use crate::panel::scroll_thumb::{self, MIN_THUMB};
use crate::panel::{self, Item, Kind, row_at};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::{font, menu, theme};

/// The panel's widest side, and its margin to the window's edges, in scale units.
const MAX_WIDTH: i32 = 480;
const MARGIN: i32 = 24;
/// The space round the panel's content, in scale units.
const PAD: i32 = 12;
/// The height of a line, and of the buttons on it, in scale units.
const ROW_H: i32 = 18;
const BUTTON_H: i32 = 14;
/// The widths of LEARN and CLEAR, and the gap between them, in scale units.
const BUTTON_W: i32 = 44;
const BUTTON_GAP: i32 = 4;
/// The width kept for the scroll bar, and its own, in scale units.
const BAR_ROOM: i32 = 10;
const BAR_W: i32 = 3;
/// The title's line and the line under it, over the list, in scale units.
const HEAD: i32 = 2 * font::READING_LINE + 4;
/// Close and the keys, under the list, in scale units.
const FOOT: i32 = ROW_H + 8;
/// The share of a line the control's name takes; what it is bound to has the rest.
const NAME_SHARE: (i32, i32) = (3, 5);

/// A line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlLine {
    /// The control: `Master volume`, `T3 KICK cutoff`.
    pub name: String,
    /// The knob or the pad bound to it.
    pub source: Option<String>,
}

/// What the panel shows: a window of the lines around the one chosen.
#[derive(Debug, Clone)]
pub struct ControlList {
    pub title: String,
    pub lines: Vec<ControlLine>,
    /// The line chosen.
    pub row: usize,
    /// The first line shown before `row` was chosen ([`ControlListLayout::first`]).
    pub first: usize,
    /// Whether the line chosen waits for a knob or a pad.
    pub is_learning: bool,
    pub help: String,
}

/// Where a click falls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlHit {
    Outside,
    /// On that line, beside its buttons.
    Line(usize),
    Learn(usize),
    Clear(usize),
    Close,
    /// Inside, on nothing.
    Inside,
}

/// Where the panel's parts are.
#[derive(Debug, Clone, Copy)]
pub struct ControlListLayout {
    panel: Rect,
    rows: Rect,
    row_count: usize,
    scale: Scale,
}

impl ControlListLayout {
    /// The panel in a window `width` by `height`, for `line_count` lines.
    #[must_use]
    pub fn new(width: i32, height: i32, scale: Scale, line_count: usize) -> Self {
        let (margin, pad, row) = (MARGIN * scale, PAD * scale, ROW_H * scale);
        let w = (width - 2 * margin).min(MAX_WIDTH * scale);
        let around = 2 * pad + (HEAD + FOOT) * scale;
        let top = menu::bar_height(scale) + margin / 2;
        let fits = usize::try_from((height - top - margin / 2 - around) / row).unwrap_or(0).max(1);
        let row_count = fits.min(line_count.max(1));
        // At most the window's height in rows.
        let h = around + row_count as i32 * row;
        let panel = Rect::new((width - w) / 2, ((height - h) / 2).max(top), w, h);
        let rows = Rect::new(panel.x + pad, panel.y + pad + HEAD * scale, w - 2 * pad, row_count as i32 * row);
        Self { panel, rows, row_count, scale }
    }

    /// The first line shown: `first`, moved no more than it takes to show line `row`.
    #[must_use]
    pub fn first(&self, first: usize, row: usize) -> usize {
        first.clamp((row + 1).saturating_sub(self.row_count), row)
    }

    /// The line at `slot` of those shown, without the scroll bar.
    fn line(&self, slot: usize) -> Rect {
        let row = ROW_H * self.scale;
        Rect::new(self.rows.x, self.rows.y + slot as i32 * row, self.rows.w - BAR_ROOM * self.scale, row)
    }

    /// LEARN and CLEAR of a `line`.
    fn buttons(&self, line: Rect) -> [Rect; 2] {
        let s = self.scale;
        let clear = Rect::new(
            line.right() - (BUTTON_W + 2) * s,
            line.y + (line.h - BUTTON_H * s) / 2,
            BUTTON_W * s,
            BUTTON_H * s,
        );
        [Rect { x: clear.x - (BUTTON_W + BUTTON_GAP) * s, ..clear }, clear]
    }

    /// CLOSE, at the foot's right.
    fn close(&self) -> Rect {
        let s = self.scale;
        Rect::new(self.rows.right() - 64 * s, self.rows.bottom() + 8 * s, 64 * s, ROW_H * s)
    }
}

/// Where `(x, y)` falls on `list`.
#[must_use]
pub fn hit(list: &ControlList, layout: &ControlListLayout, (x, y): (i32, i32)) -> ControlHit {
    if !layout.panel.contains(x, y) {
        return ControlHit::Outside;
    }
    if layout.close().contains(x, y) {
        return ControlHit::Close;
    }
    let slot = row_at(y, layout.rows.y, ROW_H * layout.scale).filter(|&slot| slot < layout.row_count);
    let Some(slot) = slot.filter(|_| layout.rows.contains(x, y)) else { return ControlHit::Inside };
    let index = layout.first(list.first, list.row) + slot;
    if index >= list.lines.len() {
        return ControlHit::Inside;
    }
    let [learn, clear] = layout.buttons(layout.line(slot));
    if learn.contains(x, y) {
        ControlHit::Learn(index)
    } else if clear.contains(x, y) && list.lines[index].source.is_some() {
        ControlHit::Clear(index)
    } else {
        ControlHit::Line(index)
    }
}

/// The panel over the window.
pub fn draw(canvas: &mut Canvas, list: &ControlList, layout: &ControlListLayout) {
    let s = layout.scale;
    panel::draw_popup_frame(canvas, layout.panel, s);
    let (x, top) = (layout.rows.x, layout.panel.y + PAD * s);
    canvas.text(x, top, &list.title, s, theme::on_ground(theme::ACCENT));
    let bound_count = list.lines.iter().filter(|line| line.source.is_some()).count();
    let counted = format!("{bound_count} of {} controls bound", list.lines.len());
    canvas.text(x, top + font::READING_LINE * s, &counted, s, theme::muted());
    let first = layout.first(list.first, list.row);
    let mut buttons = Vec::new();
    for (slot, (index, line)) in list.lines.iter().enumerate().skip(first).take(layout.row_count).enumerate() {
        let is_chosen = index == list.row;
        draw_line(canvas, list, line, layout.line(slot), is_chosen, layout);
        let [learn, clear] = layout.buttons(layout.line(slot));
        let is_waiting = is_chosen && list.is_learning;
        buttons.push(Item::new(None, learn, Kind::Button { label: "LEARN".into(), on: is_waiting }));
        // Only where there is something to let go.
        if line.source.is_some() {
            buttons.push(Item::new(None, clear, Kind::Button { label: "CLEAR".into(), on: false }));
        }
    }
    buttons.push(Item::new(None, layout.close(), Kind::Button { label: "Close".into(), on: false }));
    let buttons: Vec<Item> = buttons.into_iter().map(Item::in_look).collect();
    panel::draw(canvas, &buttons, None, s);
    let close = layout.close();
    let help = fit(&list.help, close.x - x - 8 * s, s);
    canvas.text(x, close.text_top(s), &help, s, theme::muted());
    draw_bar(canvas, first, list.lines.len(), layout);
}

/// A line: the control, then what it is bound to or what it waits for.
fn draw_line(
    canvas: &mut Canvas,
    list: &ControlList,
    line: &ControlLine,
    r: Rect,
    is_chosen: bool,
    layout: &ControlListLayout,
) {
    let s = layout.scale;
    if is_chosen {
        canvas.fill_rect(r.x, r.y, r.w, r.h, theme::highlight());
    }
    let left = r.x + 4 * s;
    let room = layout.buttons(r)[0].x - left - 4 * s;
    let name_w = room * NAME_SHARE.0 / NAME_SHARE.1;
    canvas.text(left, r.text_top(s), &fit(&line.name, name_w, s), s, theme::text());
    let (source, color) = match &line.source {
        _ if is_chosen && list.is_learning => ("turn, or hit...", theme::on_ground(theme::ACCENT)),
        Some(source) => (source.as_str(), theme::on_ground(theme::ACCENT)),
        None => ("-", theme::muted()),
    };
    canvas.text(left + name_w, r.text_top(s), &fit(source, room - name_w, s), s, color);
}

/// The scroll bar, when the lines do not all fit.
fn draw_bar(canvas: &mut Canvas, first: usize, line_count: usize, layout: &ControlListLayout) {
    if line_count <= layout.row_count {
        return;
    }
    let (rows, s) = (layout.rows, layout.scale);
    let (top, thumb) = scroll_thumb::thumb((rows.y, rows.h), first, layout.row_count, line_count, MIN_THUMB * s);
    let x = rows.right() - BAR_W * s;
    canvas.fill_rect(x, rows.y, BAR_W * s, rows.h, theme::line());
    canvas.fill_rect(x, top, BAR_W * s, thumb, theme::ACCENT);
}
