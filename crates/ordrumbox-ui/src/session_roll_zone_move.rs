//! A zone of the piano roll dragged by one of its notes or by its move icon
//! (its edges resize it): the notes of the
//! zone move together in time and in pitch, replacing what they land on, as
//! one undo step when the mouse is let go. The zone follows the pointer.

use crate::scale::Scale;
use ordrumbox_core::Track;
use ordrumbox_logic::block::note_units;
use ordrumbox_logic::roll_block::{RollBlock, RollShift, RollZone, note_key};

use super::Session;
use super::session_labels::{ZoneEdit, placed_message};
use crate::piano_roll::ROLL_KEYS;
use crate::roll_state::{RollGesture, RollZoneMove, RollZoneResize};
use crate::zone_grips::{self, Grip};

impl Session {
    /// Whether note `n` of the zone's track starts inside `zone`.
    pub(super) fn roll_zone_holds_note(&self, zone: &RollZone, n: usize) -> bool {
        let Some(track) = self.track(zone.track()) else { return false };
        let Some(note) = track.notes.get(n) else { return false };
        zone.holds(note_units(note, track.steps_per_beat()), note_key(note, track))
    }

    /// A press on note `n` of the roll's track at the cell `anchor`: when the
    /// note is inside the zone, a drag moves the zone's notes. Whether it
    /// started one.
    pub(super) fn roll_zone_move_press(&mut self, n: usize, anchor: (i64, i32), press: (i32, i32)) -> bool {
        let Some(zone) = self.roll_zone().filter(|zone| self.roll_zone_holds_note(zone, n)) else { return false };
        let pressed = RollZoneMove::new(zone, anchor, press, self.editor.revision());
        self.roll.hold(RollGesture::ZoneMove(pressed));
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
            self.roll.hold(RollGesture::ZoneResize(RollZoneResize::new(grip, zone, revision)));
            return true;
        }
        let layout = self.roll_layout(size);
        let Some(anchor) = self.roll_view(&layout).and_then(|v| layout.nearest_cell(&v, x, y)) else { return false };
        self.roll.hold(RollGesture::ZoneMove(RollZoneMove::new(zone, anchor, (x, y), revision)));
        true
    }

    /// The mouse moved with an edge of the zone held: that side goes to the
    /// cell under the pointer; whether to redraw.
    pub(super) fn roll_zone_resize_to(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(RollGesture::ZoneResize(held)) = self.roll.gesture() else { return false };
        if held.is_stale(self.editor.revision()) {
            self.roll.let_go();
            return false;
        }
        let layout = self.roll_layout(size);
        let Some(cell) = self.roll_view(&layout).and_then(|v| layout.nearest_cell(&v, x, y)) else {
            return false;
        };
        let Some(steps_per_beat) = self.track(held.track()).map(Track::steps_per_beat) else { return false };
        let resized = held.zone_to(cell, steps_per_beat);
        let changed = self.selection.roll_zone != Some(resized);
        self.selection.roll_zone = Some(resized);
        self.selection.selected = None;
        changed
    }

    /// The mouse moved with the zone pressed: the zone shown that far from
    /// where it was; whether to redraw.
    pub(super) fn roll_zone_move_to(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(RollGesture::ZoneMove(mut drag)) = self.roll.gesture() else { return false };
        if drag.is_stale(self.editor.revision()) {
            self.roll.let_go();
            return false;
        }
        let is_started = drag.follow(x, y);
        let layout = self.roll_layout(size);
        let cell = is_started.then(|| self.roll_view(&layout).and_then(|v| layout.nearest_cell(&v, x, y))).flatten();
        let Some(cell) = cell else {
            self.roll.hold(RollGesture::ZoneMove(drag));
            return false;
        };
        let Some(steps_per_beat) = self.track(drag.zone().track()).map(Track::steps_per_beat) else {
            return false;
        };
        let shown = drag.move_to(cell, steps_per_beat);
        let changed = self.selection.roll_zone != Some(shown);
        self.selection.roll_zone = Some(shown);
        self.roll.hold(RollGesture::ZoneMove(drag));
        changed
    }

    /// The zone whose notes are being dragged, and how far.
    pub(super) fn roll_zone_moving(&self) -> Option<(RollZone, RollShift)> {
        let Some(RollGesture::ZoneMove(drag)) = self.roll.gesture() else { return None };
        let moving = drag.is_started() && !drag.shift().is_none() && !drag.is_stale(self.editor.revision());
        moving.then_some((drag.zone(), drag.shift()))
    }

    /// The press `drag` ended: the zone's notes move to where it is shown, or the
    /// zone is as it was when it did not move.
    pub(super) fn roll_zone_move_release(&mut self, drag: RollZoneMove) {
        if !drag.is_started() || drag.is_stale(self.editor.revision()) {
            return;
        }
        let empty = self.pattern().is_none_or(|pattern| RollBlock::copy(pattern, &drag.zone()).note_count() == 0);
        if empty {
            return;
        }
        if drag.shift().is_none() {
            self.selection.roll_zone = Some(drag.zone());
            return;
        }
        let keys = ROLL_KEYS;
        let moved = self.editor.move_roll_zone(self.pattern_index, &drag.zone(), drag.shift(), keys);
        if moved.placed > 0 || moved.zone.is_some() {
            self.edited();
        }
        self.selection.selected = None;
        self.selection.roll_zone = moved.zone;
        self.message = placed_message(ZoneEdit::Moved, moved.placed, moved.dropped, "past the pattern or the keyboard");
    }
}
