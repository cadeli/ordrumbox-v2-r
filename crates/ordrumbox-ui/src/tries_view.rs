//! A pattern's tries on the live bar: a small picture of each, its
//! first measure, the first track at the bottom, a heart on those kept, a ring
//! round the one that has the notes of the pattern shown.

use ordrumbox_core::song::BEATS_PER_MEASURE;
use ordrumbox_core::steps::{TICK, absolute_step};
use ordrumbox_core::{Pattern, Track};
use ordrumbox_logic::tries::Try;

use crate::canvas::{Canvas, Rgb};
use crate::panel::{Rect, hardware};
use crate::scale::Scale;
use crate::theme::{self, Look};
use crate::view::repeats;

/// The space round the notes of a picture, a note's width and its most
/// height (at scale 1).
const PICTURE_PAD: i32 = 3;
const MARK_W: i32 = 1;
const MARK_H: i32 = 2;
/// How much of white a picture's ground takes in the cartoon look.
const PASTEL: f64 = 0.35;
/// How much of its ground a note played again takes.
const REPEAT_FADE: f64 = 0.45;
/// How much of the card's ground an empty place takes.
const EMPTY_FADE: f64 = 0.55;
/// The corners' radius and the heart's width (at scale 1).
const RADIUS: i32 = 4;
const HEART_W: i32 = 9;

/// Paint the place `index` of the tries, in `r`: its try, or its empty ground.
pub fn draw_place(canvas: &mut Canvas, r: Rect, (index, found): (usize, Option<&Try>), is_shown: bool, s: Scale) {
    let ground = match theme::look() {
        Look::Flat => hardware::screen_color(),
        Look::Cartoon => theme::mix(theme::track(index), theme::WHITE, PASTEL),
    };
    let Some(found) = found else {
        return fill(canvas, r, theme::mix(ground, theme::panel(), EMPTY_FADE), RADIUS * s);
    };
    if is_shown {
        fill(canvas, r, theme::selection(), RADIUS * s);
        fill(canvas, r.inset(2 * s.px()), ground, RADIUS * s - 2 * s.px());
    } else {
        fill(canvas, r, ground, RADIUS * s);
    }
    let written = match theme::look() {
        Look::Flat => theme::track(index),
        Look::Cartoon => theme::ink(),
    };
    draw_notes(
        canvas,
        r.inset(PICTURE_PAD * s),
        found.pattern(),
        (written, theme::mix(written, ground, REPEAT_FADE)),
        s,
    );
    if found.is_kept() {
        draw_heart(canvas, (r.right() - HEART_W * s / 2, r.y + s.px()), HEART_W * s, s);
    }
}

/// `r` filled in `color`, its corners rounded by `radius`.
fn fill(canvas: &mut Canvas, r: Rect, color: Rgb, radius: i32) {
    canvas.fill_rounded_gradient(r.x, r.y, r.w, r.h, (color, color), radius);
}

/// The first measure of `pattern` in `r`, a row per track that has notes:
/// those written, over those a loop or a retrigger plays again.
fn draw_notes(canvas: &mut Canvas, r: Rect, pattern: &Pattern, (written, again): (Rgb, Rgb), s: Scale) {
    let tracks: Vec<&Track> = pattern.tracks.iter().filter(|t| !t.notes.is_empty()).collect();
    let rows = i32::try_from(tracks.len()).unwrap_or(i32::MAX).max(1);
    let (mark_w, mark_h) = (MARK_W * s, (r.h / rows).clamp(s.px(), MARK_H * s));
    let ticks = i64::from(pattern.beat_count()) * i64::from(TICK);
    let shown_beats = f64::from(pattern.beat_count()).min(f64::from(BEATS_PER_MEASURE));
    for (row, track) in (0..).zip(tracks) {
        let y = r.bottom() - mark_h - (r.h - mark_h) * row / (rows - 1).max(1);
        let step_count = shown_beats * f64::from(track.steps_per_beat());
        let mut draw = |step: i64, color: Rgb| {
            let place = step as f64 / step_count;
            if (0.0..1.0).contains(&place) {
                // A whole pixel: truncating is meant.
                canvas.fill_rect(r.x + (place * f64::from(r.w)) as i32, y, mark_w, mark_h, color);
            }
        };
        for repeat in repeats(track, ticks) {
            draw(repeat.step, again);
        }
        for note in &track.notes {
            draw(absolute_step(note.beat, note.step, track.steps_per_beat()), written);
        }
    }
}

/// A heart `w` wide, its top at the middle of `top`.
fn draw_heart(canvas: &mut Canvas, top: (i32, i32), w: i32, s: Scale) {
    let mut paint = |grown: f64, color: Rgb| {
        let (x, y, lobe) = (f64::from(top.0), f64::from(top.1), f64::from(w) / 4.0);
        for side in [-1.0, 1.0] {
            canvas.fill_disc((x + side * lobe * 0.9, y), lobe + grown, (color, color));
        }
        let point = [(x - lobe * 1.7, y + lobe * 0.5), (x + lobe * 1.7, y + lobe * 0.5), (x, y + lobe * 2.4)];
        canvas.fill_polygon(&point, grown, color);
    };
    paint(f64::from(s.px()), theme::panel());
    paint(0.0, theme::ALERT);
}
