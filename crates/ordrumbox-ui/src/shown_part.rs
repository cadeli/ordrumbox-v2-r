//! The part of the UI a window smaller than its layout shows: the header and
//! the footer stay in their place, the middle scrolls between them. What
//! opens over the UI (a menu, a list, a dialog, a tooltip) is placed in the
//! window, beside what it is for as the window shows it.

use crate::panel::Rect;

/// The bands of the UI that stay in the window as the middle scrolls, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bands {
    /// The menu bar and the header, at the top.
    pub head: i32,
    /// The live bar and the info line, at the bottom.
    pub foot: i32,
}

/// Which band of the UI a point is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Head,
    Middle,
    Foot,
}

/// Where each pixel of the UI is in the window. The default: a window that
/// shows it all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShownPart {
    /// The window's part that shows the UI: less its scrollbars.
    pub(crate) view: (i32, i32),
    /// The UI's size.
    pub(crate) content: (i32, i32),
    /// The UI's pixel at the view's left edge, and how far the middle is scrolled.
    pub(crate) offset: (i32, i32),
    pub(crate) bands: Bands,
}

impl ShownPart {
    /// The band the window's row `y` shows.
    #[must_use]
    pub const fn zone_at(&self, y: i32) -> Zone {
        if y < self.bands.head {
            Zone::Head
        } else if self.bands.foot > 0 && y >= self.view.1 - self.bands.foot {
            Zone::Foot
        } else {
            Zone::Middle
        }
    }

    /// The band the UI's row `y` is in.
    const fn zone_of(&self, y: i32) -> Zone {
        if y < self.bands.head {
            Zone::Head
        } else if self.bands.foot > 0 && y >= self.content.1 - self.bands.foot {
            Zone::Foot
        } else {
            Zone::Middle
        }
    }

    /// From the window's row to the UI's in `zone`.
    pub(crate) const fn rows_up(&self, zone: Zone) -> i32 {
        match zone {
            Zone::Head => 0,
            Zone::Middle => self.offset.1,
            Zone::Foot => self.content.1 - self.view.1,
        }
    }

    /// The UI's pixel under the window's `(x, y)`, in `zone`: a drag that
    /// leaves the band it started in goes on in it.
    #[must_use]
    pub const fn to_content(self, (x, y): (i32, i32), zone: Zone) -> (i32, i32) {
        (x + self.offset.0, y + self.rows_up(zone))
    }

    /// The window's row that shows the UI's row `y`.
    #[must_use]
    pub const fn row_in_window(&self, y: i32) -> i32 {
        y - self.rows_up(self.zone_of(y))
    }

    /// The window's pixel that shows the UI's `(x, y)`.
    #[must_use]
    pub const fn point_in_window(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (x - self.offset.0, self.row_in_window(y))
    }

    /// Where the window shows the UI's `rect`, or the edge nearest to it when
    /// it is scrolled out of sight.
    #[must_use]
    pub fn rect_in_window(&self, rect: Rect) -> Rect {
        let (x, y) = self.point_in_window((rect.x, rect.y));
        if self.view == self.content {
            return Rect { x, y, ..rect };
        }
        let within = |at: i32, length: i32, room: i32| at.clamp(0, (room - length).max(0));
        Rect { x: within(x, rect.w, self.view.0), y: within(y, rect.h, self.view.1), ..rect }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layout of 900 rows in a window of 600, its middle scrolled by 100.
    const PART: ShownPart =
        ShownPart { view: (800, 600), content: (800, 900), offset: (0, 100), bands: Bands { head: 120, foot: 110 } };

    #[test]
    fn the_header_and_the_footer_stay_as_the_middle_scrolls() {
        for (row, zone, content) in
            [(0, Zone::Head, 0), (119, Zone::Head, 119), (120, Zone::Middle, 220), (490, Zone::Foot, 790)]
        {
            assert_eq!(PART.zone_at(row), zone);
            assert_eq!(PART.to_content((5, row), zone), (5, content));
            assert_eq!(PART.row_in_window(content), row);
        }
    }

    #[test]
    fn what_is_out_of_sight_is_at_the_window_s_edge() {
        let rect = PART.rect_in_window(Rect::new(10, 780, 40, 12));
        assert_eq!((rect.y, rect.h), (588, 12));
        assert_eq!(ShownPart::default().rect_in_window(Rect::new(10, 780, 40, 12)).y, 780, "all of it is shown");
    }
}
