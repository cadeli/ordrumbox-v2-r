//! How a note looks in the pattern grid and in the piano roll, so that both
//! views draw it alike: its colour, its light-to-dark gradient, and the small square of
//! a repeat it makes (euclidean, retrigger).

use crate::canvas::Canvas;
use crate::rect::Rect;
use crate::theme::{self, Look, Rgb, TrackColor};
use ordrumbox_core::{Note, RetriggerSpacing};

/// How much lighter the top of a note is than its colour, and how much darker the bottom.
const NOTE_LIGHT: f64 = 0.18;
const NOTE_DARK: f64 = 0.12;
/// A playing note is lighter.
const NOTE_LIGHT_PLAYING: f64 = 0.35;
/// How far the colour of a note being played goes towards white.
pub(crate) const PLAYING_LIGHT: f64 = 0.6;

/// The colour of a note that is not plain, from its own properties: one that
/// makes hits of its own (retrigger, euclidean) is [`theme::GENERATED`], one
/// that may not play (probability, every Nth loop) [`theme::CHANCE`].
fn marked_color(note: &Note) -> Option<Rgb> {
    if note.euclidean_pulses > 0 || note.retrigger_count > 1 || note.retrigger_spacing != RetriggerSpacing::default() {
        Some(theme::GENERATED)
    } else {
        (note.probability < 1.0 || note.cycle > 1).then_some(theme::CHANCE)
    }
}

/// Base colour of a note in the flat look, the same in every view: a plain
/// one is [`theme::LIVE`].
#[must_use]
pub fn flat_note_color(note: &Note) -> Rgb {
    marked_color(note).unwrap_or(theme::LIVE)
}

/// Base colour of a note of a track of `colors` in the grid and in Orbit: that of
/// [`flat_note_color`], but a plain one has its track's in the cartoon look.
#[must_use]
pub fn note_color(note: &Note, colors: TrackColor) -> Rgb {
    marked_color(note).unwrap_or_else(|| colors.step_note(theme::LIVE))
}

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
