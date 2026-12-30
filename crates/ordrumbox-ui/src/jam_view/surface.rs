//! Painting the surface: a field of dots that swell round the point, whose
//! face is the filter across and the echo up, and the chips of its values.

use super::SurfaceLayout;
use crate::canvas::{Canvas, small_char_width, text_width};
use crate::character::{self, Mood};
use crate::font;
use crate::panel::{fill_rounded, hardware};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, Look, Rgb, WHITE, cartoon};
use ordrumbox_core::automation::hertz_label;
use ordrumbox_engine::Surface;

/// The dots across and up.
const DOTS: (i32, i32) = (20, 11);
/// How far the point swells the dots, in parts of the field's width.
const REACH: f64 = 0.2;
/// The radius of a dot, at rest and at the point (at scale 1).
const DOT: (f64, f64) = (1.5, 4.5);
/// The radius of the point's face (at scale 1).
const FACE: f64 = 13.0;
/// The words at the ends of the filter, and that of the echo.
const ENDS: [&str; 2] = ["dark", "bright"];
const UP: &str = "echo up";

/// What the filter's chip says: where it cuts.
fn filter_text(position: f32) -> String {
    let hz = ordrumbox_dsp::mix_filter::cutoff_hz(position);
    match hz {
        _ if position >= ordrumbox_dsp::mix_filter::OPEN => "FILTER open".into(),
        _ => format!("FILTER {}", hertz_label(hz)),
    }
}

/// Paint the surface at `surface`, `is_held` by the mouse.
pub fn draw(canvas: &mut Canvas, layout: &SurfaceLayout, surface: Surface, is_held: bool, s: Scale) {
    let ground = hardware::screen_color();
    fill_rounded(canvas, layout.area, theme::ink(), 8 * s);
    fill_rounded(canvas, layout.area.inset(2 * s.px()), ground, 7 * s);
    let point = layout.point((surface.filter, surface.echo));
    draw_dots(canvas, layout.field, point, ground, s);
    draw_words(canvas, layout, s);
    let unit = f64::from(s.px());
    if is_held {
        canvas.shade_arc(point, (0.0, FACE * unit * 1.8), (0.0, 360.0), (cartoon::YELLOW, 90));
    }
    canvas.fill_disc(point, (FACE + 2.0) * unit, (WHITE, WHITE));
    canvas.fill_disc(point, FACE * unit, (cartoon::YELLOW, cartoon::YELLOW));
    if theme::look() == Look::Cartoon {
        let mood = if is_held { Mood::Playing } else { Mood::Idle };
        character::draw_eyes(canvas, (point.0, point.1 - unit), FACE * unit * 0.36, cartoon::YELLOW, mood);
    }
    let percent = (surface.echo * 100.0).round();
    draw_chip(canvas, layout.filter, &filter_text(surface.filter), s);
    draw_chip(canvas, layout.echo, &format!("ECHO {percent} %"), s);
}

/// The dots of the field, a rainbow across, larger and brighter near `point`.
fn draw_dots(canvas: &mut Canvas, field: Rect, point: (f64, f64), ground: Rgb, s: Scale) {
    let reach = f64::from(field.w) * REACH;
    let (columns, rows) = DOTS;
    for i in 0..columns * rows {
        let (column, row) = (i % columns, i / columns);
        let along = |from: i32, length: i32, at: i32, count: i32| {
            f64::from(from) + f64::from(length) * f64::from(at) / f64::from(count - 1)
        };
        let dot = (along(field.x, field.w, column, columns), along(field.y, field.h, row, rows));
        let near = (1.0 - (dot.0 - point.0).hypot(dot.1 - point.1) / reach).max(0.0);
        let hue = cartoon::HUES[column as usize * cartoon::HUES.len() / columns as usize];
        let color = theme::mix(ground, hue, 0.5 + 0.5 * near);
        let radius = (DOT.0 + (DOT.1 - DOT.0) * near) * f64::from(s.px());
        canvas.fill_disc(dot, radius, (color, color));
    }
}

/// What the ways of the surface are, under and beside its field.
fn draw_words(canvas: &mut Canvas, layout: &SurfaceLayout, s: Scale) {
    let field = layout.field;
    let y = layout.area.bottom() - (font::SIZE + 5) * s;
    let color = hardware::LCD_TEXT;
    canvas.text(field.x, y, ENDS[0], s, color);
    canvas.text(field.right() - text_width(ENDS[1], s), y, ENDS[1], s, color);
    let x = layout.area.right() - (UP.chars().count() as i32 * small_char_width(s)) - 10 * s;
    canvas.small_text(x, layout.echo.text_top(s), UP, s, color);
}

fn draw_chip(canvas: &mut Canvas, r: Rect, text: &str, s: Scale) {
    let chip = Rect::new(r.x, r.y, r.w - 3 * s, r.h);
    let (ground, ink) = hardware::plate_colors();
    fill_rounded(canvas, chip, ground, 7 * s);
    canvas.text(chip.x + 5 * s, chip.text_top(s), text, s, ink);
}
