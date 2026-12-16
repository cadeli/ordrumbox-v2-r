//! The lane under the grid's rows: its list of settings with the track's
//! name above it, its bars, and the strip under them that sets their
//! height, in the grid's [`Layout`].

use super::{Layout, VOLUME_WIDTH};
use crate::panel::Rect;
use crate::view::LaneGeometry;

/// Height of the lane's list box, per scale unit: the list keeps the foot
/// of the bars, whatever their height.
pub const LANE_LIST_HEIGHT: i32 = 14;
/// Height of the line above the lane's list that names the track shown, per
/// scale unit.
pub(super) const LANE_NAME_HEIGHT: i32 = 12;
/// The gap between the add-track button and the lane, and the height of the
/// strip under the lane that sets its height, per scale unit.
pub(super) const LANE_GAP: i32 = 8;
/// The tallest the lane's bars get by themselves, per scale unit: they take
/// the room the rows leave, up to this, and the rest stays empty under them
/// (a drag of their bottom edge makes them taller, up to [`MAX_LANE_SET`]).
pub const MAX_LANE: i32 = 128;
/// The tallest the lane can be set to, per scale unit.
pub const MAX_LANE_SET: i32 = 960;

/// Height of the lane under the rows at its smallest, per scale unit: its bars
/// stay tall enough to set a value with the mouse, and the track's name and
/// the list box fit left of them.
pub const MIN_LANE: i32 = 62;
const _: () = assert!(MIN_LANE >= LANE_NAME_HEIGHT + LANE_LIST_HEIGHT, "the name and the list fit beside the bars");

impl Layout {
    /// The lane's bars: under the steps, as wide as they are.
    #[must_use]
    pub fn lane_rect(&self) -> Rect {
        Rect::new(self.grid_left, self.lane_top, self.grid_width, self.lane_bottom - self.lane_top)
    }

    /// The strip under the lane's bars, which a drag takes to set their
    /// height: in the gap under the grid when they reach its bottom.
    #[must_use]
    pub fn lane_edge_rect(&self) -> Rect {
        let gap = (LANE_GAP - 1) * self.scale;
        Rect::new(self.grid_left, self.lane_bottom, self.grid_width, gap)
    }

    /// The list that picks the lane's setting, left of the bars: as wide as
    /// the add-track button, at their foot.
    #[must_use]
    pub fn lane_list_rect(&self) -> Rect {
        let h = LANE_LIST_HEIGHT * self.scale;
        Rect::new(self.left, self.lane_bottom - h, self.list_width(), h)
    }

    /// The line that names the track the lane shows, just above its list.
    #[must_use]
    pub fn lane_name_rect(&self) -> Rect {
        let list = self.lane_list_rect();
        let h = LANE_NAME_HEIGHT * self.scale;
        Rect::new(self.left, list.y - h, self.list_width(), h)
    }

    /// The width of the lane's list and track name: the add-track button's.
    fn list_width(&self) -> i32 {
        self.volume_x + VOLUME_WIDTH * self.scale - self.left
    }

    /// The lane's geometry: a bar per step of a track of `steps_per_beat` steps per beat.
    pub(crate) fn lane_geometry(&self, steps_per_beat: i32) -> LaneGeometry {
        let steps_per_beat = steps_per_beat.max(1);
        LaneGeometry::new(
            self.lane_rect(),
            self.lane_edge_rect(),
            i64::from(self.start_beat) * i64::from(steps_per_beat),
            i64::from(self.beats) * i64::from(steps_per_beat),
            self.beat_width() / f64::from(steps_per_beat),
            steps_per_beat,
            self.scale,
        )
    }
}
