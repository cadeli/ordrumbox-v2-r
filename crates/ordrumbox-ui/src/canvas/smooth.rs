//! Shapes with a smoothed edge: thick lines with round ends, and arcs.

use super::{Canvas, Rgb};

/// How much of a pixel a shape covers (0–255), its edge `inside` pixels past the pixel's centre.
fn coverage(inside: f64) -> u8 {
    ((inside + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8
}

/// How much a squared distance is kept from a limit to be passed by
/// unmeasured: far more than the rounding of a root.
const MARGIN: f64 = 1e-9;

/// The length of `(x, y)`: a few hundred pixels at most, so the plain root
/// does, in less time than `hypot`, which guards against overflow.
fn length(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// How far an arc goes from its centre, across then down: its two ends, and
/// the outermost points it passes.
fn arc_bounds((inner, outer): (f64, f64), (start, sweep): (f64, f64)) -> ((f64, f64), (f64, f64)) {
    let ends = [start, start + sweep].into_iter().flat_map(|angle| [(angle, inner), (angle, outer)]);
    let first_quarter = (start / 90.0).ceil() as i32;
    let passed = (first_quarter..first_quarter + 4).map(|quarter| f64::from(quarter) * 90.0);
    let points = ends.chain(passed.filter(|&angle| angle <= start + sweep).map(|angle| (angle, outer)));
    points.fold(((f64::MAX, f64::MIN), (f64::MAX, f64::MIN)), |(across, down), (angle, radius)| {
        let (sin, cos) = angle.to_radians().sin_cos();
        let grown = |(low, high): (f64, f64), at: f64| (low.min(at), high.max(at));
        (grown(across, radius * cos), grown(down, radius * sin))
    })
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
    pub fn fill_arc(&mut self, center: (f64, f64), radii: (f64, f64), angles: (f64, f64), color: Rgb) {
        self.shade_arc(center, radii, angles, (color, u8::MAX));
    }

    /// The arc of [`Self::fill_arc`] at `opacity` (0–255), what is under it showing through.
    pub fn shade_arc(
        &mut self,
        (cx, cy): (f64, f64),
        (inner, outer): (f64, f64),
        (start, sweep): (f64, f64),
        (color, opacity): (Rgb, u8),
    ) {
        if sweep <= 0.0 {
            return;
        }
        // The directions of the two ends: a pixel's distance past each is a
        // cross product, so no angle is computed per pixel.
        let direction = |degrees: f64| degrees.to_radians().sin_cos();
        let ((start_y, start_x), (end_y, end_x)) = (direction(start), direction(start + sweep));
        // Whole pixels around the arc: rounding outwards is meant.
        let ((left, right), (top, bottom)) = arc_bounds((inner, outer), (start, sweep));
        // Squared distances surely inside the hole or past the rim, where no
        // pixel is reached: passed by without a root (a hair inside, so that
        // a pixel on the limit is measured as it was).
        let hole_2 = if inner > 0.5 { (inner - 0.5).powi(2) * (1.0 - MARGIN) } else { 0.0 };
        let rim_2 = (outer + 0.5).powi(2) * (1.0 + MARGIN);
        for y in (cy + top).floor() as i32 - 1..=(cy + bottom).ceil() as i32 + 1 {
            for x in (cx + left).floor() as i32 - 1..=(cx + right).ceil() as i32 + 1 {
                let (px, py) = (f64::from(x) + 0.5 - cx, f64::from(y) + 0.5 - cy);
                let distance_2 = px * px + py * py;
                if distance_2 < hole_2 || distance_2 > rim_2 {
                    continue;
                }
                let distance = length(px, py);
                let across = (outer - distance).min(distance - inner);
                if across <= -0.5 {
                    continue;
                }
                let (past_start, before_end) = (start_x * py - start_y * px, px * end_y - py * end_x);
                // Over half a turn, being on the right side of one end is enough.
                let within = if sweep >= 360.0 {
                    f64::MAX
                } else if sweep > 180.0 {
                    past_start.max(before_end)
                } else {
                    past_start.min(before_end)
                };
                let covered = u16::from(coverage(across.min(within))) * u16::from(opacity) / u16::from(u8::MAX);
                self.blend(x, y, color, covered as u8);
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

    #[test]
    fn a_whole_turn_has_no_seam() {
        let pixels = drawn(|canvas| canvas.fill_arc((10.0, 10.0), (4.0, 8.0), (0.0, 360.0), 0x00FF_FFFF));
        for (x, y) in [(3, 9), (3, 10), (16, 9), (16, 10), (9, 3), (10, 16)] {
            assert_eq!(pixels[y * SIZE + x], 0x00FF_FFFF, "{x}, {y}");
        }
    }

    #[test]
    fn a_sliver_of_an_arc_is_on_its_own_side_only() {
        let pixels = drawn(|canvas| canvas.fill_arc((10.0, 10.0), (4.0, 8.0), (135.0, 0.01), 0x00FF_FFFF));
        let is_drawn = |x: usize, y: usize| pixels[y * SIZE + x] != 0;
        assert!((0..SIZE).any(|x| (10..SIZE).any(|y| is_drawn(x, y))), "at the bottom left");
        assert!((11..SIZE).all(|x| (0..9).all(|y| !is_drawn(x, y))), "nothing opposite");
    }
}
