//! The piano roll's view and what the mouse holds in it, one gesture at a time.

use ordrumbox_logic::roll_block::RollZone;

use super::session_roll_length::RollLengthDrag;
use super::session_roll_move::RollDrag;
use super::session_roll_zone::RollZoneDrag;
use super::session_roll_zone_move::{RollZoneMove, RollZoneResize};
use crate::gesture::LastClick;
use crate::view::{BarHold, BeatWindow};

/// What the mouse holds in the piano roll.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum RollGesture {
    /// The beats' scroll bar.
    Bar(BarHold),
    /// A note, which a drag moves (`session_roll_move.rs`).
    Note(RollDrag),
    /// The right edge of a note, which draws it out (`session_roll_length.rs`).
    Length(RollLengthDrag),
    /// A cell, which may become a zone (`session_roll_zone.rs`).
    ZoneDraw(RollZoneDrag),
    /// A note of the zone or its move icon, which may drag the zone's notes
    /// (`session_roll_zone_move.rs`).
    ZoneMove(RollZoneMove),
    /// An edge of the zone, which resizes it.
    ZoneResize(RollZoneResize),
}

/// The piano roll's view and what the mouse holds in it.
#[derive(Debug, Default)]
pub(super) struct RollState {
    /// The beats shown: where they start and how many.
    pub(super) window: BeatWindow,
    /// What the mouse holds.
    gesture: Option<RollGesture>,
    /// Highest row shown; `None`: centered on the track's pitch.
    pub(super) top: Option<i32>,
    /// The keyboard cursor: step, row.
    pub(super) cursor: Option<(i64, i32)>,
    /// The cell Shift+arrows or Ctrl+click grow the zone from: the corner that stays put.
    pub(super) zone_anchor: Option<(i64, i32)>,
    /// The note last clicked, and when: a second click soon after deletes it.
    pub(super) last_note_click: LastClick<(usize, usize)>,
    /// The edited value shown over the note.
    pub(super) gauge: Option<String>,
    /// The next chord progression, counted round them.
    pub(super) progression_index: isize,
    /// The note under the mouse.
    pub(super) hover: Option<usize>,
}

impl RollState {
    /// What the mouse holds.
    pub(super) fn gesture(&self) -> Option<RollGesture> {
        self.gesture
    }

    /// A gesture begins, or goes on as `gesture`: the one held before, if any, is let go.
    pub(super) fn hold(&mut self, gesture: RollGesture) {
        self.gesture = Some(gesture);
    }

    /// The gesture ends: what it was.
    pub(super) fn let_go(&mut self) -> Option<RollGesture> {
        self.gesture.take()
    }

    /// Drop whatever the mouse holds, without finishing it (the view changed):
    /// a zone being moved goes back to where it was, in `roll_zone`.
    pub(super) fn abandon(&mut self, roll_zone: &mut Option<RollZone>) {
        self.gauge = None;
        if let Some(RollGesture::ZoneMove(moving)) = self.let_go() {
            *roll_zone = Some(moving.zone());
        }
    }
}
