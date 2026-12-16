//! An end of something that has two: a scroll bar's thumb, a loop, a list
//! (Home, End).

/// An end of a thumb, of a loop or of a list (Home, End).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

impl Edge {
    /// The index of this end of a list of `count` items (0 for none).
    #[must_use]
    pub const fn index_in(self, count: usize) -> usize {
        match self {
            Self::Start => 0,
            Self::End => count.saturating_sub(1),
        }
    }

    /// The span `(start, end)` with this end of it moved to `line`, and the
    /// end then held: an end dragged past the other becomes the other.
    #[must_use]
    pub fn moved_to(self, (start, end): (u32, u32), line: u32) -> (u32, u32, Edge) {
        match self {
            Edge::Start if line > end => (end, line, Edge::End),
            Edge::Start => (line, end, Edge::Start),
            Edge::End if line < start => (line, start, Edge::Start),
            Edge::End => (start, line, Edge::End),
        }
    }
}
