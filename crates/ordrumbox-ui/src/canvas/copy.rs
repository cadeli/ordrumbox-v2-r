//! A part of the canvas copied out and back: a layer drawn once and laid
//! again in the frames after it.

use super::{Canvas, Rgb};
use crate::panel::Rect;

impl Canvas<'_> {
    /// The rows of `r` in the canvas, each as a range of its pixels.
    fn rows_of(&self, r: Rect) -> impl Iterator<Item = std::ops::Range<usize>> + use<> {
        // Clamped to the canvas: the casts are of numbers within its size.
        let (width, height) = (self.width(), self.height());
        let (x0, x1) = (r.x.clamp(0, width) as usize, r.right().clamp(0, width) as usize);
        let (y0, y1) = (r.y.clamp(0, height) as usize, r.bottom().clamp(0, height) as usize);
        let stride = self.width;
        (y0..y1).map(move |y| y * stride + x0..y * stride + x1)
    }

    /// The pixels of `r` (what of it is on the canvas), row by row, into `into`.
    pub fn copy_out(&self, r: Rect, into: &mut Vec<Rgb>) {
        into.clear();
        for row in self.rows_of(r) {
            into.extend_from_slice(&self.pixels[row]);
        }
    }

    /// `pixels`, as [`Self::copy_out`] took them from `r`, laid back there.
    pub fn copy_in(&mut self, r: Rect, pixels: &[Rgb]) {
        let mut from = pixels;
        for row in self.rows_of(r) {
            let Some((line, rest)) = from.split_at_checked(row.len()) else { return };
            self.pixels[row].copy_from_slice(line);
            from = rest;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_copied_out_comes_back_where_it_was() {
        let mut pixels: Vec<Rgb> = (0..48).collect();
        let mut canvas = Canvas::new(&mut pixels, 8, 6);
        let r = Rect::new(6, 4, 5, 5);
        let mut kept = Vec::new();
        canvas.copy_out(r, &mut kept);
        assert_eq!(kept, [38, 39, 46, 47], "what of it is on the canvas");
        canvas.clear(0);
        canvas.copy_in(r, &kept);
        assert_eq!(pixels.iter().filter(|&&p| p != 0).count(), 4);
        assert_eq!((pixels[38], pixels[47]), (38, 47));
    }
}
