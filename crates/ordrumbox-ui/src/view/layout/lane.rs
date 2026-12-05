//! The lane under the grid's rows: its list of settings with the logo above
//! it, its bars, and the strip that sets its height, in the grid's [`Layout`].

use super::{Layout, VOLUME_WIDTH};
use crate::panel::Rect;
use crate::view::LaneGeometry;

/// Height of the lane's list box, per scale unit: the list keeps the bottom
/// of the grid, whatever the bars' height.
pub const LANE_LIST_HEIGHT: i32 = 14;
/// Height of the logo above the lane's list, per scale unit: `logo2.png` at
/// half its natural size, fitted to the list's width.
pub(super) const LANE_LOGO_HEIGHT: i32 = 32;
/// The gap between the logo and the lane's list, per scale unit.
pub(super) const LANE_LOGO_GAP: i32 = 4;
/// Height of the line above the lane's list that names the track shown, per
/// scale unit.
pub(super) const LANE_NAME_HEIGHT: i32 = 12;
/// The gap between the add-track button and the lane, per scale unit.
pub(super) const LANE_GAP: i32 = 8;
/// The tallest the lane's bars get, per scale unit: they take the room the
/// rows leave, up to this.
pub(super) const MAX_LANE: i32 = 480;
/// The tallest the lane can be set to, per scale unit.
pub const MAX_LANE_SET: i32 = 960;

/// Height of the lane under the rows at its smallest, per scale unit: the
/// logo and the list box left of its bars.
pub const fn lane_height() -> i32 {
    LANE_LOGO_HEIGHT + LANE_LOGO_GAP + LANE_NAME_HEIGHT + LANE_LIST_HEIGHT
}

impl Layout {
    /// The lane's bars: under the steps, as wide as they are.
    #[must_use]
    pub fn lane_rect(&self) -> Rect {
        Rect::new(self.grid_left, self.lane_top, self.grid_width, self.bottom - self.lane_top)
    }

    /// The strip above the lane's bars, which a drag takes to set its height.
    #[must_use]
    pub fn lane_edge_rect(&self) -> Rect {
        let gap = (LANE_GAP - 1) * self.scale;
        Rect::new(self.grid_left, self.lane_top - gap, self.grid_width, gap)
    }

    /// The list that picks the lane's setting, left of the bars: as wide as
    /// the add-track button, and kept at the bottom of the grid whatever the
    /// bars' height.
    #[must_use]
    pub fn lane_list_rect(&self) -> Rect {
        let h = LANE_LIST_HEIGHT * self.scale;
        Rect::new(self.left, self.bottom - h, self.list_width(), h)
    }

    /// The line that names the track the lane shows, just above its list.
    #[must_use]
    pub fn lane_name_rect(&self) -> Rect {
        let list = self.lane_list_rect();
        let h = LANE_NAME_HEIGHT * self.scale;
        Rect::new(self.left, list.y - h, self.list_width(), h)
    }

    /// The logo above the lane's track name, as wide as the list: the lane is never
    /// shorter than the two, so the logo keeps its place whatever the bars' height.
    #[must_use]
    pub fn lane_logo_rect(&self) -> Rect {
        let h = LANE_LOGO_HEIGHT * self.scale;
        Rect::new(self.left, self.lane_name_rect().y - LANE_LOGO_GAP * self.scale - h, self.list_width(), h)
    }

    /// The width of the lane's list and logo: the add-track button's.
    fn list_width(&self) -> i32 {
        self.volume_x + VOLUME_WIDTH * self.scale - self.left
    }

    /// The lane's geometry: a bar per step of a track of `spb` steps per beat.
    pub(crate) fn lane_geometry(&self, spb: i32) -> LaneGeometry {
        let spb = spb.max(1);
        LaneGeometry::new(
            self.lane_rect(),
            self.lane_edge_rect(),
            i64::from(self.start_beat) * i64::from(spb),
            i64::from(self.beats) * i64::from(spb),
            self.beat_width() / f64::from(spb),
            spb,
            self.scale,
        )
    }
}
