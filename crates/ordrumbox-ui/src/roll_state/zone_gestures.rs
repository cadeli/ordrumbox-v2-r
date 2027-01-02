//! The gestures on a zone of the piano roll: drawn from a cell, moved with
//! its notes, resized by an edge.

use ordrumbox_core::Pattern;
use ordrumbox_logic::roll_block::{RollShift, RollZone};

use super::RollCell;
use crate::gesture::is_drag_start;
use crate::piano_roll::row_key;
use crate::zone_grips::Grip;

/// A press on a cell of the piano roll that may become a zone: with Shift,
/// or on an empty cell (let go without a drag, that adds a note).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RollZoneDrag {
    /// The cell pressed: a corner of the zone.
    anchor: RollCell,
    /// Where the pointer was pressed, px.
    press: (i32, i32),
    /// The pointer has really moved: this is no longer a Shift+click.
    is_started: bool,
    /// An empty cell was pressed: let go without a drag, it adds a note.
    adds_note: bool,
    /// What it was pressed on; another edit cancels the drag.
    revision: u64,
}

impl RollZoneDrag {
    /// A press on the cell `anchor`, `press` in pixels, on the library at
    /// `revision`; `adds_note`: let go without a drag, it adds a note there.
    pub(crate) fn new(anchor: RollCell, press: (i32, i32), adds_note: bool, revision: u64) -> Self {
        Self { anchor, press, is_started: false, adds_note, revision }
    }

    /// The library, at `revision` now, was edited since the press.
    pub(crate) fn is_stale(&self, revision: u64) -> bool {
        self.revision != revision
    }

    /// The pointer is at `(x, y)`; whether the press is a drag by now.
    pub(crate) fn follow(&mut self, x: i32, y: i32) -> bool {
        self.is_started |= is_drag_start(self.press, x, y);
        self.is_started
    }

    /// The zone drawn to the cell `head`, on track `t` of `pattern`.
    pub(crate) fn zone_to(&self, pattern: &Pattern, t: usize, head: RollCell) -> Option<RollZone> {
        zone_between(pattern, t, self.anchor, head)
    }

    /// The cell that gets a note when the press ends here, if one does.
    pub(crate) fn clicked_cell(&self) -> Option<RollCell> {
        (self.adds_note && !self.is_started).then_some(self.anchor)
    }
}

/// The zone of track `t` of `pattern` between two cells.
pub(crate) fn zone_between(pattern: &Pattern, t: usize, anchor: RollCell, head: RollCell) -> Option<RollZone> {
    RollZone::between(pattern, t, (anchor.0, row_key(anchor.1)), (head.0, row_key(head.1)))
}

/// An edge of the roll's zone, held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RollZoneResize {
    grip: Grip,
    /// The zone when pressed.
    zone: RollZone,
    revision: u64,
}

impl RollZoneResize {
    /// A press on the edge `grip` of `zone`, on the library at `revision`.
    pub(crate) fn new(grip: Grip, zone: RollZone, revision: u64) -> Self {
        Self { grip, zone, revision }
    }

    /// The edge held.
    pub(crate) fn grip(&self) -> Grip {
        self.grip
    }

    /// The track of the zone.
    pub(crate) fn track(&self) -> usize {
        self.zone.track()
    }

    /// The library, at `revision` now, was edited since the press.
    pub(crate) fn is_stale(&self, revision: u64) -> bool {
        self.revision != revision
    }

    /// The zone with the edge held brought to `cell`, on a track of `steps_per_beat` steps per beat.
    pub(crate) fn zone_to(&self, (step, row): RollCell, steps_per_beat: i32) -> RollZone {
        self.grip.edge().map_or(self.zone, |edge| self.zone.with_edge(edge, step, row_key(row), steps_per_beat))
    }
}

/// A press on a note inside the roll's zone, or on its move icon, which may drag the zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RollZoneMove {
    /// The zone when pressed.
    zone: RollZone,
    /// The cell pressed.
    anchor: RollCell,
    press: (i32, i32),
    /// The pointer has really moved.
    is_started: bool,
    /// How far it moved.
    shift: RollShift,
    revision: u64,
}

impl RollZoneMove {
    /// A press on `zone` at the cell `anchor`, `press` in pixels, on the
    /// library at `revision`: not a drag yet.
    pub(crate) fn new(zone: RollZone, anchor: RollCell, press: (i32, i32), revision: u64) -> Self {
        Self { zone, anchor, press, is_started: false, shift: RollShift::default(), revision }
    }

    /// The zone as it was when pressed.
    pub(crate) fn zone(&self) -> RollZone {
        self.zone
    }

    /// How far the zone was moved.
    pub(crate) fn shift(&self) -> RollShift {
        self.shift
    }

    /// The pointer has really moved: the press is no click.
    pub(crate) fn is_started(&self) -> bool {
        self.is_started
    }

    /// The library, at `revision` now, was edited since the press.
    pub(crate) fn is_stale(&self, revision: u64) -> bool {
        self.revision != revision
    }

    /// The pointer is at `(x, y)`; whether the press is a drag by now.
    pub(crate) fn follow(&mut self, x: i32, y: i32) -> bool {
        self.is_started |= is_drag_start(self.press, x, y);
        self.is_started
    }

    /// The pointer is over the cell `(step, row)`: the zone that far from
    /// where it was, on a track of `steps_per_beat` steps per beat.
    pub(crate) fn move_to(&mut self, (step, row): RollCell, steps_per_beat: i32) -> RollZone {
        let (anchor_step, anchor_row) = self.anchor;
        self.shift = RollShift { steps: step - anchor_step, keys: row_key(row) - row_key(anchor_row) };
        self.zone.moved(self.shift, steps_per_beat)
    }
}
