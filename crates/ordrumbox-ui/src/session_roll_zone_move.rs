//! A zone of the piano roll dragged by one of its notes or by its move icon
//! (its edges resize it): the notes of the
//! zone move together in time and in pitch, replacing what they land on, as
//! one undo step when the mouse is let go. The zone follows the pointer.

use crate::scale::Scale;
use ordrumbox_core::steps::absolute_step;
use ordrumbox_logic::block::step_units;
use ordrumbox_logic::roll_block::{RollBlock, RollShift, RollZone, note_key};

use super::Session;
use super::session_labels::moved_message;
use super::session_song::is_drag_start;
use crate::piano_roll::row_key;
use crate::zone_grips::{self, Grip};
use ordrumbox_core::midi_keys::ROLL_KEY_COUNT;

/// An edge of the roll's zone, held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RollZoneResize {
    pub(super) grip: Grip,
    /// The zone when pressed.
    zone: RollZone,
    revision: u64,
}

/// A press on a note inside the roll's zone, or on its move icon, which may drag the zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RollZoneMove {
    /// The zone when pressed.
    zone: RollZone,
    /// The cell pressed (step, row).
    anchor: (i64, i32),
    press: (i32, i32),
    /// The pointer has really moved.
    started: bool,
    /// How far it moved.
    shift: RollShift,
    revision: u64,
}

impl RollZoneMove {
    /// The zone as it was when pressed.
    pub(super) fn zone(&self) -> RollZone {
        self.zone
    }
}

impl Session {
    /// Whether note `n` of track `t` starts inside `zone`.
    pub(super) fn roll_zone_holds_note(&self, zone: &RollZone, n: usize) -> bool {
        let Some(track) = self.track(zone.track) else { return false };
        let Some(note) = track.notes.get(n) else { return false };
        let units = absolute_step(note.beat, note.step, track.steps_per_beat()) * step_units(track.steps_per_beat);
        zone.holds(units, note_key(note, track))
    }

    /// A press on note `n` of the roll's track at the cell `anchor`: when the
    /// note is inside the zone, a drag moves the zone's notes. Whether it
    /// started one.
    pub(super) fn roll_zone_move_press(&mut self, n: usize, anchor: (i64, i32), press: (i32, i32)) -> bool {
        let Some(zone) = self.roll_zone().filter(|zone| self.roll_zone_holds_note(zone, n)) else { return false };
        let revision = self.editor.revision();
        self.roll.zone_move =
            Some(RollZoneMove { zone, anchor, press, started: false, shift: RollShift::default(), revision });
        true
    }

    /// The grip of the roll's zone at `(x, y)`.
    pub(super) fn roll_grip_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<Grip> {
        let layout = self.roll_layout(size);
        let view = self.roll_view(&layout)?;
        let rect = layout.zone_rect(&view, view.zone.as_ref()?)?;
        zone_grips::grip_at(rect, x, y, size.2)
    }

    /// A press at `(x, y)` on a grip of the zone: its move icon drags its
    /// notes, an edge resizes it. Whether it was on one.
    pub(super) fn roll_grip_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let (Some(grip), Some(zone)) = (self.roll_grip_at(size, x, y), self.roll_zone()) else { return false };
        let revision = self.editor.revision();
        if grip != Grip::Move {
            self.roll.zone_resize = Some(RollZoneResize { grip, zone, revision });
            return true;
        }
        let layout = self.roll_layout(size);
        let Some(anchor) = self.roll_view(&layout).and_then(|v| layout.nearest_cell(&v, x, y)) else { return false };
        self.roll.zone_move =
            Some(RollZoneMove { zone, anchor, press: (x, y), started: false, shift: RollShift::default(), revision });
        true
    }

    /// The mouse moved with an edge of the zone held: that side goes to the
    /// cell under the pointer; whether to redraw.
    pub(super) fn roll_zone_resize_to(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(RollZoneResize { grip, zone, revision }) = self.roll.zone_resize else { return false };
        if revision != self.editor.revision() {
            self.roll.zone_resize = None;
            return false;
        }
        let layout = self.roll_layout(size);
        let Some((step, row)) = self.roll_view(&layout).and_then(|v| layout.nearest_cell(&v, x, y)) else {
            return false;
        };
        let Some(length) = self.track(zone.track).map(|t| step_units(t.steps_per_beat)) else { return false };
        let (start, key) = (step * length, row_key(row));
        let resized = match grip {
            Grip::Left => RollZone { start_units: start.min(zone.end_units - length), ..zone },
            Grip::Right => RollZone { end_units: (start + length).max(zone.start_units + length), ..zone },
            Grip::Top => RollZone { high_key: key.max(zone.low_key), ..zone },
            Grip::Bottom => RollZone { low_key: key.min(zone.high_key), ..zone },
            Grip::Move => zone,
        };
        let changed = self.selection.roll_zone != Some(resized);
        self.selection.roll_zone = Some(resized);
        self.selection.selected = None;
        changed
    }

    /// The mouse moved with the zone pressed: the zone shown that far from
    /// where it was; whether to redraw.
    pub(super) fn roll_zone_move_to(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(mut drag) = self.roll.zone_move else { return false };
        if drag.revision != self.editor.revision() {
            self.roll.zone_move = None;
            return false;
        }
        drag.started |= is_drag_start(drag.press, x, y);
        let layout = self.roll_layout(size);
        let cell = drag.started.then(|| self.roll_view(&layout).and_then(|v| layout.nearest_cell(&v, x, y))).flatten();
        let Some((step, row)) = cell else {
            self.roll.zone_move = Some(drag);
            return false;
        };
        let (anchor_step, anchor_row) = drag.anchor;
        drag.shift = RollShift { steps: step - anchor_step, keys: row_key(row) - row_key(anchor_row) };
        let Some(step_length) = self.track(drag.zone.track).map(|t| step_units(t.steps_per_beat)) else { return false };
        let units = drag.shift.steps * step_length;
        let shown = RollZone {
            start_units: drag.zone.start_units + units,
            end_units: drag.zone.end_units + units,
            low_key: drag.zone.low_key + drag.shift.keys,
            high_key: drag.zone.high_key + drag.shift.keys,
            ..drag.zone
        };
        let changed = self.selection.roll_zone != Some(shown);
        self.selection.roll_zone = Some(shown);
        self.roll.zone_move = Some(drag);
        changed
    }

    /// The zone whose notes are being dragged, and how far.
    pub(super) fn roll_zone_moving(&self) -> Option<(RollZone, RollShift)> {
        let drag = self.roll.zone_move?;
        let moving = drag.started && !drag.shift.is_none() && drag.revision == self.editor.revision();
        moving.then_some((drag.zone, drag.shift))
    }

    /// The press ended: the zone's notes move to where it is shown, or the
    /// zone is as it was when it did not move.
    pub(super) fn roll_zone_move_release(&mut self) {
        let Some(drag) = self.roll.zone_move.take() else { return };
        if !drag.started || drag.revision != self.editor.revision() {
            return;
        }
        let empty = self.pattern().is_none_or(|pattern| RollBlock::copy(pattern, &drag.zone).note_count() == 0);
        if empty {
            return;
        }
        if drag.shift.is_none() {
            self.selection.roll_zone = Some(drag.zone);
            return;
        }
        let keys = row_key(0)..=row_key(ROLL_KEY_COUNT - 1);
        let moved = self.editor.move_roll_zone(self.pattern_index, &drag.zone, drag.shift, keys);
        if moved.placed > 0 || moved.zone.is_some() {
            self.edited();
        }
        self.selection.selected = None;
        self.selection.roll_zone = moved.zone;
        self.message = moved_message(moved.placed, moved.dropped, "past the pattern or the keyboard");
    }
}
