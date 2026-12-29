//! The playhead, the same in the grid, the piano roll and the song: a line
//! where they are, and in the cartoon look the DJ's head on the ruler over it.

use crate::canvas::Canvas;
use crate::character::{Mood, draw_eyes};
use crate::scale::Scale;
use crate::theme::{self, Look, Rgb};

/// The line's colour in the flat look; it is of ink in the cartoon one.
const LINE: Rgb = theme::LIVE;
/// The DJ's beanie.
const BEANIE: Rgb = 0x00B2_1FC4;

/// The line at `x`, `height` high from `top`.
pub fn draw_line(canvas: &mut Canvas, x: i32, (top, height): (i32, i32), s: Scale) {
    let color = match theme::look() {
        Look::Flat => theme::on_ground(LINE),
        Look::Cartoon => theme::ink(),
    };
    canvas.fill_rect(x - s.px(), top, 2 * s, height, color);
}

/// The DJ's head over the line at `x`, on the ruler `height` high from
/// `top`, in the cartoon look; nothing in the flat one.
pub fn draw_head(canvas: &mut Canvas, x: i32, (top, height): (i32, i32), s: Scale) {
    if theme::look() == Look::Flat {
        return;
    }
    let u = f64::from(height) / 18.0;
    let (cx, foot, ink) = (f64::from(x), f64::from(top) + 17.0 * u, theme::ink());
    let outline = f64::from(s.px());
    let face =
        [(cx - 3.6 * u, foot - 9.0 * u), (cx + 3.6 * u, foot - 9.0 * u), (cx + 5.6 * u, foot), (cx - 5.6 * u, foot)];
    let hat = ((cx - 2.6 * u, foot - 10.4 * u), (cx + 2.6 * u, foot - 10.4 * u));
    let pompom = (cx, foot - 14.6 * u);
    for (grown, face_color, hat_color) in [(outline, ink, ink), (0.0, theme::WHITE, BEANIE)] {
        canvas.fill_polygon(&face, u + grown, face_color);
        canvas.fill_disc(pompom, 1.6 * u + grown, (hat_color, hat_color));
        canvas.fill_capsule(hat.0, hat.1, 2.8 * u + grown, hat_color);
    }
    draw_eyes(canvas, (cx, foot - 4.6 * u), 2.4 * u, theme::WHITE, Mood::Idle);
}
