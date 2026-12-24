//! Filled polygons with a smoothed edge, their corners rounded.

use std::ops::Range;

use super::{Canvas, Rgb};

/// The lines a pixel is cut in to measure how much of it a polygon covers.
const LINES_PER_PIXEL: i32 = 4;
/// The share of a pixel every line covers whole.
const FULL: f64 = LINES_PER_PIXEL as f64;

impl Canvas<'_> {
    /// The closed polygon `points` grown by `round` pixels, which rounds its
    /// corners, its edge smoothed over what is under it.
    pub fn fill_polygon(&mut self, points: &[(f64, f64)], round: f64, color: Rgb) {
        self.fill_polygon_inside(points, color);
        if round > 0.0 {
            for (&from, &to) in points.iter().zip(points.iter().cycle().skip(1)) {
                self.fill_capsule(from, to, round, color);
            }
        }
    }

    /// The inside of `points`, as far as its edges.
    fn fill_polygon_inside(&mut self, points: &[(f64, f64)], color: Rgb) {
        let bounds = |values: &mut dyn Iterator<Item = f64>| {
            values.fold((f64::MAX, f64::MIN), |(low, high), v| (low.min(v), high.max(v)))
        };
        let (left, right) = bounds(&mut points.iter().map(|p| p.0));
        let (top, bottom) = bounds(&mut points.iter().map(|p| p.1));
        // Whole pixels around the polygon, those of the canvas only.
        let (x0, x1) = ((left.floor() as i32).max(0), (right.ceil() as i32).min(self.width()));
        let (y0, y1) = ((top.floor() as i32).max(0), (bottom.ceil() as i32).min(self.height()));
        let mut covered = vec![0.0; usize::try_from(x1 - x0).unwrap_or(0)];
        // Kept from line to line: no allocation in the loop.
        let mut found = Vec::with_capacity(points.len());
        for y in y0..y1 {
            // The pixels of the row the polygon reaches: only those are blended, then cleared.
            let mut reached = covered.len()..0;
            for line in 0..LINES_PER_PIXEL {
                let at = f64::from(y) + (f64::from(line) + 0.5) / FULL;
                crossings(points, at, &mut found);
                for [from, to] in found.as_chunks().0 {
                    reached = join(reached, cover(&mut covered, from - f64::from(x0), to - f64::from(x0)));
                }
            }
            let Some(shares) = covered.get_mut(reached.clone()) else { continue };
            for (x, share) in (x0 + reached.start as i32..).zip(shares) {
                self.blend(x, y, color, (*share / FULL * 255.0).round() as u8);
                *share = 0.0;
            }
        }
    }
}

/// The pixels of `reached` and of `span`, and those between.
fn join(reached: Range<usize>, span: Range<usize>) -> Range<usize> {
    if span.is_empty() { reached } else { reached.start.min(span.start)..reached.end.max(span.end) }
}

/// Where the edges of `points` cross the horizontal line `y`, from left to right, into `found`.
fn crossings(points: &[(f64, f64)], y: f64, found: &mut Vec<f64>) {
    let edges = points.iter().zip(points.iter().cycle().skip(1));
    found.clear();
    found.extend(
        edges
            .filter(|((_, y0), (_, y1))| (*y0 <= y) != (*y1 <= y))
            .map(|(&(x0, y0), &(x1, y1))| x0 + (y - y0) / (y1 - y0) * (x1 - x0)),
    );
    found.sort_by(f64::total_cmp);
}

/// Add to each pixel of `covered` the share of it between `from` and `to`;
/// the pixels it reached.
fn cover(covered: &mut [f64], from: f64, to: f64) -> Range<usize> {
    // Truncated to the pixels of `covered`: the casts saturate.
    let first = from.max(0.0).floor() as usize;
    let end = (to.ceil().max(0.0) as usize).min(covered.len());
    let Some(pixels) = covered.get_mut(first..end) else { return 0..0 };
    for (x, share) in (first..).zip(pixels) {
        let x = x as f64;
        *share += (to.min(x + 1.0) - from.max(x)).max(0.0);
    }
    first..end
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 20;
    const WHITE: Rgb = 0xff_ff_ff;

    fn drawn(points: &[(f64, f64)], round: f64) -> Vec<Rgb> {
        let mut pixels = vec![0; SIZE * SIZE];
        Canvas::new(&mut pixels, SIZE, SIZE).fill_polygon(points, round, WHITE);
        pixels
    }

    #[test]
    fn a_polygon_covers_its_inside_and_half_the_pixels_its_edge_halves() {
        let pixels = drawn(&[(4.0, 4.0), (10.5, 4.0), (10.5, 10.0), (4.0, 10.0)], 0.0);
        let at = |x: usize, y: usize| pixels[y * SIZE + x];
        assert_eq!((at(4, 4), at(9, 9)), (WHITE, WHITE));
        assert_eq!((at(3, 5), at(11, 5), at(5, 3), at(5, 10)), (0, 0, 0, 0));
        assert_eq!(at(10, 5), 0x80_80_80);
    }

    #[test]
    fn a_hollow_side_stays_empty_and_rounding_grows_it() {
        let notched = [(2.0, 2.0), (10.0, 10.0), (18.0, 2.0), (18.0, 18.0), (2.0, 18.0)];
        assert_eq!(drawn(&notched, 0.0)[4 * SIZE + 10], 0, "in the notch");
        let square = [(6.0, 6.0), (12.0, 6.0), (12.0, 12.0), (6.0, 12.0)];
        let pixels = drawn(&square, 3.0);
        assert_eq!(pixels[4 * SIZE + 9], WHITE, "grown");
        assert_eq!(pixels[3 * SIZE + 3], 0, "its corner is round");
    }

    #[test]
    fn a_polygon_off_the_canvas_draws_what_is_on_it() {
        let pixels = drawn(&[(-9.0, -9.0), (5.0, -9.0), (5.0, 5.0), (-9.0, 5.0)], 0.0);
        assert_eq!((pixels[0], pixels[6]), (WHITE, 0));
        assert!(drawn(&[(-9.0, -9.0), (-5.0, -9.0), (-5.0, -5.0)], 0.0).iter().all(|&p| p == 0));
    }
}
