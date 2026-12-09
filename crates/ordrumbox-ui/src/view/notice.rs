//! Tooltips, toasts and notices drawn over the screen.

use crate::canvas::{Canvas, chars_in, text_width};
use crate::frame::margin;
use crate::image::Image;
use crate::panel::Rect;
use crate::scale::Scale;
use crate::{font, menu, theme};

/// The hover bubble over a note (`pp-tooltip`): centered above `cell`, kept in the window.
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
    let y = if above >= 0 { above } else { (cell.y + cell.h + 4 * scale).min((canvas.height() - h).max(0)) };
    canvas.fill_rect(x, y, w, h, theme::line());
    canvas.fill_rect(x + scale.px(), y + scale.px(), w - 2 * scale, h - 2 * scale, theme::shade());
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
    let text: String = message.chars().take(chars_in(room, big)).collect();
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
/// moves.
pub fn draw_toast(canvas: &mut Canvas, message: &str, bottom: i32, scale: Scale) {
    let big = scale.times(2);
    let (pad_y, border) = (12 * scale, scale.px());
    let (Rect { x, y, w, h }, text) = toast_layout(canvas.width(), message, bottom, scale);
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
    draw_notice_part(canvas, title, None, lines, scale, None);
}

/// A notice with `image` centred between its title and its lines (about).
pub fn draw_notice_with_image(canvas: &mut Canvas, title: &str, image: &Image, lines: &[String], scale: Scale) {
    draw_notice_part(canvas, title, Some(image), lines, scale, None);
}

/// A button of a choice notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeButton {
    /// The first: it closes the notice, nothing done.
    Keep,
    /// The second: it runs what the notice asks about.
    Run,
}

impl NoticeButton {
    /// The button ENTER runs: [`Self::Run`] when `yes`, else [`Self::Keep`].
    #[must_use]
    pub const fn focused(yes: bool) -> Self {
        if yes { Self::Run } else { Self::Keep }
    }
}

/// A notice with two buttons under its lines (Keep, then Run): `focus` says
/// which one ENTER would run, shown in brackets and in colour.
pub fn draw_notice_choice(
    canvas: &mut Canvas,
    title: &str,
    lines: &[String],
    buttons: [&str; 2],
    focus: NoticeButton,
    scale: Scale,
) {
    draw_notice_part(canvas, title, None, lines, scale, Some((buttons, focus)));
}

/// Height of a notice's line, per scale unit.
pub(super) const NOTICE_LINE: i32 = 11;

/// How many lines a notice shows at most in a window `height` pixels high.
pub fn notice_rows(height: i32, scale: Scale) -> usize {
    let room = height - menu::bar_height(scale) - 24 * scale;
    usize::try_from(room / (NOTICE_LINE * scale) - 3).unwrap_or(0).max(1)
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
    draw_notice_part(canvas, &title, None, &lines[first..first + rows], scale, None);
}

/// The height an image takes in a notice, the gap under it included: none
/// without one.
fn image_room(image: Option<&Image>, scale: Scale) -> i32 {
    image.map_or(0, |image| image.height_at(scale) + NOTICE_LINE * scale)
}

/// What a notice says on its title line, at its right.
const CLOSE_HINT: &str = "ESC or click: close";

/// The two buttons of a choice notice, as drawn: the one ENTER would run in
/// brackets.
#[derive(Debug)]
struct ButtonTexts {
    first: String,
    second: String,
    focus: NoticeButton,
}

impl ButtonTexts {
    fn new(buttons: [&str; 2], focus: NoticeButton) -> Self {
        let [a, b] = buttons;
        let (first, second) = match focus {
            NoticeButton::Keep => (format!("[ {a} ]"), b.to_owned()),
            NoticeButton::Run => (a.to_owned(), format!("[ {b} ]")),
        };
        Self { first, second, focus }
    }

    /// The width of the line the two buttons share.
    fn width(&self, scale: Scale) -> i32 {
        text_width(&format!("{}   {}", self.first, self.second), scale)
    }
}

/// Where the parts of a notice go in the window: what its hit tests and its
/// drawing share.
#[derive(Debug)]
struct NoticeLayout {
    /// The notice's frame.
    rect: Rect,
    /// The left of its title, lines and buttons.
    text_x: i32,
    /// The top of its title.
    title_y: i32,
    /// The top of its first line, under the image when there is one.
    lines_y: i32,
    line_h: i32,
}

impl NoticeLayout {
    /// The notice of `lines` in a window of `window` pixels, with `image`
    /// above its lines and `buttons` under them.
    fn new(
        window: (i32, i32),
        title: &str,
        image: Option<&Image>,
        lines: &[String],
        buttons: Option<&ButtonTexts>,
        scale: Scale,
    ) -> Self {
        let line_h = NOTICE_LINE * scale;
        // The title shares its line with the close hint.
        let title_width = text_width(title, scale.title()) + 16 * scale + text_width(CLOSE_HINT, scale);
        let buttons_width = buttons.map_or(0, |b| b.width(scale));
        let lines_width = lines.iter().map(|l| text_width(l, scale)).max().unwrap_or(0).max(buttons_width);
        let image_width = image.map_or(0, |image| image.width_at(scale));
        let width = lines_width.max(title_width).max(image_width) + 32 * scale;
        let row_count = lines.len() as i32 + 3 + i32::from(buttons.is_some());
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

    /// The top of the line of buttons, under `line_count` lines.
    fn buttons_y(&self, line_count: usize) -> i32 {
        self.lines_y + line_count as i32 * self.line_h
    }

    /// The rectangles of the two buttons, under `line_count` lines.
    fn button_rects(&self, texts: &ButtonTexts, line_count: usize, scale: Scale) -> [(NoticeButton, Rect); 2] {
        let y = self.buttons_y(line_count);
        let first_w = text_width(&texts.first, scale);
        let second_x = self.text_x + first_w + 3 * scale;
        [
            (NoticeButton::Keep, Rect::new(self.text_x, y, first_w, self.line_h)),
            (NoticeButton::Run, Rect::new(second_x, y, text_width(&texts.second, scale), self.line_h)),
        ]
    }

    /// The line of `line_count` lines that `y` is on.
    fn line_at(&self, line_count: usize, y: i32) -> Option<usize> {
        crate::panel::row_at(y, self.lines_y, self.line_h).filter(|&i| i < line_count)
    }
}

/// The line of a notice's `lines` that `(px, py)` is on, in a window of
/// `window` pixels; `None` outside the notice or off its lines.
pub fn notice_line_at(
    window: (i32, i32),
    title: &str,
    lines: &[String],
    scale: Scale,
    px: i32,
    py: i32,
) -> Option<usize> {
    let layout = NoticeLayout::new(window, title, None, lines, None, scale);
    layout.rect.contains(px, py).then(|| layout.line_at(lines.len(), py)).flatten()
}

/// Whether `(px, py)` is inside a notice of `lines`.
pub fn notice_contains(window: (i32, i32), title: &str, lines: &[String], scale: Scale, px: i32, py: i32) -> bool {
    NoticeLayout::new(window, title, None, lines, None, scale).rect.contains(px, py)
}

/// The button of a choice notice that `(px, py)` is on; `None` elsewhere,
/// where the notice closes.
pub fn notice_button_at(
    window: (i32, i32),
    title: &str,
    lines: &[String],
    buttons: [&str; 2],
    focus: NoticeButton,
    scale: Scale,
    at: (i32, i32),
) -> Option<NoticeButton> {
    let texts = ButtonTexts::new(buttons, focus);
    let layout = NoticeLayout::new(window, title, None, lines, Some(&texts), scale);
    let rects = layout.button_rects(&texts, lines.len(), scale);
    rects.into_iter().find_map(|(button, rect)| rect.contains(at.0, at.1).then_some(button))
}

/// A notice showing `image` (when there is one) then `lines`, as wide as the
/// widest of them (`choice` adds its two buttons as one more line).
pub(super) fn draw_notice_part(
    canvas: &mut Canvas,
    title: &str,
    image: Option<&Image>,
    lines: &[String],
    scale: Scale,
    choice: Option<([&str; 2], NoticeButton)>,
) {
    // The buttons share one line, the one ENTER runs in brackets.
    let buttons = choice.map(|(buttons, focus)| ButtonTexts::new(buttons, focus));
    let layout = NoticeLayout::new((canvas.width(), canvas.height()), title, image, lines, buttons.as_ref(), scale);
    let Rect { x, y, w: width, h: height } = layout.rect;
    canvas.fill_rect(x - 4 * scale, y - 4 * scale, width + 8 * scale, height + 8 * scale, theme::shade());
    canvas.fill_rect(x, y, width, height, theme::line());
    canvas.fill_rect(x + scale.px(), y + scale.px(), width - 2 * scale, height - 2 * scale, theme::panel());
    canvas.text(layout.text_x, layout.title_y, title, scale.title(), theme::ACCENT);
    if let Some(image) = image {
        canvas.draw_image(x + (width - image.width_at(scale)) / 2, layout.title_y + 2 * layout.line_h, image, scale);
    }
    for (i, line) in lines.iter().enumerate() {
        canvas.text(layout.text_x, layout.lines_y + i as i32 * layout.line_h, line, scale, theme::text());
    }
    if let Some(texts) = &buttons {
        let (first_color, second_color) = match texts.focus {
            NoticeButton::Keep => (theme::ACCENT, theme::muted()),
            NoticeButton::Run => (theme::muted(), theme::ACCENT),
        };
        let [(_, first), (_, second)] = layout.button_rects(texts, lines.len(), scale);
        canvas.text(first.x, first.y, &texts.first, scale, first_color);
        canvas.text(second.x, second.y, &texts.second, scale, second_color);
    }
    let close_x = x + width - 16 * scale - text_width(CLOSE_HINT, scale);
    canvas.text(close_x, layout.title_y, CLOSE_HINT, scale, theme::muted());
}
