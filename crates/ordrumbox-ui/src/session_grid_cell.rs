//! A press on a step of the grid, as in the piano roll: on an empty step, a
//! click adds a note there and selects it, a drag draws a zone; on a note
//! (one of several stacked: the one under the pointer), a click selects it
//! and plays it, a double-click deletes it, a drag moves it in time and to
//! another track. A drag of a zone's note or of its move icon moves the
//! zone's notes, a drag of one of its edges resizes the selection. Each edit
//! is one undo step, made when the mouse is let go.

use std::time::Instant;

use ordrumbox_core::steps::absolute_step;
use ordrumbox_core::{Pattern, Track};
use ordrumbox_logic::block::{BEAT_UNITS, Block, StepAt, Zone, note_units, step_at, step_start};

use super::Session;
use super::session_chrome::GridHold;
use super::session_labels::{ZoneEdit, beat_label, placed_message};
use super::session_selection::NoteFocus;
use crate::gesture::is_drag_start;
use crate::scale::Scale;
use crate::ui_input::PointerShape;
use crate::view::{self, Layout, Spot};
use crate::zone_grips::{self, Grip};

/// What a drag from a press takes along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grab {
    /// Note `note` of the pressed step's track.
    Note { note: usize },
    /// The zone's notes: the zone as it was pressed.
    Zone(Zone),
    /// An edge of the zone.
    Edge(Grip, Zone),
}

/// A press on a note or on a grip of the zone, held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CellDrag {
    grab: Grab,
    /// The step pressed (the nearest one, on a grip).
    anchor: StepAt,
    press: (i32, i32),
    /// The pointer has really moved: this is no longer a click.
    is_started: bool,
    /// The step a note dragged would go to.
    target: StepAt,
    /// The units and rows a zone dragged moved by.
    delta: (i64, isize),
    /// What it was pressed on; another edit cancels the drag.
    revision: u64,
}

impl CellDrag {
    /// The pointer's shape while it is held.
    pub(super) fn pointer_shape(self) -> PointerShape {
        match self.grab {
            Grab::Edge(grip, _) => grip.pointer_shape(),
            Grab::Note { .. } | Grab::Zone(_) => PointerShape::Move,
        }
    }
}

/// The steps per beat of track `t`; one when there is no such track.
fn steps_per_beat(pattern: &Pattern, t: usize) -> i32 {
    pattern.tracks.get(t).map_or(1, Track::steps_per_beat)
}

/// The units and rows `zone`, held by `drag`, moved by with the pointer at
/// `x` on the step `drag.target`: whole steps of the track pressed, within the
/// pattern.
fn zone_delta(pattern: &Pattern, layout: &Layout, zone: &Zone, drag: CellDrag, x: i32) -> (i64, isize) {
    let steps_per_beat = steps_per_beat(pattern, drag.anchor.track);
    // The distance dragged, to the nearest step: a grip is pressed on the border of two.
    let across = (layout.beat_under(x) - layout.beat_under(drag.press.0)) * f64::from(steps_per_beat);
    let from = absolute_step(drag.anchor.beat, drag.anchor.step, steps_per_beat);
    let moved = step_start(from + across.round() as i64, steps_per_beat) - step_start(from, steps_per_beat);
    let total = i64::from(pattern.beat_count()) * BEAT_UNITS;
    let units = moved.clamp(-zone.start_units, (total - zone.end_units).max(-zone.start_units));
    let room = pattern.tracks.len().saturating_sub(zone.last_track + 1);
    let rows =
        (drag.target.track as isize - drag.anchor.track as isize).clamp(-(zone.first_track as isize), room as isize);
    (units, rows)
}

/// `zone` with the edge `grip` brought to the pointer, at `x` on step `at`; it keeps a step and a row.
fn zone_resized(pattern: &Pattern, layout: &Layout, (grip, zone): (Grip, Zone), at: StepAt, x: i32) -> Zone {
    let steps_per_beat = steps_per_beat(pattern, zone.first_track);
    let area = layout.beats_area();
    let units = (layout.beat_under(x.min(area.right() - 1)) * BEAT_UNITS as f64).floor() as i64;
    let step = step_at(units, steps_per_beat);
    let (first, last) = (step_at(zone.start_units, steps_per_beat), step_at(zone.end_units - 1, steps_per_beat));
    match grip {
        Grip::Left => Zone { start_units: step_start(step.min(last).max(0), steps_per_beat), ..zone },
        Grip::Right => Zone { end_units: step_start(step.max(first) + 1, steps_per_beat), ..zone },
        Grip::Top => Zone { first_track: at.track.min(zone.last_track), ..zone },
        Grip::Bottom => Zone { last_track: at.track.max(zone.first_track), ..zone },
        Grip::Move => zone,
    }
}

impl Session {
    /// The note of step `(beat, step)` of track `t` under `x`: of several
    /// stacked, the one whose share of the cell is there.
    pub(super) fn grid_note_under(
        &self,
        size: (i32, i32, Scale),
        (t, beat, step): (usize, i32, i32),
        x: i32,
    ) -> Option<usize> {
        let track = self.track(t)?;
        let notes = view::step_notes(track, beat, step);
        let cell = self.grid_layout(size)?.cell_rect(t, beat, step, track)?;
        notes.get(view::slice_at(cell, x, notes.len())).copied()
    }

    /// The grip of the grid's zone at `(x, y)`.
    pub fn grid_grip_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<Grip> {
        let rect = self.grid_layout(size)?.zone_rect(&self.selection.zone?)?;
        zone_grips::grip_at(rect, x, y, size.2)
    }

    /// A plain press at `(x, y)` on the zone's grips or on a step; whether it
    /// was on one.
    pub fn grid_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        if let (Some(grip), Some(zone)) = (self.grid_grip_at(size, x, y), self.selection.zone) {
            let (Some(pattern), Some(layout)) = (self.pattern(), self.grid_layout(size)) else { return false };
            let Some((track, beat, step)) = layout.nearest_cell(pattern, x, y) else { return false };
            let at = StepAt { track, beat, step };
            let grab = if grip == Grip::Move { Grab::Zone(zone) } else { Grab::Edge(grip, zone) };
            self.select_cell(at, None);
            self.hold_cell(grab, at, (x, y));
            return true;
        }
        let Some(Spot::Cell { track, beat, step }) = self.grid_spot_at(size, x, y) else { return false };
        let at = StepAt { track, beat, step };
        match self.grid_note_under(size, (track, beat, step), x) {
            Some(note) => {
                let zone = self.selection.zone.filter(|zone| self.zone_holds_note(zone, track, note));
                if zone.is_none() {
                    self.selection.drop_grid_zone();
                }
                self.select_cell(at, Some(note));
                let grab = zone.map_or(Grab::Note { note }, Grab::Zone);
                self.hold_cell(grab, at, (x, y));
            }
            None => {
                self.press_zone_drag(track, beat, step, x, y);
                self.zone_drag_adds_note();
            }
        }
        true
    }

    /// Shift+press on a step: its note under the pointer is selected and
    /// heard, nothing added, and a drag draws a zone; whether it was a step.
    pub fn grid_shift_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(Spot::Cell { track, beat, step }) = self.grid_spot_at(size, x, y) else { return false };
        let note = self.grid_note_under(size, (track, beat, step), x);
        self.select_cell(StepAt { track, beat, step }, note);
        if let Some(n) = note {
            self.audition(track, Some(n));
        }
        self.press_zone_drag(track, beat, step, x, y);
        true
    }

    /// Note `note` of the step `at` pressed at `press`: selected, and held.
    pub(super) fn press_note(&mut self, at: StepAt, note: usize, press: (i32, i32)) {
        self.select_cell(at, Some(note));
        self.hold_cell(Grab::Note { note }, at, press);
    }

    /// The cursor on `at`, note `note` of its track selected.
    pub(super) fn select_cell(&mut self, at: StepAt, note: Option<usize>) {
        let StepAt { track, beat, step } = at;
        self.selection.cursor = Some(at);
        self.selection.note_focus = Some(NoteFocus::Step { track, beat, step });
        self.selection.selected = note.map(|n| (track, n));
    }

    fn zone_holds_note(&self, zone: &Zone, t: usize, n: usize) -> bool {
        let Some(track) = self.track(t) else { return false };
        track.notes.get(n).is_some_and(|note| zone.holds(t, note_units(note, track.steps_per_beat())))
    }

    fn hold_cell(&mut self, grab: Grab, anchor: StepAt, press: (i32, i32)) {
        let revision = self.editor.revision();
        let drag = CellDrag { grab, anchor, press, is_started: false, target: anchor, delta: (0, 0), revision };
        self.chrome.grid_hold = Some(GridHold::Cell(drag));
    }

    /// The mouse moved with a note or a grip held; whether to redraw.
    pub(super) fn cell_drag_move(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(GridHold::Cell(mut drag)) = self.chrome.grid_hold else { return false };
        if drag.revision != self.editor.revision() {
            self.chrome.grid_hold = None;
            return false;
        }
        drag.is_started |= is_drag_start(drag.press, x, y);
        let Some(target) = self.nearest_step(size, x, y).filter(|_| drag.is_started) else {
            self.chrome.grid_hold = Some(GridHold::Cell(drag));
            return false;
        };
        let before = (drag.target, self.selection.zone);
        drag.target = target;
        match drag.grab {
            Grab::Note { .. } => {}
            Grab::Zone(zone) => {
                let (Some(pattern), Some(layout)) = (self.pattern(), self.grid_layout(size)) else { return false };
                drag.delta = zone_delta(pattern, &layout, &zone, drag, x);
                self.selection.zone = Some(zone.shifted(drag.delta.0, drag.delta.1));
                self.selection.selected = None;
            }
            Grab::Edge(grip, zone) => {
                let (Some(pattern), Some(layout)) = (self.pattern(), self.grid_layout(size)) else { return false };
                self.selection.zone = Some(zone_resized(pattern, &layout, (grip, zone), drag.target, x));
                self.selection.zone_anchor = None;
                self.selection.selected = None;
            }
        }
        let changed = before != (drag.target, self.selection.zone);
        self.chrome.grid_hold = Some(GridHold::Cell(drag));
        changed
    }

    /// The zone whose notes are being dragged, and by how many units and rows.
    pub(super) fn grid_zone_moving(&self) -> Option<(Zone, (i64, isize))> {
        match self.held_cell()? {
            CellDrag { grab: Grab::Zone(zone), delta, .. } if delta != (0, 0) => Some((zone, delta)),
            _ => None,
        }
    }

    /// The note being dragged: the step it is from, its index, and the step
    /// it would go to.
    pub(super) fn grid_note_moving(&self) -> Option<(StepAt, usize, StepAt)> {
        match self.held_cell()? {
            CellDrag { grab: Grab::Note { note }, anchor, target, .. } if anchor != target => {
                Some((anchor, note, target))
            }
            _ => None,
        }
    }

    /// The press held on a note or a grip, once it is a drag of the pattern as it is.
    fn held_cell(&self) -> Option<CellDrag> {
        match self.chrome.grid_hold {
            Some(GridHold::Cell(drag)) if drag.is_started && drag.revision == self.editor.revision() => Some(drag),
            _ => None,
        }
    }

    /// The step a note being dragged would go to, to draw there.
    pub(super) fn grid_note_drop(&self) -> Option<StepAt> {
        self.held_cell().filter(|drag| matches!(drag.grab, Grab::Note { .. })).map(|drag| drag.target)
    }

    /// The press on a note or a grip ended.
    pub(super) fn cell_release(&mut self, drag: CellDrag) {
        if drag.revision != self.editor.revision() {
            return;
        }
        match drag.grab {
            Grab::Note { note } if drag.is_started => self.grid_move_note(drag.anchor, note, drag.target),
            Grab::Note { note } => self.grid_note_click(drag.anchor, note),
            Grab::Zone(zone) if drag.is_started => self.grid_move_zone(&zone, drag.delta),
            Grab::Zone(_) => {
                // A click on a note of the zone is a click on that note.
                if let Some((_, n)) = self.selection.selected.filter(|&(t, _)| t == drag.anchor.track) {
                    self.selection.drop_grid_zone();
                    self.grid_note_click(drag.anchor, n);
                }
            }
            Grab::Edge(..) => {}
        }
    }

    /// A click on note `n` of the step `at`: it is selected and heard; a
    /// second click soon after deletes it.
    fn grid_note_click(&mut self, at: StepAt, n: usize) {
        let now = Instant::now();
        let clicked = (at.track, n);
        if self.chrome.last_note_click.is_double(clicked, now) {
            self.grid_delete_note(at.track, n);
        } else {
            self.audition(at.track, Some(n));
        }
    }

    /// Delete note `n` of track `t`; the note editor then follows its step.
    pub(super) fn grid_delete_note(&mut self, t: usize, n: usize) {
        let Some((name, note)) =
            self.track(t).and_then(|track| Some((track.name.clone(), track.notes.get(n)?.clone())))
        else {
            return;
        };
        if self.editor.delete_note(self.pattern_index, t, n) {
            self.edited();
            self.selection.selected = None;
            self.selection.note_focus = Some(NoteFocus::Step { track: t, beat: note.beat, step: note.step });
            self.message = format!("deleted note on {name} at {}", beat_label(note.beat, note.step));
        }
    }

    /// A note added on step `at`, selected and heard.
    pub(super) fn grid_add_note(&mut self, at: StepAt) {
        let Some(n) = self.editor.add_note(self.pattern_index, at.track, at.beat, at.step, 0.0) else { return };
        self.select_cell(at, Some(n));
        // The click that adds a note is not the first of a double-click on it.
        self.chrome.last_note_click.forget();
        self.edited();
        self.audition(at.track, Some(n));
    }

    /// Note `n` of the step `from` moved to the step `to`, unless a note of
    /// its pitch is there or the track ends before it: the message says which.
    fn grid_move_note(&mut self, from: StepAt, n: usize, to: StepAt) {
        if from == to {
            return;
        }
        let moved = match self.editor.move_note(self.pattern_index, (from.track, n), to) {
            Ok(moved) => moved,
            Err(e) => {
                self.message = e;
                return;
            }
        };
        self.edited();
        self.select_cell(to, Some(moved));
        self.audition(to.track, Some(moved));
    }

    /// The notes of `zone` moved by `delta` (units, rows), replacing what
    /// they land on; a zone without notes only moves.
    fn grid_move_zone(&mut self, zone: &Zone, delta: (i64, isize)) {
        let empty = self.pattern().is_none_or(|pattern| Block::copy(pattern, zone).note_count() == 0);
        if delta == (0, 0) || empty {
            return;
        }
        let moved = self.editor.move_zone(self.pattern_index, zone, delta);
        self.edited();
        self.selection.selected = None;
        self.selection.zone = moved.zone;
        self.selection.zone_anchor = None;
        self.message = placed_message(ZoneEdit::Moved, moved.placed, moved.dropped, "past the pattern");
    }
}

#[cfg(test)]
#[path = "session_grid_cell/tests.rs"]
mod tests;
