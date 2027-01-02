//! The ruler of the song held by the mouse: a new loop drawn, or an end of
//! the loop moved, on the lines the zoom shows.

use crate::edge::Edge;
use crate::gesture::is_drag_start_along;
use crate::song_view::SongLayout;

/// A press on the ruler, held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopDrag {
    /// A new loop from step `anchor`, pressed at `press_x` on measure
    /// `measure`; `is_started` once the pointer has really moved.
    New { anchor: u32, press_x: i32, measure: u32, is_started: bool },
    /// An end of the loop, moved.
    End(Edge),
}

/// What a drag on the ruler does to the loop, its first step and the one after its last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopEdit {
    /// This loop set, and turned on.
    Set(u32, u32),
    /// The loop put there, on or off as it is.
    Move(u32, u32),
}

impl LoopDrag {
    /// The ruler pressed at `press_x`, on step `anchor` of measure `measure`.
    pub(crate) const fn new(anchor: u32, press_x: i32, measure: u32) -> Self {
        Self::New { anchor, press_x, measure, is_started: false }
    }

    /// The pointer now at `x`, over a song of `step_count` steps shown from
    /// measure `first`, whose loop is `marks`: the edit that makes, if it
    /// changes the loop.
    pub(crate) fn follow(
        &mut self,
        x: i32,
        (layout, first, step_count): (&SongLayout, u32, u32),
        marks: Option<(u32, u32)>,
    ) -> Option<LoopEdit> {
        let snap = layout.snap_steps();
        match self {
            Self::New { anchor, press_x, is_started, .. } => {
                *is_started |= is_drag_start_along(*press_x, x);
                if !*is_started {
                    return None;
                }
                let step = layout.step_at(x, first).min(step_count - 1);
                let (low, high) = ((*anchor).min(step), (*anchor).max(step));
                let region = (low / snap * snap, ((high / snap + 1) * snap).min(step_count));
                (marks != Some(region)).then_some(LoopEdit::Set(region.0, region.1))
            }
            Self::End(edge) => {
                let before = marks?;
                let (start, end, held) = edge.moved_to(before, layout.loop_line_at(x, first, snap, step_count));
                *edge = held;
                (start < end && (start, end) != before).then_some(LoopEdit::Move(start, end))
            }
        }
    }

    /// The measure clicked, when it is let go without a drag.
    pub(crate) const fn clicked_measure(self) -> Option<u32> {
        match self {
            Self::New { measure, is_started: false, .. } => Some(measure),
            _ => None,
        }
    }
}
