//! Tooltips, toasts and notices drawn over the screen.

use std::ops::Range;

use crate::canvas::{Canvas, fit, text_width};
use crate::frame::margin;
use crate::image::Image;
use crate::panel::{self, Rect};
use crate::scale::Scale;
use crate::theme::Look;
use crate::{font, menu, theme};

/// The hover bubble over a note: centered above `cell`, kept in the window.
pub fn draw_tooltip(canvas: &mut Canvas, text: &str, cell: Rect, scale: Scale) {
    draw_tooltip_lines(canvas, &[text], cell, scale);
}

/// A bubble of several lines over `cell`: above it, or below it when there
/// is no room above, kept in the window.
pub fn draw_tooltip_lines<S: AsRef<str>>(canvas: &mut Canvas, lines: &[S], cell: Rect, scale: Scale) {
    let line_h = 10 * scale;
    let widest = lines.iter().map(|l| text_width(l.as_ref(), scale)).max().unwrap_or(0);
    let (w, h) = (widest + 12 * scale, lines.len() as i32 * line_h + 4 * scale);
    let x = (cell.x + cell.w / 2 - w / 2).clamp(0, (canvas.width() - w).max(0));
    let above = cell.y - h - 4 * scale;
    let y = if above >= 0 { above } else { (cell.bottom() + 4 * scale).min((canvas.height() - h).max(0)) };
    canvas.fill_rect(x, y, w, h, theme::line());
    canvas.fill_rect(x + scale.px(), y + scale.px(), w - 2 * scale, h - 2 * scale, theme::tooltip());
    for (i, line) in lines.iter().enumerate() {
        canvas.text(x + 6 * scale, y + 3 * scale + i as i32 * line_h, line.as_ref(), scale, theme::text());
    }
}

/// How opaque a toast's background is (0–255): the window shows through.
pub(super) const TOAST_OPACITY: u8 = 225;

/// Where the toast of `message` goes in a window `width` wide, its lower
/// edge at `bottom`, and the text it shows.
pub(super) fn toast_layout(width: i32, message: &str, bottom: i32, scale: Scale) -> (Rect, String) {
    let big = scale.times(2);
    let (margin, pad_x, pad_y) = (margin(scale), 24 * scale, 12 * scale);
    let room = width - 2 * margin - 2 * pad_x;
    let text = fit(message, room, big);
    let w = (text_width(&text, big) + 2 * pad_x).max((320 * scale).min(width - 2 * margin));
    let h = font::SIZE * big + 2 * pad_y;
    (Rect::new((width - w) / 2, bottom - h, w, h), text)
}

/// The space between two stacked toasts.
#[must_use]
pub fn toast_gap(scale: Scale) -> i32 {
    6 * scale
}

/// The rectangle of the toast of `message` (a click on it hides it).
#[must_use]
pub fn toast_rect(width: i32, message: &str, bottom: i32, scale: Scale) -> Rect {
    toast_layout(width, message, bottom, scale).0
}

/// A new message as a toast centred over the bottom of the window, in a
/// larger font, its lower edge at `bottom`: over the rest, so that nothing
/// moves. In the cartoon look, the DJ says it.
pub fn draw_toast(canvas: &mut Canvas, message: &str, bottom: i32, scale: Scale) {
    let big = scale.times(2);
    let (pad_y, border) = (12 * scale, scale.px());
    let (Rect { x, y, w, h }, text) = toast_layout(canvas.width(), message, bottom, scale);
    if theme::look() == Look::Cartoon {
        panel::draw_speech(canvas, Rect::new(x, y, w, h), toast_gap(scale), scale);
        canvas.text(x + (w - text_width(&text, big)) / 2, y + pad_y, &text, big, theme::text());
        return;
    }
    // Each pixel shaded once, so that the window shows through evenly.
    canvas.shade_rect(x + border, y + border, w - 2 * border, h - 2 * border, theme::toast(), TOAST_OPACITY);
    let side = h - 2 * border;
    let edges = [
        (x, y, w, border),
        (x, y + h - border, w, border),
        (x, y + border, border, side),
        (x + w - border, y + border, border, side),
    ];
    for (sx, sy, sw, sh) in edges {
        canvas.shade_rect(sx, sy, sw, sh, theme::toast_edge(), TOAST_OPACITY);
    }
    let text_x = x + (w - text_width(&text, big)) / 2;
    canvas.text(text_x, y + pad_y, &text, big, theme::text());
}

/// A panel over the window: a title and lines of text (the key list, about).
pub fn draw_notice(canvas: &mut Canvas, title: &str, lines: &[String], scale: Scale) {
    draw_notice_part(canvas, title, None, (lines, 0..lines.len()), scale);
}

/// A notice with `image` centred between its title and its lines (about).
pub fn draw_notice_with_image(canvas: &mut Canvas, title: &str, image: &Image, lines: &[String], scale: Scale) {
    draw_notice_part(canvas, title, Some(image), (lines, 0..lines.len()), scale);
}

/// A button of a choice notice, drawn as a [`super::Modal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoticeButton {
    /// The first: it closes the notice, nothing done. The one focused at first.
    #[default]
    Keep,
    /// The second: it runs what the notice asks about.
    Run,
}

impl NoticeButton {
    /// The other button.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Keep => Self::Run,
            Self::Run => Self::Keep,
        }
    }

    /// Its place among the modal's buttons.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Keep => 0,
            Self::Run => 1,
        }
    }
}

/// The rows of a notice besides its lines: its title and the space round them.
const FRAME_ROWS: i32 = 3;

/// How many lines a notice shows at most in a window `height` pixels high.
pub fn notice_rows(height: i32, scale: Scale) -> usize {
    let room = height - menu::bar_height(scale) - 24 * scale;
    usize::try_from(room / (font::READING_LINE * scale) - FRAME_ROWS).unwrap_or(0).max(1)
}

/// A notice too long for the window, from line `scroll` on: as many lines
/// as fit, the title saying which and how to see the others.
pub fn draw_notice_scrolled(canvas: &mut Canvas, title: &str, lines: &[String], scroll: usize, scale: Scale) {
    let rows = notice_rows(canvas.height(), scale);
    if lines.len() <= rows {
        return draw_notice(canvas, title, lines, scale);
    }
    let first = scroll.min(lines.len() - rows);
    let title = format!("{title}  {}-{} of {}, wheel or arrows: more", first + 1, first + rows, lines.len());
    draw_notice_part(canvas, &title, None, (lines, first..first + rows), scale);
}

/// The height an image takes in a notice, the gap under it included: none
/// without one.
fn image_room(image: Option<&Image>, scale: Scale) -> i32 {
    image.map_or(0, |image| image.height_at(scale) + font::READING_LINE * scale)
}

/// What a notice says on its title line, at its right.
const CLOSE_HINT: &str = "Esc or click: close";

/// Where the parts of a notice go in the window.
#[derive(Debug)]
struct NoticeLayout {
    /// The notice's frame.
    rect: Rect,
    /// The left of its title and lines.
    text_x: i32,
    /// The top of its title.
    title_y: i32,
    /// The top of its first line, under the image when there is one.
    lines_y: i32,
    line_h: i32,
}

impl NoticeLayout {
    /// The notice of `row_count` lines of `lines` in a window of `window`
    /// pixels, with `image` above them: as wide as the widest of `lines`, shown
    /// or not, so that it stays put as they scroll.
    fn new(
        window: (i32, i32),
        title: &str,
        image: Option<&Image>,
        (lines, row_count): (&[String], usize),
        scale: Scale,
    ) -> Self {
        let line_h = font::READING_LINE * scale;
        // The title shares its line with the close hint.
        let title_width = text_width(title, scale.title()) + 16 * scale + text_width(CLOSE_HINT, scale);
        let lines_width = lines.iter().map(|l| text_width(l, scale)).max().unwrap_or(0);
        let image_width = image.map_or(0, |image| image.width_at(scale));
        let width = lines_width.max(title_width).max(image_width) + 32 * scale;
        let row_count = i32::try_from(row_count).unwrap_or(i32::MAX).saturating_add(FRAME_ROWS);
        let height = row_count * line_h + 16 * scale + image_room(image, scale);
        let x = ((window.0 - width) / 2).max(0);
        let y = ((window.1 - height) / 2).max(menu::bar_height(scale));
        let title_y = y + 10 * scale;
        Self {
            rect: Rect::new(x, y, width, height),
            text_x: x + 16 * scale,
            title_y,
            lines_y: title_y + 2 * line_h + image_room(image, scale),
            line_h,
        }
    }
}

/// A notice showing `image` (when there is one) then the lines `shown` of
/// `lines`, as wide as the widest of them all.
pub(super) fn draw_notice_part(
    canvas: &mut Canvas,
    title: &str,
    image: Option<&Image>,
    (lines, shown): (&[String], Range<usize>),
    scale: Scale,
) {
    let window = (canvas.width(), canvas.height());
    let layout = NoticeLayout::new(window, title, image, (lines, shown.len()), scale);
    let Rect { x, w: width, .. } = layout.rect;
    panel::draw_popup_frame(canvas, layout.rect, scale);
    canvas.text(layout.text_x, layout.title_y, title, scale.title(), theme::on_ground(theme::ACCENT));
    if let Some(image) = image {
        canvas.draw_image(x + (width - image.width_at(scale)) / 2, layout.title_y + 2 * layout.line_h, image, scale);
    }
    for (i, line) in lines[shown].iter().enumerate() {
        canvas.text(layout.text_x, layout.lines_y + i as i32 * layout.line_h, line, scale, theme::text());
    }
    let close_x = x + width - 16 * scale - text_width(CLOSE_HINT, scale);
    canvas.text(close_x, layout.title_y, CLOSE_HINT, scale, theme::muted());
}
