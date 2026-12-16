//! The part of a sample a voice reads and the loop inside it, resolved from
//! the points a kit sets: the one rule the voice plays by and the waveform's
//! picture draws by.

/// Where reading starts and ends in a sample, and the loop inside, in one
/// unit (frames, milliseconds).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub start: f64,
    pub end: f64,
    pub loop_start: f64,
    pub loop_end: f64,
}

/// The points a kit sets on a sample, in one unit: `None` is the sample's
/// end, or the region's own edge for the loop.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Points {
    pub start: f64,
    pub end: Option<f64>,
    pub loop_start: Option<f64>,
    pub loop_end: Option<f64>,
}

/// How finely a region is read: the shortest region or loop, and how a
/// point is rounded down (a start) or up (an end) to what can be read.
#[derive(Debug, Clone, Copy)]
pub struct Grid {
    gap: f64,
    down: fn(f64) -> f64,
    up: fn(f64) -> f64,
}

impl Grid {
    /// Whole frames, one at least: as a voice reads.
    pub const FRAMES: Self = Self { gap: 1.0, down: f64::floor, up: f64::ceil };
    /// Any point, a region as short as nothing: as a picture shows.
    pub const EXACT: Self = Self { gap: 0.0, down: exact, up: exact };
}

/// `x` as it is.
const fn exact(x: f64) -> f64 {
    x
}

impl Region {
    /// The region of `points` in a sample `length` long: inside the sample,
    /// the end after the start, the loop inside the region, each at least
    /// the grid's gap long.
    #[must_use]
    pub fn resolve(points: Points, length: f64, grid: Grid) -> Self {
        let start = (grid.down)(points.start.max(0.0).min(length - grid.gap));
        let end = points.end.map_or(length, |end| (grid.up)(end.min(length))).max(start + grid.gap);
        let loop_start = points.loop_start.map_or(start, |at| (grid.down)(at).clamp(start, end - grid.gap));
        let loop_end = points.loop_end.map_or(end, |at| (grid.up)(at).clamp(loop_start + grid.gap, end));
        Self { start, end, loop_start, loop_end }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_out_of_order_are_kept_inside_the_region() {
        let points = Points { start: 80.0, end: Some(20.0), loop_start: Some(-5.0), loop_end: Some(500.0) };
        let exact = Region::resolve(points, 100.0, Grid::EXACT);
        assert_eq!(exact, Region { start: 80.0, end: 80.0, loop_start: 80.0, loop_end: 80.0 });
        let frames = Region::resolve(points, 100.0, Grid::FRAMES);
        assert_eq!(frames, Region { start: 80.0, end: 81.0, loop_start: 80.0, loop_end: 81.0 });
    }

    #[test]
    fn unset_points_are_the_sample_and_the_region() {
        let region = Region::resolve(Points { start: 10.4, ..Points::default() }, 100.0, Grid::FRAMES);
        assert_eq!(region, Region { start: 10.0, end: 100.0, loop_start: 10.0, loop_end: 100.0 });
    }
}
