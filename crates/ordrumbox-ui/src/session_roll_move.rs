//! A note pressed in the piano roll: dragged, it moves in time and in pitch
//! (one undo step for the whole drag), never onto another note; let go
//! where it was, it is a click, which selects it; a second click soon after
//! on the same note deletes it.

use std::time::Instant;

use ordrumbox_core::json::Value;
use ordrumbox_core::midi_keys::ROLL_KEY_COUNT;
use ordrumbox_core::steps::absolute_step;
use ordrumbox_logic::UndoStep;

use super::Session;
use super::session_roll_state::RollGesture;
use crate::note_drag::NoteMove;
use crate::piano_roll::note_row;

/// A note being pressed in the piano roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RollDrag {
    track: usize,
    note: usize,
    motion: NoteMove,
    /// The library as the drag left it: an edit from elsewhere may have moved the note.
    revision: u64,
}

impl Session {
    /// A press at `(x, y)` on note `n` of track `t`, a cell being `cell` px
    /// (width, height): a drag moves the note, a click selects it.
    pub(super) fn roll_note_press(&mut self, t: usize, n: usize, (x, y): (i32, i32), cell: (i32, i32)) {
        let Some(track) = self.track(t) else { return };
        let Some(note) = track.notes.get(n) else { return };
        let from = (absolute_step(note.beat, note.step, track.steps_per_beat()), note_row(note, track));
        self.editor.start_gesture();
        let (motion, revision) = (NoteMove::new((x, y), from, cell), self.editor.revision());
        self.roll.hold(RollGesture::Note(RollDrag { track: t, note: n, motion, revision }));
    }

    /// The mouse moved to `(x, y)` with a note pressed: the note at the cell
    /// as far from its own as the pointer is from the press, unless another
    /// note is there; whether to redraw.
    pub(super) fn roll_note_move(&mut self, x: i32, y: i32) -> bool {
        let Some(RollGesture::Note(RollDrag { track: t, note: n, mut motion, revision })) = self.roll.gesture() else {
            return false;
        };
        if revision != self.editor.revision() {
            self.roll.let_go();
            self.roll.gauge = None;
            return true;
        }
        // Read once: the selection below changes no note.
        let Some((steps_per_beat, place)) = self
            .track(t)
            .and_then(|track| Some((track.steps_per_beat(), track.notes.get(n).map(|n| (n.beat, n.step, n.pitch))?)))
        else {
            return false;
        };
        let was_moved = motion.has_moved();
        let (step, row) = motion.target((x, y), (self.roll_step_count(steps_per_beat), ROLL_KEY_COUNT));
        self.roll.hold(RollGesture::Note(RollDrag { track: t, note: n, motion, revision }));
        if motion.has_moved() && !was_moved {
            // A drag makes no click: the note is selected as it leaves its cell.
            self.roll_select(t, n);
        }
        let occupied = self.roll_note_at(t, step, row).is_some_and(|other| other != n);
        let pitch = self.roll_pitch(t, row);
        let (beat, beat_step) = self.roll_beat(t, step);
        if occupied || place == (beat, beat_step, pitch) {
            return false;
        }
        let name = self.track_name(t);
        let description = format!("Move note on {name}");
        let updates = [("beat", Value::from(beat)), ("step", Value::from(beat_step)), ("pitch", Value::Number(pitch))];
        if self.editor.update_note(self.pattern_index, t, n, &updates, Some(&description), UndoStep::Joined) {
            self.edited();
            let revision = self.editor.revision();
            self.roll.hold(RollGesture::Note(RollDrag { track: t, note: n, motion, revision }));
            self.audition(t, Some(n));
        }
        self.roll_follow();
        self.roll.gauge = Some(self.pitch_gauge(t, n));
        true
    }

    /// The press `drag` on a note ended: when the note did not move, a click — it
    /// selects the note and plays it, or deletes it when it is the second
    /// click on it.
    pub(super) fn roll_note_release(&mut self, drag: RollDrag) {
        let RollDrag { track: t, note: n, motion, revision } = drag;
        self.roll.gauge = None;
        if motion.has_moved() || revision != self.editor.revision() {
            self.roll.last_note_click.forget();
            return;
        }
        let now = Instant::now();
        if self.roll.last_note_click.is_double((t, n), now) {
            self.roll_delete_note(t, n);
        } else if self.track(t).is_some_and(|track| n < track.notes.len()) {
            self.roll_select(t, n);
            self.audition(t, Some(n));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::SIZE;
    use crate::ui_input::Button;
    use ordrumbox_core::Library;

    fn session() -> Session {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[
                {"name":"BASS","notes":[{"beat":1},{"beat":2,"pitch":2}]}]}]}"#,
        )
        .unwrap();
        let mut session = Session::for_tests(library);
        session.set_size(SIZE);
        session.select_roll_track(0);
        session.toggle_piano_roll();
        session.editor.set_clock(Some(0.0));
        session
    }

    /// Each note: beat, step, pitch.
    fn notes(s: &Session) -> Vec<(i32, i32, f64)> {
        s.track(0).unwrap().notes.iter().map(|n| (n.beat, n.step, n.pitch)).collect()
    }

    /// The middle of note `n`, and a cell's width and height.
    fn note_point(s: &Session, n: usize) -> ((i32, i32), (i32, i32)) {
        let layout = s.roll_layout(SIZE);
        let view = s.roll_view(&layout).unwrap();
        let r = layout.note_rect(&view, n).unwrap();
        (r.center(), (layout.cell, layout.row))
    }

    #[test]
    fn a_drag_moves_the_note_in_time_and_pitch_in_one_undo_step() {
        let mut s = session();
        let ((x, y), (w, h)) = note_point(&s, 0);
        assert!(s.roll_click(SIZE, x, y, Button::Left));
        assert!(!s.mouse_move(SIZE, x + 2, y + 1, false), "within its cell: nothing yet");
        assert!(s.mouse_move(SIZE, x + w, y, false));
        assert!(s.mouse_move(SIZE, x + 3 * w, y - 2 * h, false));
        s.mouse_up();
        assert_eq!(notes(&s), [(1, 3, 2.0), (2, 0, 2.0)], "three steps later, two semitones up");
        assert_eq!(s.selection.selected, Some((0, 0)), "dragged: selected, not deleted");
        s.undo();
        assert_eq!(notes(&s), [(1, 0, 0.0), (2, 0, 2.0)], "the whole drag is one step");
    }

    #[test]
    fn a_note_does_not_move_onto_another() {
        let mut s = session();
        let ((x, y), (w, h)) = note_point(&s, 0);
        s.roll_click(SIZE, x, y, Button::Left);
        // The second note is a beat (4 steps) later, two semitones up.
        s.mouse_move(SIZE, x + 4 * w, y - 2 * h, false);
        assert_eq!(notes(&s)[0], (1, 0, 0.0));
        s.mouse_move(SIZE, x + 4 * w, y - 3 * h, false);
        s.mouse_up();
        assert_eq!(notes(&s), [(2, 0, 3.0), (2, 0, 2.0)]);
    }

    #[test]
    fn the_pointer_shows_what_a_drag_of_a_note_does() {
        use crate::ui_input::PointerShape::{Arrow, Move, ResizeHorizontal};
        let mut s = session();
        let layout = s.roll_layout(SIZE);
        let view = s.roll_view(&layout).unwrap();
        let r = layout.note_rect(&view, 0).unwrap();
        let (edge, (x, y)) = (r.right() - 1, (r.x + 2, r.y + r.h / 2));
        assert_eq!(s.pointer_shape(SIZE, x, y), Move, "the body: a drag moves it");
        assert_eq!(s.pointer_shape(SIZE, edge, y), ResizeHorizontal, "the right edge: its length");
        assert_eq!(s.pointer_shape(SIZE, x, y + 3 * layout.row), Arrow, "an empty cell");
        // Held, the shape stays wherever the pointer goes.
        s.roll_click(SIZE, x, y, Button::Left);
        assert_eq!(s.pointer_shape(SIZE, 0, 0), Move);
        s.mouse_up();
        s.roll_click(SIZE, edge, y, Button::Left);
        assert_eq!(s.pointer_shape(SIZE, 0, 0), ResizeHorizontal);
        s.mouse_up();
        assert_eq!(s.pointer_shape(SIZE, 0, 0), Arrow);
    }

    #[test]
    fn a_click_selects_the_note_and_a_double_click_deletes_it() {
        let mut s = session();
        let ((x, y), _) = note_point(&s, 1);
        s.roll_click(SIZE, x, y, Button::Left);
        s.mouse_up();
        assert_eq!((s.selection.selected, notes(&s).len()), (Some((0, 1)), 2));
        // A click on the note already selected, long after: it stays.
        s.roll.last_note_click.expire();
        s.roll_click(SIZE, x, y, Button::Left);
        s.mouse_up();
        assert_eq!((s.selection.selected, notes(&s).len()), (Some((0, 1)), 2));
        // A second click soon after: deleted.
        s.roll_click(SIZE, x, y, Button::Left);
        s.mouse_up();
        assert_eq!((s.selection.selected, notes(&s)), (None, vec![(1, 0, 0.0)]));
    }
}
