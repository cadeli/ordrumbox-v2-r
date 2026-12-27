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

/// A curve of `points` (0 at the foot of `r`, 1 at its top) on a screen, a
/// dot on it at `dot`; dimmed unless `is_lit`.
pub(super) fn draw_curve(
    canvas: &mut Canvas,
    r: Rect,
    points: &[f64],
    dot: Option<(f64, f64)>,
    is_lit: bool,
    s: Scale,
) {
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
    if let Some((x, y)) = dot {
        let (x, y) = at(x, y);
        let centre = (f64::from(x), f64::from(y));
        canvas.fill_disc(centre, f64::from(3 * s), (theme::text(), theme::text()));
        canvas.fill_disc(centre, f64::from(2 * s), (color, color));
    }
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
            let is_tall = r.h > size + 2 * s;
            let centre = if is_tall { (r.x + r.w / 2, r.y + size / 2) } else { (r.x + size / 2, r.y + r.h / 2) };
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
