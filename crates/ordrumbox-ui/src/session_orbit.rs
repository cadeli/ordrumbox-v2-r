//! The session's side of Orbit (Ctrl+2): the pattern on a record, seen by
//! the beats and the tracks the grid scrolled to, edited by the grid's own
//! cursor, notes, menus and drags.

use ordrumbox_logic::block::StepAt;

use super::Session;
use super::session_panel::PanelLayout;
use super::session_types::{MainEditor, WheelMode, Workspace};
use crate::canvas::Canvas;
use crate::orbit_view::{self, OrbitLayout, OrbitView, Turn};
use crate::panel::{OrbitControl, Rect, Step};
use crate::scale::Scale;
use crate::ui_input::PointerShape;
use crate::view::{self, Spot};
use crate::{editors, frame};

impl Session {
    /// Orbit is shown (the kit editor opens over it).
    pub(super) fn is_orbit_open(&self) -> bool {
        self.main_editor() == MainEditor::Orbit
    }

    /// View > Orbit: the record in the place of the grid, or back.
    pub fn toggle_orbit(&mut self) {
        let open = self.workspace == Workspace::Orbit;
        self.set_workspace(if open { Workspace::Grid } else { Workspace::Orbit });
    }

    /// Orbit in the main editor's region of a window of `size`, when it is shown.
    pub(super) fn orbit_layout(&self, size: (i32, i32, Scale)) -> Option<OrbitLayout> {
        let pattern = self.pattern().filter(|_| self.is_orbit_open())?;
        let (scale, body) = (size.2, self.body(size));
        let (left, top) = (frame::margin(scale), frame::body_top(scale));
        let bottom = if body.note.h > 0 { body.note.y - view::NOTE_GAP * scale } else { body.main_bottom };
        let area = Rect::new(left, top, (body.main_w - 2 * left).max(1), (bottom - top).max(1));
        let total_beats = pattern.beat_count();
        let first_beat = self.chrome.beat_window.first().clamp(0, total_beats - 1);
        let turn = Turn { first_beat, beats: self.shown_beats(size), total_beats };
        Some(OrbitLayout::new(area, (pattern.tracks.len(), self.chrome.row_window.first()), turn, scale))
    }

    /// Orbit's controls.
    pub(super) fn orbit_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale)) {
        if let (Some(orbit), Some(pattern)) = (self.orbit_layout(size), self.pattern()) {
            layout.items.extend(orbit.items(pattern, &self.every_switch()));
        }
    }

    /// Orbit painted, under its controls.
    pub(super) fn draw_orbit(&self, canvas: &mut Canvas, scale: Scale, levels: &[f32]) {
        let size = (canvas.width(), canvas.height(), scale);
        let (Some(layout), Some(pattern)) = (self.orbit_layout(size), self.pattern()) else { return };
        let preview = self.drag_preview();
        let played = self.played_fraction(self.waiting_blink());
        let view = OrbitView {
            pattern: preview.as_ref().map_or(pattern, |preview| &preview.pattern),
            cursor: self.selection.cursor,
            focused: self.editor_track(),
            selected: preview.as_ref().map_or(self.selection.selected, |preview| preview.selected),
            zone: self.selection.zone,
            played_beats: played.map(|played| played * f64::from(pattern.beat_count())),
            levels,
            switches: &self.every_switch(),
            crew: &self.crew,
        };
        orbit_view::draw(canvas, &view, &layout);
    }

    /// What of Orbit is at `(x, y)`.
    pub(super) fn orbit_spot_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<Spot> {
        self.orbit_layout(size)?.spot_at(self.pattern()?, x, y)
    }

    /// The note of step `at` under `(x, y)`: of several, the one there across the ring.
    fn orbit_note_under(&self, size: (i32, i32, Scale), at: StepAt, (x, y): (i32, i32)) -> Option<usize> {
        let notes = view::step_notes(self.track(at.track)?, at.beat, at.step);
        let i = self.orbit_layout(size)?.note_under(self.pattern()?, (x, y), notes.len())?;
        notes.get(i).copied()
    }

    /// A press at `(x, y)`: a track's line selects it and plays it, an empty
    /// step gets a note at once, a note is held (a click plays it, a second
    /// one deletes it, a drag moves it). With `keeps` (Shift), nothing is
    /// added. Whether it was on one.
    pub fn orbit_press(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32), keeps: bool) -> bool {
        match self.orbit_spot_at(size, x, y) {
            Some(Spot::Cell { track, beat, step }) => {
                let at = StepAt { track, beat, step };
                self.selection.drop_grid_zone();
                match self.orbit_note_under(size, at, (x, y)) {
                    Some(note) => self.press_note(at, note, (x, y)),
                    None if keeps => self.select_cell(at, None),
                    None => self.grid_add_note(at),
                }
            }
            Some(spot) => {
                self.click(spot);
                if let Spot::Name(t) = spot {
                    self.open_roll_on_second_press(t);
                }
            }
            None => return false,
        }
        true
    }

    /// A right-click opens the grid's menu of the track or of the step under it; whether there is one.
    pub fn orbit_menu(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        match self.orbit_spot_at(size, x, y) {
            Some(Spot::Name(t)) => {
                self.select_track(t);
                self.track_menu(t, x, y);
            }
            Some(Spot::Cell { track, beat, step }) => {
                let at = StepAt { track, beat, step };
                let note = self.orbit_note_under(size, at, (x, y));
                self.select_cell(at, note);
                self.step_menu(track, beat, step, x, y);
            }
            _ => return false,
        }
        true
    }

    /// The step a note dragged to `(x, y)` goes to: Orbit's, or the grid's.
    pub(super) fn nearest_step(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<StepAt> {
        let pattern = self.pattern()?;
        if let Some(orbit) = self.orbit_layout(size) {
            return orbit.nearest_step(pattern, x, y);
        }
        let (track, beat, step) = self.grid_layout(size)?.nearest_cell(pattern, x, y)?;
        Some(StepAt { track, beat, step })
    }

    /// The wheel over Orbit: with Ctrl more or fewer beats a turn, else the
    /// tracks when they do not all fit, else (or with Shift) the beats;
    /// whether it was Orbit's.
    pub fn orbit_wheel(&mut self, size: (i32, i32, Scale), at: (i32, i32), lines: isize, mode: WheelMode) -> bool {
        let Some(layout) = self.orbit_layout(size).filter(|layout| lines != 0 && layout.contains(at.0, at.1)) else {
            return false;
        };
        let (turn, tracks) = (layout.turn(), layout.tracks());
        let beats = (turn.beats, turn.total_beats);
        match mode {
            WheelMode::Zoom => self.chrome.beat_window.zoom_by(lines, beats, f64::from(turn.first_beat), 0.0),
            WheelMode::Plain if tracks.len() < layout.track_count() => {
                self.chrome.row_window.scroll_to(tracks.start, tracks.len(), layout.track_count());
                self.chrome.row_window.scroll_by(-lines, tracks.len(), layout.track_count());
            }
            WheelMode::Plain | WheelMode::Scroll => {
                self.chrome.beat_window.scroll_by(lines, turn.beats, turn.total_beats)
            }
        }
        true
    }

    /// Control `control` pressed.
    pub(super) fn orbit_activate(&mut self, control: OrbitControl) {
        match control {
            OrbitControl::Play => self.toggle_play(),
            OrbitControl::Turn(way) => {
                let size = self.chrome.panel_size;
                let Some(Turn { first_beat, beats, total_beats }) = self.orbit_layout(size).map(|l| l.turn()) else {
                    return;
                };
                let first = if way == Step::Previous { first_beat - beats } else { first_beat + beats };
                if first < total_beats {
                    self.chrome.beat_window.scroll_to(first);
                }
            }
        }
    }

    /// The tooltip of the note or of the track under the mouse.
    pub(super) fn draw_orbit_tooltip(&self, canvas: &mut Canvas, layout: &OrbitLayout) {
        let scale = self.chrome.panel_size.2;
        match self.chrome.hover {
            Some(Spot::Name(t)) => {
                let (Some(track), Some(row)) = (self.track(t), layout.row(t)) else { return };
                let lines = editors::track_tooltip(track, &self.track_sound_label(t));
                view::draw_tooltip_lines(canvas, &lines, row, scale);
            }
            Some(Spot::Cell { track: t, beat, step }) => {
                let size = (canvas.width(), canvas.height(), scale);
                let pointer = self.chrome.widgets.pointer;
                let note = self.orbit_note_under(size, StepAt { track: t, beat, step }, pointer);
                let Some(track) = self.track(t) else { return };
                let Some(note) = note.and_then(|n| track.notes.get(n)) else { return };
                let under = Rect::new(pointer.0, pointer.1 - 8 * scale, 1, 16 * scale);
                view::draw_tooltip(canvas, &editors::note_tooltip(note, track.transpose), under, scale);
            }
            _ => {}
        }
    }

    /// The pointer's shape over Orbit: a note moves.
    pub(super) fn orbit_pointer_shape(&self, size: (i32, i32, Scale), x: i32, y: i32) -> PointerShape {
        match self.orbit_spot_at(size, x, y) {
            Some(Spot::Cell { track, beat, step })
                if self.orbit_note_under(size, StepAt { track, beat, step }, (x, y)).is_some() =>
            {
                PointerShape::Move
            }
            _ => PointerShape::Arrow,
        }
    }
}

#[cfg(test)]
#[path = "session_orbit/tests.rs"]
mod tests;
