//! Shapes with a smoothed edge: thick lines with round ends, and arcs.

use super::{Canvas, Rgb};

/// How much of a pixel a shape covers (0–255), its edge `inside` pixels past the pixel's centre.
fn coverage(inside: f64) -> u8 {
    ((inside + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The length of `(x, y)`: a few hundred pixels at most, so the plain root
/// does, in less time than `hypot`, which guards against overflow.
fn length(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

impl Canvas<'_> {
    /// A line from `(x0, y0)` to `(x1, y1)` with round ends, `radius` pixels
    /// to each side of it, its edge smoothed over what is under it.
    pub fn fill_capsule(&mut self, (x0, y0): (f64, f64), (x1, y1): (f64, f64), radius: f64, color: Rgb) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let length_2 = dx * dx + dy * dy;
        // Whole pixels around the line: rounding outwards is meant.
        for y in (y0.min(y1) - radius).floor() as i32..=(y0.max(y1) + radius).ceil() as i32 {
            for x in (x0.min(x1) - radius).floor() as i32..=(x0.max(x1) + radius).ceil() as i32 {
                let (px, py) = (f64::from(x) + 0.5 - x0, f64::from(y) + 0.5 - y0);
                // The point of the line nearest to the pixel, from 0 to 1 along it.
                let along = if length_2 > 0.0 { ((px * dx + py * dy) / length_2).clamp(0.0, 1.0) } else { 0.0 };
                let distance = length(px - along * dx, py - along * dy);
                self.blend(x, y, color, coverage(radius - distance));
            }
        }
    }

    /// An arc centred on `(cx, cy)` between the radii `inner` and `outer`,
    /// `sweep` degrees clockwise from `start` (0 to the right), its edges
    /// smoothed over what is under it.
    pub fn fill_arc(
        &mut self,
        (cx, cy): (f64, f64),
        (inner, outer): (f64, f64),
        (start, sweep): (f64, f64),
        color: Rgb,
    ) {
        if sweep <= 0.0 {
            return;
        }
        // The directions of the two ends: a pixel's distance past each is a
        // cross product, so no angle is computed per pixel.
        let direction = |degrees: f64| degrees.to_radians().sin_cos();
        let ((start_y, start_x), (end_y, end_x)) = (direction(start), direction(start + sweep));
        // Whole pixels around the arc: rounding outwards is meant.
        for y in (cy - outer).floor() as i32..=(cy + outer).ceil() as i32 {
            for x in (cx - outer).floor() as i32..=(cx + outer).ceil() as i32 {
                let (px, py) = (f64::from(x) + 0.5 - cx, f64::from(y) + 0.5 - cy);
                let distance = length(px, py);
                let across = (outer - distance).min(distance - inner);
                if across <= -0.5 {
                    continue;
                }
                let (past_start, before_end) = (start_x * py - start_y * px, px * end_y - py * end_x);
                // Over half a turn, being on the right side of one end is enough.
                let within = if sweep > 180.0 { past_start.max(before_end) } else { past_start.min(before_end) };
                self.blend(x, y, color, coverage(across.min(within)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 20;

    fn drawn(draw: impl Fn(&mut Canvas)) -> Vec<Rgb> {
        let mut pixels = vec![0; SIZE * SIZE];
        draw(&mut Canvas::new(&mut pixels, SIZE, SIZE));
        pixels
    }

    #[test]
    fn a_capsule_fills_its_line_and_rounds_its_ends() {
        let pixels = drawn(|c| c.fill_capsule((5.0, 10.0), (15.0, 10.0), 3.0, 0xff_ff_ff));
        assert_eq!(pixels[10 * SIZE + 10], 0xff_ff_ff);
        assert_eq!(pixels[10 * SIZE + 3], 0xff_ff_ff, "past its start, by its radius");
        assert_eq!(pixels[7 * SIZE + 2], 0, "its corner is round");
        assert_eq!(pixels[5 * SIZE + 10], 0);
    }

    #[test]
    fn an_arc_stays_between_its_radii_and_its_ends() {
        let pixels = drawn(|c| c.fill_arc((10.0, 10.0), (5.0, 9.0), (0.0, 90.0), 0xff_ff_ff));
        assert_eq!(pixels[15 * SIZE + 15], 0xff_ff_ff, "down right");
        assert_eq!(pixels[10 * SIZE + 10], 0, "hollow");
        for (x, y) in [(4, 4), (15, 4), (4, 15)] {
            assert_eq!(pixels[y * SIZE + x], 0, "not swept");
        }
        assert!(drawn(|c| c.fill_arc((10.0, 10.0), (5.0, 9.0), (0.0, 0.0), 0xff_ff_ff)).iter().all(|&p| p == 0));
    }
}
