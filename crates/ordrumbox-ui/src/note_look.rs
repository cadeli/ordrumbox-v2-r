//! How a note looks in the pattern grid and in the piano roll, so that both
//! views draw it alike: its light-to-dark gradient, and the small square of
//! a repeat it makes (euclidean, retrigger).

use crate::canvas::{Canvas, Rgb};
use crate::panel::Rect;
use crate::theme;

/// How much lighter the top of a note is than its colour, and how much darker the bottom.
const NOTE_LIGHT: f64 = 0.18;
const NOTE_DARK: f64 = 0.12;
/// A playing note is lighter.
const NOTE_LIGHT_PLAYING: f64 = 0.35;

/// The light-to-dark gradient of a note of `color`, lighter while it plays.
#[must_use]
pub fn note_gradient(color: Rgb, lit: bool) -> (Rgb, Rgb) {
    let light = if lit { NOTE_LIGHT_PLAYING } else { NOTE_LIGHT };
    (theme::mix(color, theme::WHITE, light), theme::mix(color, theme::BLACK, NOTE_DARK))
}

/// A repeat of a note of `color` in `cell`: a square of half the cell,
/// centred, its corners rounded by `radius`.
pub fn draw_ghost(canvas: &mut Canvas, cell: Rect, color: Rgb, radius: i32) {
    let iw = ((f64::from(cell.w) * 0.5).round() as i32).max(1);
    let ih = ((f64::from(cell.h) * 0.5).round() as i32).max(1);
    let (gx, gy) = (cell.x + (cell.w - iw) / 2, cell.y + (cell.h - ih) / 2);
    canvas.fill_rounded_gradient(gx, gy, iw, ih, note_gradient(color, false), radius);
}
