//! An LFO drawn: its curve on a screen, and the range it moves a control
//! over, along that control.

use super::{LFO, knob_size, theme};
use crate::canvas::Canvas;
use crate::panel::Rect;
use crate::scale::Scale;

/// A knob's travel: where it starts and how far it goes, in degrees (0: right, clockwise).
const KNOB_TRAVEL: (f64, f64) = (135.0, 270.0);
/// The shortest range drawn, so an LFO that hardly moves still shows.
const MIN_SWEEP: f64 = 0.02;
/// The size of the tag of a control an LFO moves (at scale 1).
pub const TAG: (i32, i32) = (15, 10);
/// The wave on it, a height (0 at the top) per column.
const TAG_WAVE: [i32; 10] = [3, 1, 0, 0, 1, 3, 4, 4, 3, 1];

/// Which way the range of an LFO is drawn over its control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingPath {
    /// Round a knob.
    Arc,
    /// Along a slider's bar.
    Across,
    /// Up a fader's groove.
    Up,
}

/// A curve of `points` (0 at the foot of `r`, 1 at its top) on a screen,
/// dimmed unless `is_lit`, under a vertical line at `playhead` (0–1 across).
pub(super) fn draw_curve(canvas: &mut Canvas, r: Rect, points: &[f64], playhead: Option<f64>, is_lit: bool, s: Scale) {
    let t = s.px();
    super::fill_framed(canvas, (r, theme::line(), 2 * s), t, (theme::screen(), 2 * s));
    let inside = r.inset(3 * s);
    let color = if is_lit { LFO } else { theme::disabled() };
    // Pixels: truncating is meant.
    let at = |x: f64, y: f64| {
        (inside.x + (x * f64::from(inside.w - 1)) as i32, inside.bottom() - 1 - (y * f64::from(inside.h - 1)) as i32)
    };
    let last = points.len().saturating_sub(1).max(1) as f64;
    canvas.polyline(points.iter().enumerate().map(|(i, &y)| at(i as f64 / last, y)), 2 * t, color);
    if let Some(playhead) = playhead {
        let w = 2 * s;
        let x = (at(playhead, 0.0).0 - w / 2).clamp(inside.x, inside.right() - w);
        canvas.fill_rect(x, inside.y, w, inside.h, theme::LIVE);
    }
}

/// The centre of the knob of a control in `r`: at its top when it is tall, else at its left.
fn knob_centre(r: Rect, s: Scale) -> (i32, i32) {
    let size = knob_size(r, s);
    let is_tall = r.h > size + 2 * s;
    if is_tall { (r.x + r.w / 2, r.y + size / 2) } else { (r.x + size / 2, r.y + r.h / 2) }
}

/// Where the tag goes on the knob of a control in `r`: over its top right corner.
#[must_use]
pub fn knob_tag_rect(r: Rect, s: Scale) -> Rect {
    let ((x, y), reach) = (knob_centre(r, s), knob_size(r, s) / 2 - 3 * s);
    Rect::new(x + reach, y - reach - 6 * s, TAG.0 * s, TAG.1 * s)
}

/// The tag of a control an LFO moves, a wave on a small screen as the LFO's own.
pub(super) fn draw_tag(canvas: &mut Canvas, r: Rect, s: Scale) {
    super::fill_framed(canvas, (r, LFO, 2 * s), s.px(), (theme::screen(), 2 * s));
    let wave = (0..).zip(TAG_WAVE).map(|(column, height)| (r.x + (2 + column) * s, r.y + (2 + height) * s));
    canvas.polyline(wave, 2 * s.px(), LFO);
}

/// The part `from`–`to` (0–1) of the travel of a control in `r`, along `path`.
pub(super) fn draw_swing(canvas: &mut Canvas, r: Rect, path: SwingPath, (from, to): (f64, f64), s: Scale) {
    let (low, high) = (from.min(to), from.max(to));
    let sweep = (high - low).max(MIN_SWEEP);
    let color = theme::on_ground(LFO);
    // Pixels: truncating is meant.
    let along = |length: i32| ((low * f64::from(length)) as i32, ((sweep * f64::from(length)) as i32).max(s.px()));
    match path {
        SwingPath::Arc => {
            let size = knob_size(r, s);
            let centre = knob_centre(r, s);
            let radius = f64::from(size) / 2.0;
            let (start, travel) = KNOB_TRAVEL;
            canvas.fill_arc(
                (f64::from(centre.0), f64::from(centre.1)),
                (radius + f64::from(s.px()) / 2.0, radius + f64::from(5 * s) / 2.0),
                (start + travel * low, travel * sweep),
                color,
            );
        }
        SwingPath::Across => {
            let (x, w) = along(r.w);
            canvas.fill_rect(r.x + x, r.y, w, r.h, color);
        }
        SwingPath::Up => {
            let (y, h) = along(r.h);
            canvas.fill_rect(r.x, r.bottom() - y - h, r.w, h, color);
        }
    }
}
