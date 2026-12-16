//! The rules of a pointer gesture, the same over every view: when a second
//! press makes a double-click, and when a press that moves becomes a drag.

use std::time::{Duration, Instant};

/// The longest time between the two presses of a double-click.
pub const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// Movement before a press becomes a drag, px.
pub const DRAG_START_PX: i32 = 3;

/// The last press on a thing of type `T` (a control, a note, a clip…) and
/// when it was: what tells a double-click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastClick<T> {
    last: Option<(T, Instant)>,
}

impl<T> Default for LastClick<T> {
    fn default() -> Self {
        Self { last: None }
    }
}

impl<T: PartialEq + Copy> LastClick<T> {
    /// A press on `what` at `now`: whether it is the second of a
    /// double-click, the same thing pressed less than [`DOUBLE_CLICK`]
    /// before. A double-click is forgotten, so that a third press starts again.
    pub fn is_double(&mut self, what: T, now: Instant) -> bool {
        let is_double =
            self.last.is_some_and(|(last, at)| last == what && now.saturating_duration_since(at) < DOUBLE_CLICK);
        self.last = if is_double { None } else { Some((what, now)) };
        is_double
    }

    /// No press to pair with the next: it cannot be the second of a double-click.
    pub fn forget(&mut self) {
        self.last = None;
    }

    /// The last press made too long ago to pair with the next.
    #[cfg(test)]
    pub fn expire(&mut self) {
        self.last = self.last.and_then(|(what, at)| Some((what, at.checked_sub(DOUBLE_CLICK)?)));
    }
}

/// Whether the mouse at (`x`, `y`) is far enough from `press` for the press to
/// become a drag.
#[must_use]
pub fn is_drag_start(press: (i32, i32), x: i32, y: i32) -> bool {
    is_drag_start_along(press.0, x) || is_drag_start_along(press.1, y)
}

/// Whether the mouse at `at` along one axis is far enough from `press` on it
/// for the press to become a drag (a loop's marks, dragged across).
#[must_use]
pub fn is_drag_start_along(press: i32, at: i32) -> bool {
    (at - press).abs() >= DRAG_START_PX
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_press_on_the_same_thing_soon_after_is_a_double_click() {
        let now = Instant::now();
        let mut last = LastClick::default();
        assert!(!last.is_double(1, now));
        assert!(!last.is_double(2, now), "another thing");
        assert!(last.is_double(2, now + DOUBLE_CLICK / 2));
        assert!(!last.is_double(2, now + DOUBLE_CLICK / 2), "a third press starts again");
        assert!(!last.is_double(2, now + 2 * DOUBLE_CLICK), "too late");
        last.forget();
        assert!(!last.is_double(2, now + 2 * DOUBLE_CLICK));
    }

    #[test]
    fn a_press_becomes_a_drag_past_the_threshold_on_either_axis() {
        assert!(!is_drag_start((10, 10), 12, 8));
        assert!(is_drag_start((10, 10), 13, 10) && is_drag_start((10, 10), 10, 7));
        assert!(!is_drag_start_along(5, 7) && is_drag_start_along(5, 2));
    }
}
