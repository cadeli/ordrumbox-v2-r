//! A rectangle of the window and the geometry the views ask of it: its edges,
//! its centre, a smaller one inside, and where a line of text sits in it.

use crate::font;
use crate::scale::Scale;

/// A rectangle of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    #[must_use]
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }

    /// The x just past its right edge.
    #[must_use]
    pub const fn right(self) -> i32 {
        self.x + self.w
    }

    /// The y just below its bottom edge.
    #[must_use]
    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }

    /// Its centre, exactly.
    #[must_use]
    pub fn exact_center(self) -> (f64, f64) {
        (f64::from(self.x) + f64::from(self.w) / 2.0, f64::from(self.y) + f64::from(self.h) / 2.0)
    }

    /// Its centre, rounded towards the top left.
    #[must_use]
    pub const fn center(self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    /// Whether `inner` lies wholly inside it (edges included).
    #[must_use]
    pub const fn contains_rect(self, inner: Self) -> bool {
        inner.x >= self.x && inner.y >= self.y && inner.right() <= self.right() && inner.bottom() <= self.bottom()
    }

    /// Whether it and `other` share at least one pixel.
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }

    /// The same rectangle, `dx` to the right and `dy` down.
    #[must_use]
    pub const fn moved(self, dx: i32, dy: i32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    /// The same rectangle shrunk by `t` on every side.
    #[must_use]
    pub const fn inset(self, t: i32) -> Self {
        Self::new(self.x + t, self.y + t, self.w - 2 * t, self.h - 2 * t)
    }

    /// The top of a line of text centred in it, in the font at `scale`.
    #[must_use]
    pub fn text_top(self, scale: Scale) -> i32 {
        self.y + (self.h - font::SIZE * scale) / 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_and_the_centre_are_where_the_fields_say() {
        let r = Rect::new(10, 20, 30, 40);
        assert_eq!((r.right(), r.bottom(), r.center()), (40, 60, (25, 40)));
        assert!(r.contains(10, 20) && r.contains(39, 59) && !r.contains(40, 59) && !r.contains(39, 60));
        assert_eq!(r.inset(2), Rect::new(12, 22, 26, 36));
    }

    #[test]
    fn inclusion_takes_the_edges_and_overlap_needs_a_pixel() {
        let r = Rect::new(0, 0, 10, 10);
        assert!(r.contains_rect(r) && r.contains_rect(r.inset(1)) && !r.contains_rect(r.moved(1, 0)));
        assert!(r.overlaps(r.moved(9, 9)) && !r.overlaps(r.moved(10, 0)) && !r.overlaps(r.moved(0, 10)));
    }

    #[test]
    fn a_line_of_text_is_centred_on_the_font_cell() {
        assert_eq!(Rect::new(0, 10, 50, 20).text_top(Scale::ONE), 16);
        assert_eq!(Rect::new(0, 10, 50, 20).text_top(Scale::whole(2)), 12);
    }
}
