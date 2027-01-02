//! The piano roll's state: the beats and rows shown, the cursor, and the one
//! gesture the mouse holds in it. It knows nothing of the session: a gesture
//! says where a drag leads (`roll_state/note_gestures.rs`,
//! `roll_state/zone_gestures.rs`), and the session edits the library.

mod note_gestures;
mod zone_gestures;

use std::time::Instant;

use ordrumbox_logic::roll_block::RollZone;

use crate::gesture::LastClick;
use crate::view::{BarHold, BeatWindow};
pub(crate) use note_gestures::{RollDrag, RollLengthDrag};
pub(crate) use zone_gestures::{RollZoneDrag, RollZoneMove, RollZoneResize, zone_between};

/// A cell of the piano roll: step, row.
pub(crate) type RollCell = (i64, i32);

/// What the mouse holds in the piano roll.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RollGesture {
    /// The beats' scroll bar.
    Bar(BarHold),
    /// A note, which a drag moves.
    Note(RollDrag),
    /// The right edge of a note, which draws it out.
    Length(RollLengthDrag),
    /// A cell, which may become a zone.
    ZoneDraw(RollZoneDrag),
    /// A note of the zone or its move icon, which may drag the zone's notes.
    ZoneMove(RollZoneMove),
    /// An edge of the zone, which resizes it.
    ZoneResize(RollZoneResize),
}

/// The piano roll's view and what the mouse holds in it.
#[derive(Debug, Default)]
pub(crate) struct RollState {
    /// The beats shown: where they start and how many.
    window: BeatWindow,
    /// What the mouse holds.
    gesture: Option<RollGesture>,
    /// Highest row shown; `None`: centered on the track's pitch.
    top: Option<i32>,
    /// The keyboard cursor.
    cursor: Option<RollCell>,
    /// The cell Shift+arrows or Ctrl+click grow the zone from: the corner that stays put.
    zone_anchor: Option<RollCell>,
    /// The note last clicked, and when: a second click soon after deletes it.
    last_note_click: LastClick<(usize, usize)>,
    /// The edited value shown over the note.
    gauge: Option<String>,
    /// The next chord progression, counted round them.
    progression_index: isize,
    /// The note under the mouse.
    hovered: Option<usize>,
}

impl RollState {
    // ─── The gesture ─────────────────────────────────────────────────────────

    /// What the mouse holds.
    pub(crate) fn gesture(&self) -> Option<RollGesture> {
        self.gesture
    }

    /// A gesture begins, or goes on as `gesture`: the one held before, if any, is let go.
    pub(crate) fn hold(&mut self, gesture: RollGesture) {
        self.gesture = Some(gesture);
    }

    /// The gesture ends: what it was.
    pub(crate) fn let_go(&mut self) -> Option<RollGesture> {
        self.gesture.take()
    }

    /// Drop whatever the mouse holds, without finishing it (the view changed):
    /// a zone being moved goes back to where it was, in `roll_zone`.
    pub(crate) fn abandon(&mut self, roll_zone: &mut Option<RollZone>) {
        self.gauge = None;
        if let Some(RollGesture::ZoneMove(moving)) = self.let_go() {
            *roll_zone = Some(moving.zone());
        }
    }

    /// Note `note` (track, index) clicked at `now`: whether that is a double-click.
    pub(crate) fn is_double_note_click(&mut self, note: (usize, usize), now: Instant) -> bool {
        self.last_note_click.is_double(note, now)
    }

    /// The next click on a note is no second of a double-click.
    pub(crate) fn forget_note_click(&mut self) {
        self.last_note_click.forget();
    }

    // ─── The view ────────────────────────────────────────────────────────────

    /// The beats shown.
    pub(crate) fn window(&self) -> BeatWindow {
        self.window
    }

    /// The beats shown, to scroll or zoom them.
    pub(crate) fn window_mut(&mut self) -> &mut BeatWindow {
        &mut self.window
    }

    /// Highest row shown; `None`: centered on the track's pitch.
    pub(crate) fn top(&self) -> Option<i32> {
        self.top
    }

    /// The rows shown from `row` down.
    pub(crate) fn set_top(&mut self, row: i32) {
        self.top = Some(row);
    }

    /// The rows centered on the track's pitch again.
    pub(crate) fn center_rows(&mut self) {
        self.top = None;
    }

    /// The edited value shown over the note, if any.
    pub(crate) fn gauge(&self) -> Option<&str> {
        self.gauge.as_deref()
    }

    /// `gauge` shown over the note, or nothing.
    pub(crate) fn set_gauge(&mut self, gauge: Option<String>) {
        self.gauge = gauge;
    }

    /// The note under the mouse.
    pub(crate) fn hovered(&self) -> Option<usize> {
        self.hovered
    }

    /// The pointer now over `note`; whether that changed.
    pub(crate) fn hover(&mut self, note: Option<usize>) -> bool {
        let changed = note != self.hovered;
        self.hovered = note;
        changed
    }

    // ─── The cursor ──────────────────────────────────────────────────────────

    /// The keyboard cursor, as last put: the pattern may be shorter since.
    pub(crate) fn cursor(&self) -> Option<RollCell> {
        self.cursor
    }

    /// The keyboard cursor on `cell`.
    pub(crate) fn set_cursor(&mut self, cell: RollCell) {
        self.cursor = Some(cell);
    }

    /// The corner of the zone that stays put as it grows.
    pub(crate) fn zone_anchor(&self) -> Option<RollCell> {
        self.zone_anchor
    }

    /// The zone grows from `cell`, or from wherever the cursor will be.
    pub(crate) fn set_zone_anchor(&mut self, cell: Option<RollCell>) {
        self.zone_anchor = cell;
    }

    /// No cursor, no corner a zone grows from and no gauge.
    pub(crate) fn clear_marks(&mut self) {
        self.cursor = None;
        self.zone_anchor = None;
        self.gauge = None;
    }

    // ─── The progressions ────────────────────────────────────────────────────

    /// The chord progression the keyboard's menu offers, counted round them.
    pub(crate) fn progression_index(&self) -> isize {
        self.progression_index
    }

    /// The menu offers the progression after this one.
    pub(crate) fn next_progression(&mut self) {
        self.progression_index += 1;
    }
}

#[cfg(test)]
impl RollState {
    /// The note clicked last was clicked too long ago for a double-click.
    pub(crate) fn expire_note_click(&mut self) {
        self.last_note_click.expire();
    }
}
