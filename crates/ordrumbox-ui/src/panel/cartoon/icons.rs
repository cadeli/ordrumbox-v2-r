//! The symbols of the cartoon frame, drawn on a square: what each view
//! shows, and PLAY's triangle.

use crate::canvas::Canvas;
use crate::panel::ViewButton;
use crate::rect::Rect;
use crate::theme::Rgb;

/// A stroke with round ends, from one point of the square to another.
type Stroke = ((f64, f64), (f64, f64));

/// The pixel at `(x, y)` of `r`, each from 0 to 1 across it.
fn at(r: Rect, (x, y): (f64, f64)) -> (f64, f64) {
    (f64::from(r.x) + x * f64::from(r.w), f64::from(r.y) + y * f64::from(r.h))
}

/// PLAY's triangle, its corners rounded.
pub(super) fn draw_play(canvas: &mut Canvas, r: Rect, color: Rgb) {
    let corners = [(0.2, 0.12), (0.88, 0.5), (0.2, 0.88)].map(|corner| at(r, corner));
    canvas.fill_polygon(&corners, f64::from(r.w) * 0.08, color);
}

/// The icon of `view`.
pub(super) fn draw_view(canvas: &mut Canvas, r: Rect, view: ViewButton, color: Rgb) {
    let size = f64::from(r.w);
    let mut bars = |lines: &[Stroke], radius: f64| {
        for &(from, to) in lines {
            canvas.fill_capsule(at(r, from), at(r, to), size * radius, color);
        }
    };
    match view {
        ViewButton::Grid => {
            bars(&[(0.24, 0.24), (0.76, 0.24), (0.24, 0.76), (0.76, 0.76)].map(|dot| (dot, dot)), 0.2);
        }
        ViewButton::Orbit => {
            bars(&circle(), 0.08);
            bars(&[((0.5, 0.5), (0.5, 0.5))], 0.14);
        }
        ViewButton::PianoRoll => {
            bars(&[((0.1, 0.8), (0.4, 0.8)), ((0.35, 0.5), (0.7, 0.5)), ((0.6, 0.2), (0.9, 0.2))], 0.12);
        }
        ViewButton::Synth => bars(&wave(), 0.1),
        ViewButton::Mixer => {
            bars(&[0.17, 0.5, 0.83].map(|x| ((x, 0.08), (x, 0.92))), 0.06);
            bars(&[(0.17, 0.65), (0.5, 0.3), (0.83, 0.55)].map(|cap| (cap, cap)), 0.17);
        }
        ViewButton::Stage => {
            let floor = [(0.34, 0.2), (0.66, 0.2), (0.9, 0.82), (0.1, 0.82)].map(|corner| at(r, corner));
            canvas.fill_polygon(&floor, size * 0.08, color);
        }
        ViewButton::Kit => {
            bars(&[((0.24, 0.24), (0.24, 0.24))], 0.22);
            bars(&[((0.7, 0.2), (0.82, 0.2)), ((0.7, 0.3), (0.82, 0.3))], 0.13);
            let triangle = [(0.26, 0.62), (0.44, 0.9), (0.08, 0.9)].map(|corner| at(r, corner));
            canvas.fill_polygon(&triangle, size * 0.06, color);
            let diamond = [(0.76, 0.54), (0.98, 0.76), (0.76, 0.98), (0.54, 0.76)].map(|corner| at(r, corner));
            canvas.fill_polygon(&diamond, 0.0, color);
        }
        ViewButton::Song => {
            bars(&[((0.12, 0.28), (0.46, 0.28)), ((0.78, 0.28), (0.88, 0.28)), ((0.3, 0.72), (0.88, 0.72))], 0.14);
        }
    }
}

/// A ring round the square, in short lines.
fn circle() -> [Stroke; 16] {
    let point = |i: usize| {
        let (sin, cos) = (i as f64 / 16.0 * std::f64::consts::TAU).sin_cos();
        (0.5 + 0.4 * cos, 0.5 + 0.4 * sin)
    };
    std::array::from_fn(|i| (point(i), point(i + 1)))
}

/// One turn of a sine from left to right, in short lines.
fn wave() -> [Stroke; 10] {
    let point = |i: usize| {
        let turn = i as f64 / 10.0;
        (0.06 + 0.88 * turn, 0.5 - 0.34 * (turn * std::f64::consts::TAU).sin())
    };
    std::array::from_fn(|i| (point(i), point(i + 1)))
}
