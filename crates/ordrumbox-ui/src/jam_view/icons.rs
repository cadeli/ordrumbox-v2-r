//! The drawing on each pad: what its move does to the pattern, in thick lines.

use ordrumbox_core::Trigger;

use crate::canvas::Canvas;
use crate::theme::Rgb;

/// Half the thickness of a line, in the icon's half width.
const LINE: f64 = 0.09;

/// A drawing round `center`, `size` pixels from it to its edges.
struct Pen<'a, 'b> {
    canvas: &'a mut Canvas<'b>,
    center: (f64, f64),
    size: f64,
    color: Rgb,
}

impl Pen<'_, '_> {
    fn at(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (self.center.0 + x * self.size, self.center.1 + y * self.size)
    }

    /// Lines through `points`, from -1 to 1 across and down.
    fn path(&mut self, points: &[(f64, f64)]) {
        for pair in points.windows(2) {
            let (from, to) = (self.at(pair[0]), self.at(pair[1]));
            self.canvas.fill_capsule(from, to, LINE * self.size, self.color);
        }
    }

    /// Upright bars, `(x, top, bottom)` each.
    fn bars(&mut self, bars: &[(f64, f64, f64)]) {
        for &(x, top, bottom) in bars {
            self.path(&[(x, top), (x, bottom)]);
        }
    }

    /// An arc of `radius` round the middle, `sweep` degrees from `start`.
    fn arc(&mut self, radius: f64, start: f64, sweep: f64) {
        let radii = ((radius - LINE) * self.size, (radius + LINE) * self.size);
        self.canvas.fill_arc(self.center, radii, (start, sweep), self.color);
    }
}

/// The points of a curve from the bottom left to the top right.
fn rise() -> Vec<(f64, f64)> {
    let along = (0..=16).map(|i| f64::from(i) / 8.0 - 1.0);
    along.map(|x| (x, -0.6 * (x * 1.4).sin() / 1.4f64.sin())).collect()
}

/// Draw the icon of `trigger` round `center`, `size` pixels from it to its edges.
pub fn draw(canvas: &mut Canvas, trigger: Trigger, center: (f64, f64), size: f64, color: Rgb) {
    let mut pen = Pen { canvas, center, size, color };
    match trigger {
        Trigger::Fill => {
            pen.bars(&[(-0.8, 0.4, 0.6), (-0.4, 0.1, 0.6), (0.0, -0.2, 0.6), (0.4, -0.45, 0.6), (0.8, -0.7, 0.6)]);
        }
        Trigger::Drop => {
            pen.path(&[(0.0, -0.8), (0.0, 0.7)]);
            pen.path(&[(-0.5, 0.2), (0.0, 0.7), (0.5, 0.2)]);
        }
        Trigger::Sweep => pen.path(&rise()),
        Trigger::Echo => pen.bars(&[(-0.75, -0.7, 0.7), (-0.25, -0.45, 0.45), (0.25, -0.25, 0.25), (0.7, -0.1, 0.1)]),
        Trigger::Swap => {
            pen.path(&[(-0.8, -0.3), (0.8, -0.3), (0.4, -0.7)]);
            pen.path(&[(0.8, 0.3), (-0.8, 0.3), (-0.4, 0.7)]);
        }
        Trigger::Repeat => {
            pen.arc(0.65, 0.0, 300.0);
            pen.path(&[(0.65, -0.8), (0.65, -0.3), (0.15, -0.3)]);
        }
        Trigger::Half => {
            pen.arc(0.7, 90.0, 180.0);
            pen.path(&[(0.0, -0.7), (0.0, 0.7)]);
        }
        Trigger::Octave => {
            pen.path(&[(-0.8, 0.6), (-0.3, 0.6), (-0.3, 0.1), (0.25, 0.1), (0.25, -0.4), (0.8, -0.4), (0.8, -0.7)]);
        }
        Trigger::Double => {
            pen.path(&[(-0.7, -0.6), (-0.1, 0.0), (-0.7, 0.6)]);
            pen.path(&[(0.1, -0.6), (0.7, 0.0), (0.1, 0.6)]);
        }
        Trigger::Shuffle => {
            pen.path(&[(-0.8, -0.5), (-0.4, -0.5), (0.4, 0.5), (0.8, 0.5)]);
            pen.path(&[(-0.8, 0.5), (-0.4, 0.5), (0.4, -0.5), (0.8, -0.5)]);
            pen.path(&[(0.55, -0.75), (0.8, -0.5), (0.55, -0.25)]);
            pen.path(&[(0.55, 0.25), (0.8, 0.5), (0.55, 0.75)]);
        }
        Trigger::Reverse => {
            pen.path(&[(-0.1, -0.6), (-0.7, 0.0), (-0.1, 0.6)]);
            pen.path(&[(0.7, -0.6), (0.1, 0.0), (0.7, 0.6)]);
        }
        Trigger::Percs => {
            pen.path(&[(-0.85, 0.6), (0.85, 0.6)]);
            pen.bars(&[(-0.5, -0.3, 0.6), (0.0, -0.7, 0.6), (0.5, -0.1, 0.6)]);
        }
        Trigger::Gate => pen.path(&[
            (-0.8, 0.6),
            (-0.8, -0.6),
            (-0.3, -0.6),
            (-0.3, 0.6),
            (0.2, 0.6),
            (0.2, -0.6),
            (0.7, -0.6),
            (0.7, 0.6),
        ]),
    }
}
