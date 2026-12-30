//! A zone of the piano roll, drawn by dragging from a cell (Shift+drag from a note too), or grown from
//! the cursor (Shift+arrows, Ctrl+click): steps and keys, on the roll's track. Ctrl+C copies its notes (with
//! no zone: the selected note), Ctrl+X cuts them, Delete clears them; Ctrl+V
//! pastes them with the zone's top left corner on the roll's cursor,
//! replacing what was under them. Each edit is one undo step.

use crate::scale::Scale;
use ordrumbox_core::Track;
use ordrumbox_core::steps::absolute_step;
use ordrumbox_logic::block::step_at;
use ordrumbox_logic::roll_block::{RollBlock, RollZone, note_key};

use super::Session;
use super::session_labels::{ZoneEdit, placed_message, zone_message};
use super::session_roll_state::RollGesture;
use super::session_selection::Clipboard;
use super::session_types::Move;
use super::session_zone::beats_label;
use crate::gesture::is_drag_start;
use crate::piano_roll::{ROLL_KEYS, RollSpan, RollSpot, key_row, row_key};
use crate::ui_input::Button;
use ordrumbox_core::midi_keys::{MIDDLE_C_KEY, key_name};

/// A press on a cell of the piano roll that may become a zone: with Shift,
/// or on an empty cell (let go without a drag, that adds a note).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RollZoneDrag {
    /// The cell pressed (step, row): a corner of the zone.
    anchor: (i64, i32),
    /// Where the pointer was pressed, px.
    press: (i32, i32),
    /// The pointer has really moved: this is no longer a Shift+click.
    is_started: bool,
    /// An empty cell was pressed: let go without a drag, it adds a note.
    adds_note: bool,
    /// What it was pressed on; another edit cancels the drag.
    revision: u64,
}

/// Where `zone` is on the roll of `track`: its steps and rows.
pub(super) fn roll_span(zone: &RollZone, track: &Track) -> RollSpan {
    let step_of = |units| step_at(units, track.steps_per_beat());
    RollSpan {
        start_step: step_of(zone.start_units()),
        end_step: step_of(zone.end_units() - 1) + 1,
        low_row: key_row(zone.low_key()),
        high_row: key_row(zone.high_key()),
    }
}

impl Session {
    /// The zone drawn over the piano roll, when it is on the roll's track.
    pub(super) fn roll_zone(&self) -> Option<RollZone> {
        self.selection.roll_zone.filter(|z| Some(z.track()) == self.editor_track())
    }

    /// A Shift+press on the piano roll: on a cell, select its note and
    /// start a zone there; elsewhere, a plain press. Whether it was the roll's.
    pub fn roll_shift_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let layout = self.roll_layout(size);
        let Some(view) = self.roll_view(&layout) else { return false };
        let Some(RollSpot::Cell { step, row }) = layout.spot_at(&view, x, y) else {
            return self.roll_click(size, x, y, Button::Left);
        };
        let Some(t) = self.editor_track() else { return false };
        self.selection.roll_zone = None;
        if let Some(n) = self.roll_note_at(t, step, row) {
            self.roll_select(t, n);
        }
        self.roll_zone_press(step, row, (x, y), false);
        true
    }

    /// Shift+arrows: the zone grows by a step or a key from the cursor, which
    /// moves with its far corner; the corner it started from stays.
    pub fn extend_roll_zone(&mut self, direction: Move) {
        let start = self.roll_cursor();
        let anchor = self.roll.zone_anchor.or(start);
        self.roll_move_cursor(direction);
        // Without a cursor, the arrow has just placed one: the zone starts there.
        if let Some(head) = self.roll_cursor() {
            self.roll_zone_to_cell(anchor.unwrap_or(head), head);
        }
    }

    /// A Ctrl+press on the piano roll: on a cell, the zone grows to take it
    /// in, from its anchor, else from the cursor; elsewhere, a plain press.
    /// Whether it was the roll's.
    pub fn roll_control_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let layout = self.roll_layout(size);
        let Some(view) = self.roll_view(&layout) else { return false };
        let Some(RollSpot::Cell { step, row }) = layout.spot_at(&view, x, y) else {
            return self.roll_click(size, x, y, Button::Left);
        };
        let head = (step, row);
        let anchor = self.roll.zone_anchor.or(self.roll_cursor()).unwrap_or(head);
        self.roll.cursor = Some(head);
        self.roll_zone_to_cell(anchor, head);
        true
    }

    /// The zone from the cell `anchor`, which stays its fixed corner, to `head`.
    fn roll_zone_to_cell(&mut self, anchor: (i64, i32), head: (i64, i32)) {
        let (Some(t), Some(pattern)) = (self.editor_track(), self.pattern()) else { return };
        let zone = RollZone::between(pattern, t, (anchor.0, row_key(anchor.1)), (head.0, row_key(head.1)));
        self.message = zone.as_ref().map_or_else(String::new, |zone| self.roll_zone_label(zone));
        self.selection.roll_zone = zone;
        self.roll.zone_anchor = Some(anchor);
        // The zone, not a note, is what the edits take.
        self.selection.selected = None;
    }

    /// A press on the cell `step`, `row`, which may become a zone; `adds_note`:
    /// let go without a drag, it adds a note there.
    pub(super) fn roll_zone_press(&mut self, step: i64, row: i32, press: (i32, i32), adds_note: bool) {
        let revision = self.editor.revision();
        let drag = RollZoneDrag { anchor: (step, row), press, is_started: false, adds_note, revision };
        self.roll.hold(RollGesture::ZoneDraw(drag));
    }

    /// The press `drag` ended: without a drag, an empty cell gets its note.
    pub(super) fn roll_zone_release(&mut self, drag: RollZoneDrag) {
        if !drag.adds_note || drag.is_started || drag.revision != self.editor.revision() {
            return;
        }
        let Some(t) = self.editor_track() else { return };
        let (step, row) = drag.anchor;
        if let Some(n) = self.roll_add(t, step, row) {
            self.audition(t, Some(n));
        }
    }

    /// The mouse moved with a cell Shift+pressed: the zone from it to the
    /// cell under the mouse (the nearest of the page); whether to redraw.
    pub(super) fn roll_zone_move(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(RollGesture::ZoneDraw(mut drag)) = self.roll.gesture() else { return false };
        if drag.revision != self.editor.revision() {
            self.roll.let_go();
            return false;
        }
        drag.is_started |= is_drag_start(drag.press, x, y);
        self.roll.hold(RollGesture::ZoneDraw(drag));
        if !drag.is_started {
            return false;
        }
        let (Some(t), Some(pattern)) = (self.editor_track(), self.pattern()) else { return false };
        let layout = self.roll_layout(size);
        let Some((step, row)) = self.roll_view(&layout).and_then(|v| layout.nearest_cell(&v, x, y)) else {
            return false;
        };
        let (anchor_step, anchor_row) = drag.anchor;
        let zone = RollZone::between(pattern, t, (anchor_step, row_key(anchor_row)), (step, row_key(row)));
        let changed = zone != self.selection.roll_zone;
        self.selection.roll_zone = zone;
        // The zone, not a note, is what the edits take.
        self.selection.selected = None;
        changed
    }

    /// The zone of the roll's selected note alone.
    fn roll_note_zone(&self) -> Option<RollZone> {
        let t = self.editor_track()?;
        let (st, n) = self.selection.selected.filter(|&(st, _)| st == t)?;
        let track = self.track(st)?;
        let note = track.notes.get(n)?;
        let cell = (absolute_step(note.beat, note.step, track.steps_per_beat()), note_key(note, track));
        RollZone::between(self.pattern()?, t, cell, cell)
    }

    /// The zone a copy or a cut takes in the piano roll: the zone drawn,
    /// else the selected note's; without one, says so for `verb`.
    fn roll_zone_to(&mut self, verb: &str) -> Option<RollZone> {
        let zone = self.roll_zone().or_else(|| self.roll_note_zone());
        if zone.is_none() {
            self.message = format!("draw a zone (Shift+drag) or select a note to {verb}");
        }
        zone
    }

    /// Ctrl+C in the piano roll: the zone's notes, else the selected note.
    pub(super) fn roll_copy(&mut self) {
        let Some(zone) = self.roll_zone_to("copy") else { return };
        let Some(pattern) = self.pattern() else { return };
        let block = RollBlock::copy(pattern, &zone);
        self.message = zone_message(ZoneEdit::Copied, block.note_count(), &self.roll_zone_label(&zone));
        self.selection.clipboard = Some(Clipboard::Roll(block));
    }

    /// Ctrl+X in the piano roll: the zone's notes, else the selected note,
    /// copied and cleared.
    pub(super) fn roll_cut(&mut self) {
        let Some(zone) = self.roll_zone_to("cut") else { return };
        self.roll_copy();
        self.undoable(|s| s.roll_delete_zone(&zone));
    }

    /// The notes of `zone` cleared.
    pub(super) fn roll_delete_zone(&mut self, zone: &RollZone) {
        let removed = self.editor.delete_roll_zone(self.pattern_index, zone);
        if removed > 0 {
            self.edited();
        }
        self.selection.selected = None;
        self.message = zone_message(ZoneEdit::Deleted, removed, &self.roll_zone_label(zone));
    }

    /// Ctrl+V in the piano roll: `block` with its top left corner on the
    /// roll's cursor (else the selected note). The zone then shows where its
    /// notes went.
    pub(super) fn roll_paste(&mut self, block: &RollBlock) {
        let Some(t) = self.editor_track() else { return };
        let at = self.roll_cursor().or_else(|| {
            let zone = self.roll_note_zone()?;
            let track = self.track(t)?;
            Some((step_at(zone.start_units(), track.steps_per_beat()), key_row(zone.high_key())))
        });
        let Some((step, row)) = at else {
            self.message = "put the cursor (arrows) or select a note where to paste".into();
            return;
        };
        let keys = ROLL_KEYS;
        let pasted = self.editor.paste_roll_block(self.pattern_index, t, (step, row_key(row)), block, keys);
        if pasted.placed > 0 || pasted.zone.is_some() {
            self.edited();
        }
        self.selection.selected = None;
        self.selection.roll_zone = pasted.zone;
        self.message =
            placed_message(ZoneEdit::Pasted, pasted.placed, pasted.dropped, "past the pattern or the keyboard");
    }

    /// `BASS, beats 1-2, C2-G2`: the track, the time and the keys of a zone.
    pub(super) fn roll_zone_label(&self, zone: &RollZone) -> String {
        let name = self.track(zone.track()).map(|t| t.name.as_str()).unwrap_or_default();
        let key = |key: i32| key_name(key + MIDDLE_C_KEY);
        let keys = if zone.low_key() == zone.high_key() {
            key(zone.low_key())
        } else {
            format!("{}-{}", key(zone.low_key()), key(zone.high_key()))
        };
        format!("{name}, {}, {keys}", beats_label(zone.start_units(), zone.end_units()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::overlay_key::OverlayKey;
    use ordrumbox_core::Library;
    use ordrumbox_logic::UndoStep;
    use ordrumbox_logic::block::StepAt;

    use crate::test_support::SIZE;

    /// BASS, an octave down: C, E, G on beat 1, D on beat 2 (keys -12, -8,
    /// -5 and -10, rows 36, 40, 43 and 38).
    fn session() -> Session {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","beatCount":8,"tracks":[{"name":"KICK","notes":[{}]},
                {"name":"BASS","pitch":-12,"beatCount":8,"notes":[{"beat":0,"pitch":0},{"beat":0,"pitch":4},
                {"beat":0,"step":2,"pitch":7},{"beat":1,"pitch":2}]}]}]}"#,
        )
        .unwrap();
        let mut session = Session::for_tests(library);
        session.set_size(SIZE);
        session.select_roll_track(1);
        session.toggle_piano_roll();
        session
    }

    /// The middle of the cell at `step`, `row`.
    fn cell(s: &Session, step: i64, row: i32) -> (i32, i32) {
        let layout = s.roll_layout(SIZE);
        let view = s.roll_view(&layout).unwrap();
        let (start, _) = view.page_steps();
        let x = layout.grid.x + (step - start) as i32 * layout.cell + layout.cell / 2;
        let y = layout.grid.y + (view.top_row - row) * layout.row + layout.row / 2;
        (x, y)
    }

    /// Shift+drag from one cell to another.
    fn draw_zone(s: &mut Session, from: (i64, i32), to: (i64, i32)) {
        let (x0, y0) = cell(s, from.0, from.1);
        let (x1, y1) = cell(s, to.0, to.1);
        assert!(s.roll_shift_press(SIZE, x0, y0));
        s.mouse_move(SIZE, x1, y1, true);
        s.mouse_up();
    }

    /// Beat, step and key of each of BASS's notes.
    fn notes(s: &Session) -> Vec<(i32, i32, i32)> {
        let track = s.track(1).unwrap();
        let mut notes: Vec<_> = track.notes.iter().map(|n| (n.beat, n.step, note_key(n, track))).collect();
        notes.sort_unstable();
        notes
    }

    #[test]
    fn shift_and_the_arrows_or_ctrl_click_grow_the_zone_from_the_cursor() {
        let mut s = session();
        s.roll.cursor = Some((0, 36));
        for direction in [Move::Up, Move::Up, Move::Right, Move::Down] {
            s.extend_roll_zone(direction);
        }
        let zone = |s: &Session| s.roll_zone().map(|z| (z.start_units(), z.end_units(), z.low_key(), z.high_key()));
        assert_eq!(zone(&s), Some((0, 420, -12, -11)), "two steps, C and C#");
        assert_eq!((s.roll_cursor(), s.selection.selected), (Some((1, 37)), None));
        let (x, y) = cell(&s, 3, 43);
        assert!(s.roll_control_press(SIZE, x, y));
        assert_eq!(zone(&s), Some((0, 840, -12, -5)), "Ctrl+click takes a cell in, from the same corner");
        assert_eq!(notes(&s).len(), 4, "nothing is added");
        s.roll_move_cursor(Move::Left);
        s.extend_roll_zone(Move::Left);
        assert_eq!(zone(&s), Some((210, 630, -5, -5)), "a plain arrow starts another zone");
    }

    #[test]
    fn a_shift_click_selects_the_note_and_draws_no_zone() {
        let mut s = session();
        let (x, y) = cell(&s, 0, 40);
        assert!(s.roll_shift_press(SIZE, x, y));
        assert!(!s.mouse_move(SIZE, x + 1, y + 1, true), "a small move is still a click");
        s.mouse_up();
        assert_eq!(s.selection.roll_zone, None);
        assert_eq!(s.selection.selected, Some((1, 1)), "E, selected");
        assert_eq!(notes(&s).len(), 4, "a Shift+click adds or deletes nothing");
    }

    #[test]
    fn a_chord_copied_and_pasted_elsewhere_in_one_undo_step() {
        let mut s = session();
        // Beat 1, C to G: the chord, not D.
        draw_zone(&mut s, (3, 36), (0, 43));
        let zone = s.roll_zone().expect("a zone");
        assert_eq!((zone.low_key(), zone.high_key(), zone.end_units()), (-12, -5, 840));
        assert!(s.roll_view(&s.roll_layout(SIZE)).unwrap().zone.is_some(), "it is drawn");
        s.run(Command::CopyStep);
        assert!(matches!(&s.selection.clipboard, Some(Clipboard::Roll(b)) if b.note_count() == 3));
        assert_eq!(s.message, "copied 3 notes — BASS, beats 1-2, C3-G3");
        // Its top left corner on beat 3, a fourth up.
        s.roll.cursor = Some((8, 48));
        s.run(Command::Paste);
        let beat_3: Vec<_> = notes(&s).into_iter().filter(|n| n.0 == 2).collect();
        assert_eq!(beat_3, [(2, 0, -7), (2, 0, -3), (2, 2, 0)]);
        assert_eq!(s.roll_zone().map(|z| (z.low_key(), z.high_key())), Some((-7, 0)), "the zone shows the paste");
        s.run(Command::Undo);
        assert_eq!(notes(&s).len(), 4, "one undo step");
    }

    #[test]
    fn cut_and_delete_clear_the_zone_in_one_undo_step() {
        let mut s = session();
        draw_zone(&mut s, (0, 36), (7, 38));
        s.run(Command::Cut);
        assert_eq!(notes(&s), [(0, 0, -8), (0, 2, -5)], "C and D cut");
        s.run(Command::Undo);
        assert_eq!(notes(&s).len(), 4);
        draw_zone(&mut s, (0, 40), (3, 43));
        s.roll_delete();
        assert_eq!(notes(&s), [(0, 0, -12), (1, 0, -10)], "E and G deleted");
        s.run(Command::Undo);
        assert_eq!(notes(&s).len(), 4);
    }

    #[test]
    fn without_a_zone_the_selected_note_is_copied() {
        let mut s = session();
        let (x, y) = cell(&s, 4, 38);
        s.roll_click(SIZE, x, y, Button::Left);
        s.mouse_up();
        assert_eq!(s.selection.selected, Some((1, 3)), "D, selected");
        s.run(Command::CopyStep);
        s.roll.cursor = Some((12, 40));
        s.run(Command::Paste);
        assert!(notes(&s).contains(&(3, 0, -8)), "D pasted as E on beat 4");
        // Notes of the grid do not paste in the roll, nor the roll's in the grid.
        s.selection.clipboard = Some(Clipboard::Step(Vec::new()));
        s.run(Command::Paste);
        assert_eq!(s.message, "notes copied in the grid paste in the grid");
    }

    #[test]
    fn a_click_escape_or_another_track_leaves_the_zone() {
        let mut s = session();
        draw_zone(&mut s, (0, 36), (3, 43));
        s.roll_escape();
        assert_eq!(s.roll_zone(), None);
        assert!(s.piano_roll_open(), "Esc first leaves the zone, not the roll");
        draw_zone(&mut s, (0, 36), (3, 43));
        let (x, y) = cell(&s, 6, 39);
        s.roll_click(SIZE, x, y, Button::Left);
        assert_eq!(s.roll_zone(), None);
        draw_zone(&mut s, (0, 36), (3, 43));
        s.select_roll_track(0);
        assert_eq!(s.selection.roll_zone, None);
    }

    #[test]
    fn a_drag_past_the_grid_stops_at_its_edge() {
        let mut s = session();
        let (x0, y0) = cell(&s, 0, 40);
        assert!(s.roll_shift_press(SIZE, x0, y0));
        assert!(s.mouse_move(SIZE, 5000, 5000, true));
        let zone = s.roll_zone().expect("a zone");
        let layout = s.roll_layout(SIZE);
        let view = s.roll_view(&layout).unwrap();
        let span = view.zone.unwrap();
        assert_eq!((span.start_step, span.end_step, span.high_row), (0, 16, 40), "the page's last step");
        assert_eq!(span.low_row, view.top_row - layout.visible_rows() + 1, "the lowest row shown");
        assert_eq!(zone.end_units(), 4 * ordrumbox_logic::block::BEAT_UNITS);
    }

    #[test]
    fn a_plain_drag_from_an_empty_cell_draws_a_zone_and_a_click_adds_a_note() {
        let mut s = session();
        let (x0, y0) = cell(&s, 0, 35);
        let (x1, y1) = cell(&s, 7, 44);
        assert!(s.roll_click(SIZE, x0, y0, Button::Left));
        s.mouse_move(SIZE, x1, y1, true);
        s.mouse_up();
        assert!(s.roll_zone().is_some());
        assert_eq!(notes(&s).len(), 4, "a drag adds no note");
        let (x, y) = cell(&s, 9, 45);
        s.roll_click(SIZE, x, y, Button::Left);
        s.mouse_up();
        assert_eq!(s.roll_zone(), None);
        assert_eq!(notes(&s).len(), 5, "a click adds one");
    }

    #[test]
    fn dragging_a_note_of_the_zone_moves_all_its_notes_in_one_undo_step() {
        let mut s = session();
        draw_zone(&mut s, (0, 36), (3, 43));
        let (x0, y0) = cell(&s, 0, 36);
        let (x1, y1) = cell(&s, 4, 38);
        assert!(s.roll_click(SIZE, x0, y0, Button::Left));
        s.mouse_move(SIZE, x1, y1, true);
        s.mouse_up();
        // C, E, G a beat later and two semitones up, on top of D, which they replace.
        assert_eq!(notes(&s), [(1, 0, -10), (1, 0, -6), (1, 2, -3)]);
        s.run(Command::Undo);
        assert_eq!(notes(&s), [(0, 0, -12), (0, 0, -8), (0, 2, -5), (1, 0, -10)]);
    }

    #[test]
    fn changing_the_view_while_moving_the_zone_drops_the_move() {
        let mut s = session();
        draw_zone(&mut s, (0, 36), (3, 43));
        let zone = s.roll_zone();
        let (x0, y0) = cell(&s, 0, 36);
        let (x1, y1) = cell(&s, 4, 38);
        assert!(s.roll_click(SIZE, x0, y0, Button::Left));
        s.mouse_move(SIZE, x1, y1, true);
        s.toggle_song_view();
        // The press is gone, the zone back where it was.
        assert_eq!((s.roll.gesture(), s.selection.roll_zone), (None, zone));
        s.mouse_move(SIZE, x0, y0, true);
        s.mouse_up();
        assert_eq!(notes(&s), [(0, 0, -12), (0, 0, -8), (0, 2, -5), (1, 0, -10)], "nothing moved");
    }

    #[test]
    fn quantize_takes_the_zone_of_the_roll_shown() {
        let mut s = session();
        let shifts = |s: &Session| s.track(1).unwrap().notes.iter().map(|n| n.shift_steps).collect::<Vec<_>>();
        for n in 0..4 {
            assert!(s.editor.update_note(0, 1, n, &[("shiftSteps", 0.3.into())], None, UndoStep::Own));
        }
        // C and E of the first step, not G nor D.
        draw_zone(&mut s, (0, 36), (0, 40));
        s.run(Command::Quantize);
        s.overlay_key(OverlayKey::Move(3));
        s.overlay_key(OverlayKey::Enter);
        assert_eq!(shifts(&s), [0.0, 0.0, 0.3, 0.3], "{}", s.message);
        s.selection.roll_zone = None;
        s.selection.cursor = Some(StepAt { track: 1, ..StepAt::FIRST });
        s.run(Command::Quantize);
        s.overlay_key(OverlayKey::Move(3));
        s.overlay_key(OverlayKey::Enter);
        assert_eq!(shifts(&s), [0.0; 4], "without a zone, the track of the roll: {}", s.message);
    }
}
