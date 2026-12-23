//! The pattern as a held drag would leave it, drawn instead of the pattern
//! until the mouse is let go: the notes of a selected zone, the note
//! dragged on the grid or the chord of the wheel follow the pointer. Nothing is edited.

use ordrumbox_core::Pattern;
use ordrumbox_logic::block::{self, Block};
use ordrumbox_logic::roll_block::{self, RollBlock};

use super::Session;
use crate::piano_roll::ROLL_KEYS;

/// The pattern to draw during a drag.
#[derive(Debug)]
pub(super) struct DragPreview {
    pub(super) pattern: Pattern,
    /// The note dragged, where it is in that pattern, as (track, note).
    pub(super) selected: Option<(usize, usize)>,
}

impl Session {
    /// What the drag held on the grid or the piano roll shows; `None` when
    /// none moves or brings a note.
    pub(super) fn drag_preview(&self) -> Option<DragPreview> {
        self.grid_zone_preview()
            .or_else(|| self.grid_note_preview())
            .or_else(|| self.roll_zone_preview())
            .or_else(|| self.chord_preview())
    }

    fn grid_zone_preview(&self) -> Option<DragPreview> {
        let (zone, delta) = self.grid_zone_moving()?;
        let mut pattern = self.pattern()?.clone();
        if Block::copy(&pattern, &zone).note_count() == 0 {
            return None;
        }
        block::move_zone(&mut pattern, &zone, delta);
        Some(DragPreview { pattern, selected: None })
    }

    fn grid_note_preview(&self) -> Option<DragPreview> {
        let (from, n, to) = self.grid_note_moving()?;
        let mut pattern = self.pattern()?.clone();
        let moved = block::move_note(&mut pattern, (from.track, n), to).ok()?;
        Some(DragPreview { pattern, selected: Some((to.track, moved)) })
    }

    fn roll_zone_preview(&self) -> Option<DragPreview> {
        let (zone, delta) = self.roll_zone_moving()?;
        let mut pattern = self.pattern()?.clone();
        if RollBlock::copy(&pattern, &zone).note_count() == 0 {
            return None;
        }
        roll_block::move_roll_zone(&mut pattern, &zone, delta, ROLL_KEYS);
        Some(DragPreview { pattern, selected: None })
    }
}

#[cfg(test)]
#[path = "session_drag_preview/tests.rs"]
mod tests;
