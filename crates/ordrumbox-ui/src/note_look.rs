//! How a note looks in the pattern grid and in the piano roll, so that both
//! views draw it alike: its light-to-dark gradient, and the small square of
//! a repeat it makes (euclidean, retrigger).

use crate::canvas::Canvas;
use crate::panel::Rect;
use crate::theme::{self, Look, Rgb};

/// How much lighter the top of a note is than its colour, and how much darker the bottom.
const NOTE_LIGHT: f64 = 0.18;
const NOTE_DARK: f64 = 0.12;
/// A playing note is lighter.
const NOTE_LIGHT_PLAYING: f64 = 0.35;
/// How far the colour of a note being played goes towards white.
pub(crate) const PLAYING_LIGHT: f64 = 0.6;

/// The light-to-dark gradient of a note of `color`, lighter while it plays.
#[must_use]
pub fn note_gradient(color: Rgb, lit: bool) -> (Rgb, Rgb) {
    let light = if lit { NOTE_LIGHT_PLAYING } else { NOTE_LIGHT };
    (theme::mix(color, theme::WHITE, light), theme::mix(color, theme::BLACK, NOTE_DARK))
}

/// The body of a note in `r`, filled with `gradient`, its corners rounded by
/// `radius`; outlined in the cartoon look.
pub fn draw_note_shape(canvas: &mut Canvas, r: Rect, gradient: (Rgb, Rgb), radius: i32) {
    // Thinner on a narrow note, so that each note of a chord has its outline.
    let shortest = r.w.min(r.h);
    let edge = (radius / 2).min(((shortest - 1) / 4).max(1));
    if theme::look() == Look::Flat || edge < 1 || shortest <= 2 * edge {
        canvas.fill_rounded_gradient(r.x, r.y, r.w, r.h, gradient, radius);
        return;
    }
    canvas.fill_rounded_gradient(r.x, r.y, r.w, r.h, (theme::ink(), theme::ink()), 2 * radius);
    let inside = r.inset(edge);
    canvas.fill_rounded_gradient(inside.x, inside.y, inside.w, inside.h, gradient, (2 * radius - edge).max(0));
}

/// A repeat of a note of `color` in `cell`: a square of half the cell,
/// centred, its corners rounded by `radius`.
pub fn draw_ghost(canvas: &mut Canvas, cell: Rect, color: Rgb, radius: i32) {
    let iw = ((f64::from(cell.w) * 0.5).round() as i32).max(1);
    let ih = ((f64::from(cell.h) * 0.5).round() as i32).max(1);
    let (gx, gy) = (cell.x + (cell.w - iw) / 2, cell.y + (cell.h - ih) / 2);
    canvas.fill_rounded_gradient(gx, gy, iw, ih, note_gradient(color, false), radius);
}
