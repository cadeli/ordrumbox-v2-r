//! Which track rows the grid shows when they do not all fit: the first one,
//! as the wheel, the grid's vertical bar and the cursor set it.

/// The rows the grid shows, from `first`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RowWindow {
    first: usize,
    /// The cursor's track at the last follow: the window follows it only
    /// when it moves, so that a scroll away from it stays where it is.
    seen_cursor: Option<usize>,
}

impl RowWindow {
    /// The first row shown (the layout keeps it within the pattern's).
    #[must_use]
    pub const fn first(self) -> usize {
        self.first
    }

    /// The window starts at row `first`, of `total`, `shown` at a time.
    pub fn scroll_to(&mut self, first: usize, shown: usize, total: usize) {
        self.first = first.min(total.saturating_sub(shown));
    }

    /// The window moved by `rows` (below 0: up).
    pub fn scroll_by(&mut self, rows: isize, shown: usize, total: usize) {
        self.scroll_to(self.first.saturating_add_signed(rows), shown, total);
    }

    /// Bring the cursor's row `cursor` in sight when it moved.
    pub fn follow(&mut self, cursor: Option<usize>, shown: usize, total: usize) {
        let moved = cursor != self.seen_cursor;
        self.seen_cursor = cursor;
        let first = match cursor.filter(|_| moved) {
            Some(t) if t < self.first => t,
            Some(t) if t >= self.first + shown => (t + 1).saturating_sub(shown),
            _ => self.first,
        };
        self.scroll_to(first, shown, total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_follows_a_cursor_that_moves_and_lets_a_scroll_stay() {
        let mut rows = RowWindow::default();
        rows.follow(Some(12), 10, 20);
        assert_eq!(rows.first(), 3, "the cursor's row last");
        rows.scroll_by(-5, 10, 20);
        rows.follow(Some(12), 10, 20);
        assert_eq!(rows.first(), 0, "the cursor did not move: the scroll stays");
        rows.scroll_by(99, 10, 20);
        assert_eq!(rows.first(), 10);
        rows.follow(Some(2), 10, 20);
        assert_eq!(rows.first(), 2);
        rows.follow(Some(2), 20, 20);
        assert_eq!(rows.first(), 0, "all fit");
    }
}
