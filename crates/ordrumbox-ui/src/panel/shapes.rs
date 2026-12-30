//! Shapes both looks of the panel draw, flat (`draw.rs`) and hardware
//! (`hardware.rs`): centred labels, the arrows of a spin, waves; and the
//! frame of a panel drawn over the window.

use super::cartoon;
use crate::canvas::{Canvas, Direction, fit, text_width};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, Look, Rgb};

/// The room of a label centred on a button `r`: all of it, as a character's
/// cell, rounded up to the pixel at ×1.25 and ×1.75, takes the margins left.
pub(super) const fn label_room(r: Rect) -> i32 {
    r.w
}

/// The room of the choice shown on a closed list `r`, before its mark.
pub(super) fn choice_room(r: Rect, s: Scale) -> i32 {
    r.w - 16 * s
}

/// The room of a caption centred under a knob `r`: a pixel more on each side.
pub(super) fn caption_room(r: Rect, s: Scale) -> i32 {
    r.w + 2 * s.px()
}

/// Whether the words of `item` are drawn whole: a button's, the choice of a
/// closed list, a tall knob's name and value.
#[cfg(test)]
pub fn is_whole(item: &super::Item, s: Scale) -> bool {
    use super::Kind;
    let r = item.rect;
    let fits = |text: &str, room: i32| text_width(text, s) <= room;
    match &item.kind {
        Kind::Button { label, .. } | Kind::Nav { label, .. } | Kind::Trigger { label, .. } => {
            fits(label, label_room(r))
        }
        Kind::Select { labels, selected, .. } => labels.get(*selected).is_none_or(|l| fits(l, choice_room(r, s))),
        Kind::Value { spec, label, text, .. } if spec.style == crate::control::Style::Knob && super::is_tall(r, s) => {
            label.iter().chain([text]).all(|caption| fits(caption, caption_room(r, s)))
        }
        _ => true,
    }
}

/// `label` centred across `r` with its top at `y`, cut to its room.
pub(super) fn draw_label_under(canvas: &mut Canvas, r: Rect, y: i32, label: &str, color: Rgb, s: Scale) {
    let label = fit(label, caption_room(r, s), s);
    canvas.text(r.x + (r.w - text_width(&label, s)) / 2, y, &label, s, color);
}

/// `label` centred in `r`, cut so that it never spills out of it.
pub fn draw_label_in(canvas: &mut Canvas, r: Rect, label: &str, color: Rgb, s: Scale) {
    let label = fit(label, label_room(r), s);
    let x = r.x + (r.w - text_width(&label, s)) / 2;
    canvas.text(x, r.text_top(s), &label, s, color);
}

/// A small triangle in the middle of `r`, pointing up or down.
pub(super) fn draw_arrow(canvas: &mut Canvas, r: Rect, direction: Direction, color: Rgb, s: Scale) {
    let rows = 3 * s;
    let (cx, top) = (r.x + r.w / 2, r.y + (r.h - rows) / 2);
    for row in 0..rows {
        let half = match direction {
            Direction::Up => row,
            Direction::Down => rows - 1 - row,
        };
        canvas.fill_rect(cx - half, top + row, 2 * half + 1, 1, color);
    }
}

/// `values` (-1 to 1) across `r` as a line `t` thick, 0 in the middle.
pub(super) fn draw_wave(canvas: &mut Canvas, r: Rect, values: &[f64], t: i32, color: Rgb) {
    let mid = r.y + r.h / 2;
    let reach = f64::from(r.h / 2 - t);
    let last = values.len().saturating_sub(1).max(1) as i32;
    // Pixels: truncating is meant.
    let points = values.iter().enumerate().map(|(i, v)| (r.x + i as i32 * (r.w - 1) / last, mid - (v * reach) as i32));
    canvas.polyline(points, t, color);
}

/// A sample's waveform `points` across `r`, mirrored around its middle line
/// (`t` thick, in `line`) and scaled to its own peak, in `wave`: a quiet
/// sample shows its shape as well as a loud one.
pub(super) fn draw_mirrored(canvas: &mut Canvas, r: Rect, points: &[f64], (line, wave): (Rgb, Rgb), t: i32) {
    let peak = points.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let gain = if peak > 0.0 { 1.0 / peak } else { 0.0 };
    let mid = r.y + r.h / 2;
    canvas.fill_rect(r.x, mid, r.w, t, line);
    for direction in [Direction::Up, Direction::Down] {
        canvas.draw_profile((r.x, mid, r.w), r.h / 2, (points, gain), direction, wave);
    }
}

/// `r` in a frame of the line's colour, `t` thick, filled with `inside`.
pub(super) fn framed(canvas: &mut Canvas, r: Rect, t: i32, inside: Rgb) {
    canvas.fill(r, theme::line());
    canvas.fill(r.inset(t), inside);
}

/// The frame of a panel drawn over the window in `r` (a modal, a list, the
/// file picker): a shade round it, a line, and the panel's background; an
/// outlined bubble in the cartoon look.
pub fn draw_popup_frame(canvas: &mut Canvas, r: Rect, s: Scale) {
    if theme::look() == Look::Cartoon {
        return cartoon::draw_bubble(canvas, r.inset(-4 * s), s);
    }
    canvas.fill_rect(r.x - 4 * s, r.y - 4 * s, r.w + 8 * s, r.h + 8 * s, theme::shade());
    framed(canvas, r, s.px(), theme::panel());
}

/// The ground of an open list in `r`: the panel's in a line; an outlined
/// bubble in the cartoon look.
pub(super) fn draw_list_ground(canvas: &mut Canvas, r: Rect, s: Scale) {
    if theme::look() == Look::Cartoon {
        return cartoon::draw_list(canvas, r, s);
    }
    framed(canvas, r, s.px(), theme::panel());
}
