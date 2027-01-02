//! The gestures on one note of the piano roll: the note dragged in time and
//! in pitch, and its right edge dragged, which draws it out.

use ordrumbox_core::midi_keys::ROLL_KEY_COUNT;
use ordrumbox_core::note::MIN_EDIT_LENGTH_STEPS;

use super::RollCell;
use crate::note_drag::NoteMove;

/// The steps a drag changes a length by: a quarter of a step.
const LENGTH_SNAP_STEPS: f64 = 0.25;

/// A note being pressed in the piano roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RollDrag {
    track: usize,
    note: usize,
    motion: NoteMove,
    /// The library as the drag left it: an edit from elsewhere may have moved the note.
    revision: u64,
}

impl RollDrag {
    /// A press on `note` (track, index), on the library at `revision`: a click until it moves.
    pub(crate) fn new((track, note): (usize, usize), motion: NoteMove, revision: u64) -> Self {
        Self { track, note, motion, revision }
    }

    /// The note pressed: track, index.
    pub(crate) fn note(&self) -> (usize, usize) {
        (self.track, self.note)
    }

    /// The library, at `revision` now, was edited from elsewhere since.
    pub(crate) fn is_stale(&self, revision: u64) -> bool {
        self.revision != revision
    }

    /// The note has left its cell: the press is no click.
    pub(crate) fn has_moved(&self) -> bool {
        self.motion.has_moved()
    }

    /// The cell the note goes to with the pointer at `pointer`, in a pattern of `step_count` steps.
    pub(crate) fn follow(&mut self, pointer: (i32, i32), step_count: i64) -> RollCell {
        self.motion.target(pointer, (step_count, ROLL_KEY_COUNT))
    }

    /// The same drag, after its own edit left the library at `revision`.
    pub(crate) fn at_revision(self, revision: u64) -> Self {
        Self { revision, ..self }
    }
}

/// The right edge of a note, pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RollLengthDrag {
    track: usize,
    note: usize,
    /// Where the press was.
    x: i32,
    /// The note's length at the press, in steps.
    start_steps: f64,
    /// The width of a step, px.
    cell: i32,
    /// The library as the drag left it: an edit from elsewhere may have moved the note.
    revision: u64,
}

impl RollLengthDrag {
    /// A press at `x` on the edge of `note` (track, index), `start_steps`
    /// long, a step being `cell` px wide, on the library at `revision`.
    pub(crate) fn new((track, note): (usize, usize), start_steps: f64, x: i32, cell: i32, revision: u64) -> Self {
        Self { track, note, x, start_steps, cell, revision }
    }

    /// The note pressed: track, index.
    pub(crate) fn note(&self) -> (usize, usize) {
        (self.track, self.note)
    }

    /// The library, at `revision` now, was edited from elsewhere since.
    pub(crate) fn is_stale(&self, revision: u64) -> bool {
        self.revision != revision
    }

    /// The note's length, in steps, with the pointer at `x`: on the quarters
    /// of a step, `room_steps` at most.
    pub(crate) fn length_at(&self, x: i32, room_steps: f64) -> f64 {
        let dragged = f64::from(x - self.x) / f64::from(self.cell.max(1));
        // Less than a quarter step dragged: the length pressed, as it was (a
        // note off the quarters, or shorter than the slider's least, included).
        if (dragged / LENGTH_SNAP_STEPS).round() == 0.0 {
            return self.start_steps;
        }
        let snapped = ((self.start_steps + dragged) / LENGTH_SNAP_STEPS).round() * LENGTH_SNAP_STEPS;
        snapped.clamp(MIN_EDIT_LENGTH_STEPS, room_steps.max(MIN_EDIT_LENGTH_STEPS))
    }

    /// The same drag, after its own edit left the library at `revision`.
    pub(crate) fn at_revision(self, revision: u64) -> Self {
        Self { revision, ..self }
    }
}
