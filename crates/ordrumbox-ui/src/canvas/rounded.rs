//! Rectangles with rounded corners, filled with a vertical gradient, and
//! one framed by another without painting twice what the inner one covers.

use std::ops::Range;

use super::{Canvas, Rgb, lerp};
use crate::panel::Rect;

/// No pixel of a row left unpainted.
const NO_HOLE: Range<i32> = 0..0;

impl Canvas<'_> {
    /// Fill the rectangle at `(x, y)` of size `w × h` with a vertical gradient
    /// from `top` to `bottom` (the pair), its corners rounded to `radius` pixels and
    /// smoothed over what is under them; parts outside the canvas are dropped.
    pub fn fill_rounded_gradient(&mut self, x: i32, y: i32, w: i32, h: i32, colors: (Rgb, Rgb), radius: i32) {
        self.fill_rounded_around(Rect::new(x, y, w, h), colors, radius, |_| NO_HOLE);
    }

    /// `outer` filled in its colour, its corners rounded to its radius, then
    /// `inner` over it in its own: a frame, as the two fills one after the
    /// other draw it. What `inner` covers whole is painted once, by it.
    pub fn fill_rounded_framed(
        &mut self,
        (outer, edge, radius): (Rect, Rgb, i32),
        (inner, fill, inner_radius): (Rect, Rgb, i32),
    ) {
        let hole = covered_whole(inner, inner_radius);
        self.fill_rounded_around(outer, (edge, edge), radius, hole);
        self.fill_rounded_gradient(inner.x, inner.y, inner.w, inner.h, (fill, fill), inner_radius);
    }

    /// [`Self::fill_rounded_gradient`] over `r`, but for the pixels of each row
    /// in `hole(y)`, left as they are: a fill painted next covers them whole.
    fn fill_rounded_around(
        &mut self,
        r: Rect,
        (top, bottom): (Rgb, Rgb),
        radius: i32,
        hole: impl Fn(i32) -> Range<i32>,
    ) {
        let Rect { x, y, w, h } = r;
        if w <= 0 || h <= 0 {
            return;
        }
        let radius = clamped_radius(radius, w, h);
        for row in 0..h {
            let color = lerp(top, bottom, row, h - 1);
            let hole = hole(y + row);
            // Distance below the top or above the bottom edge, inside the corner band.
            let edge = row.min(h - 1 - row);
            if edge >= radius {
                self.fill_row_around(x..x + w, y + row, color, &hole);
                continue;
            }
            self.fill_row_around(x + radius..x + w - radius, y + row, color, &hole);
            for col in 0..radius {
                // Coverage of the pixel by the circle of the corner, from its centre.
                let (dx, dy) = (f64::from(radius - col) - 0.5, f64::from(radius - edge) - 0.5);
                let coverage = (f64::from(radius) + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0);
                let alpha = (coverage * 255.0).round() as u8;
                let outside = [x + col, x + w - 1 - col].into_iter().filter(|at| !hole.contains(at));
                for at in outside {
                    self.blend(at, y + row, color, alpha);
                }
            }
        }
    }

    /// The pixels `columns` of row `y` in `color`, but for those of `hole`.
    fn fill_row_around(&mut self, columns: Range<i32>, y: i32, color: Rgb, hole: &Range<i32>) {
        if columns.is_empty() {
            return;
        }
        if hole.is_empty() {
            self.fill_rect(columns.start, y, columns.end - columns.start, 1, color);
            return;
        }
        let (left_end, right_start) =
            (hole.start.clamp(columns.start, columns.end), hole.end.clamp(columns.start, columns.end));
        self.fill_rect(columns.start, y, left_end - columns.start, 1, color);
        self.fill_rect(right_start, y, columns.end - right_start, 1, color);
    }
}

/// The radius a rounded rectangle `w × h` is drawn with: half its smaller side at most.
fn clamped_radius(radius: i32, w: i32, h: i32) -> i32 {
    radius.clamp(0, w.min(h) / 2)
}

/// The pixels of each row that the rounded rectangle `r` fills whole, with
/// no blend: all of the row between its corners, the middle of a corner's row.
fn covered_whole(r: Rect, radius: i32) -> impl Fn(i32) -> Range<i32> {
    // An empty rectangle fills nothing.
    let radius = if r.w > 0 && r.h > 0 { clamped_radius(radius, r.w, r.h) } else { 0 };
    move |y| {
        if r.w <= 0 || r.h <= 0 || !(r.y..r.bottom()).contains(&y) {
            NO_HOLE
        } else if (r.y + radius..r.bottom() - radius).contains(&y) {
            r.x..r.right()
        } else {
            r.x + radius..r.right() - radius
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_drawn_as_its_two_fills_one_after_the_other() {
        let shapes = [
            (Rect::new(2, 3, 30, 20), 6, 2, 4),
            (Rect::new(-4, 5, 20, 9), 8, 1, 7),
            (Rect::new(10, 10, 6, 6), 3, 3, 0),
            (Rect::new(1, 1, 38, 28), 0, 2, 0),
            (Rect::new(5, 2, 12, 26), 20, 2, 18),
            (Rect::new(5, 2, 3, 26), 4, 2, 2),
        ];
        for (outer, radius, t, inner_radius) in shapes {
            let inner = outer.inset(t);
            let mut one_after_the_other = vec![0x0011_2233; 40 * 30];
            let mut canvas = Canvas::new(&mut one_after_the_other, 40, 30);
            canvas.fill_rounded_gradient(outer.x, outer.y, outer.w, outer.h, (0xff0000, 0xff0000), radius);
            canvas.fill_rounded_gradient(inner.x, inner.y, inner.w, inner.h, (0x00ff00, 0x00ff00), inner_radius);
            let mut framed = vec![0x0011_2233; 40 * 30];
            Canvas::new(&mut framed, 40, 30)
                .fill_rounded_framed((outer, 0xff0000, radius), (inner, 0x00ff00, inner_radius));
            assert!(framed == one_after_the_other, "{outer:?} {radius} {t} {inner_radius}");
        }
    }
}
