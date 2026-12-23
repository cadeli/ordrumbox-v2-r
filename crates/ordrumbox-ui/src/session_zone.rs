//! A zone of the pattern grid, drawn with Shift+drag from a step: its rows
//! and its time, on the page shown. Ctrl+C copies its notes, Ctrl+X cuts
//! them, Delete clears them; Ctrl+V pastes them row by row from the cursor,
//! replacing what was under them. Each edit is one undo step.

use crate::scale::Scale;
use ordrumbox_core::num;
use ordrumbox_logic::block::{BEAT_UNITS, Block, StepAt, Zone};

use super::session_chrome::GridHold;
use super::session_labels::{ZoneEdit, placed_message, zone_message};
use super::session_selection::Clipboard;
use super::session_types::Move;
use super::{CopyScope, Session};
use crate::gesture::is_drag_start;

/// A Shift+press on a step that may become a zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ZoneDrag {
    /// The step pressed: a corner of the zone.
    anchor: StepAt,
    press: (i32, i32),
    /// The pointer has really moved: this is no longer a click.
    is_started: bool,
    /// An empty step was pressed: let go without a drag, it adds a note.
    adds_note: bool,
    /// What it was pressed on; another edit cancels the drag.
    revision: u64,
}

impl Session {
    /// A Shift+press on step `step` of track `t`, at `(x, y)`.
    pub fn press_zone_drag(&mut self, t: usize, beat: i32, step: i32, x: i32, y: i32) {
        self.selection.drop_grid_zone();
        let anchor = StepAt { track: t, beat, step };
        let revision = self.editor.revision();
        let drag = ZoneDrag { anchor, press: (x, y), is_started: false, adds_note: false, revision };
        self.chrome.grid_hold = Some(GridHold::Zone(drag));
    }

    /// The step pressed gets a note when it is let go without a drag.
    pub(super) fn zone_drag_adds_note(&mut self) {
        let Some(GridHold::Zone(drag)) = &mut self.chrome.grid_hold else { return };
        drag.adds_note = true;
        let at = drag.anchor;
        self.select_cell(at, None);
    }

    /// The press on a step ended: without a drag, an empty one gets its note.
    pub(super) fn zone_release(&mut self, drag: ZoneDrag) {
        if drag.adds_note && !drag.is_started && drag.revision == self.editor.revision() {
            self.grid_add_note(drag.anchor);
        }
    }

    /// The mouse moved with a step Shift+pressed: the zone from it to the
    /// step under the mouse (the nearest of the page); whether to redraw.
    pub(super) fn zone_drag_move(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(GridHold::Zone(drag)) = &mut self.chrome.grid_hold else { return false };
        if drag.revision != self.editor.revision() {
            self.chrome.grid_hold = None;
            return false;
        }
        drag.is_started |= is_drag_start(drag.press, x, y);
        let drag = *drag;
        if !drag.is_started {
            return false;
        }
        let Some(pattern) = self.pattern() else { return false };
        let Some((track, beat, step)) = self.grid_layout(size).and_then(|l| l.nearest_cell(pattern, x, y)) else {
            return false;
        };
        let zone = Zone::between(pattern, drag.anchor, StepAt { track, beat, step });
        let changed = zone != self.selection.zone;
        self.selection.zone = zone;
        // The zone, not a note, is what the edits take.
        self.selection.selected = None;
        changed
    }

    /// Ctrl+A: the whole pattern as a zone: every track, every beat.
    pub fn select_all(&mut self) {
        let Some(pattern) = self.pattern() else { return };
        let Some(zone) = Zone::whole(pattern) else {
            self.message = "no track to select".into();
            return;
        };
        self.selection.zone = Some(zone);
        self.selection.zone_anchor = Some(StepAt::FIRST);
        self.selection.selected = None;
        self.message = format!("selected all: {}", zone_label(&zone));
    }

    /// Shift+arrows: the zone grows by a step or a row from the cursor, which
    /// moves with its far corner; the corner it started from stays.
    pub fn extend_zone(&mut self, direction: Move) {
        let Some(cursor) = self.selection.cursor.or_else(|| self.first_step()) else { return };
        let anchor = self.selection.zone_anchor.unwrap_or(cursor);
        self.selection.cursor = Some(cursor);
        self.move_cursor(direction);
        self.selection.zone_anchor = Some(anchor);
        self.selection.selected = None;
        if let Some(head) = self.selection.cursor {
            self.zone_to(anchor, head);
        }
    }

    /// Ctrl+click on a step: the zone grows to take it in, from the zone's
    /// anchor, else from the cursor.
    pub fn extend_zone_to(&mut self, t: usize, beat: i32, step: i32) {
        let head = StepAt { track: t, beat, step };
        let anchor = self.selection.zone_anchor.or(self.selection.cursor);
        let anchor = anchor.unwrap_or(head);
        self.select_cell(head, None);
        self.selection.zone_anchor = Some(anchor);
        self.zone_to(anchor, head);
    }

    fn zone_to(&mut self, anchor: StepAt, head: StepAt) {
        let Some(pattern) = self.pattern() else { return };
        let zone = Zone::between(pattern, anchor, head);
        self.message = zone.as_ref().map_or_else(String::new, zone_label);
        self.selection.zone = zone;
    }

    fn first_step(&self) -> Option<StepAt> {
        self.pattern().filter(|p| !p.tracks.is_empty()).map(|_| StepAt::FIRST)
    }

    /// Ctrl+C on a zone: its notes.
    pub(super) fn copy_zone(&mut self, zone: &Zone) {
        let Some(pattern) = self.pattern() else { return };
        let block = Block::copy(pattern, zone);
        self.message = zone_message(ZoneEdit::Copied, block.note_count(), &zone_label(zone));
        self.selection.clipboard = Some(Clipboard::Block(block));
    }

    /// Ctrl+X: the zone's notes copied and cleared, else the cursor step's.
    pub fn cut(&mut self) {
        if self.piano_roll_open() {
            self.roll_cut();
        } else if let Some(zone) = self.selection.zone {
            self.cut_zone(&zone);
        } else if self.selection.cursor.is_some() {
            self.copy(CopyScope::Step);
            self.delete_step();
        }
    }

    /// Ctrl+X on a zone: its notes copied and cleared.
    pub(super) fn cut_zone(&mut self, zone: &Zone) {
        self.copy_zone(zone);
        self.undoable(|s| s.delete_zone_now(zone));
    }

    /// Delete on a zone: its notes cleared.
    pub(super) fn delete_zone(&mut self, zone: &Zone) {
        self.undoable(|s| s.delete_zone_now(zone));
    }

    fn delete_zone_now(&mut self, zone: &Zone) {
        let removed = self.editor.delete_zone(self.pattern_index, zone);
        if removed > 0 {
            self.edited();
        }
        self.selection.selected = None;
        self.message = zone_message(ZoneEdit::Deleted, removed, &zone_label(zone));
    }

    /// Ctrl+V with a zone copied: its rows from the cursor's track down, its
    /// start at the cursor step's. The zone then shows where they went.
    pub(super) fn paste_block(&mut self, block: &Block) {
        let at = self.selection.cursor.unwrap_or(StepAt::FIRST);
        let pasted = self.editor.paste_block(self.pattern_index, at, block);
        if pasted.placed > 0 || pasted.zone.is_some() {
            self.edited();
        }
        self.selection.put_cursor(at);
        self.selection.zone = pasted.zone;
        self.message = placed_message(ZoneEdit::Pasted, pasted.placed, pasted.dropped, "past the pattern");
    }
}

/// `tracks 1-3, beats 2-4.2`: the rows and the time of a zone.
pub(super) fn zone_label(zone: &Zone) -> String {
    let tracks = if zone.first_track == zone.last_track {
        format!("track {}", zone.first_track + 1)
    } else {
        format!("tracks {}-{}", zone.first_track + 1, zone.last_track + 1)
    };
    format!("{tracks}, {}", beats_label(zone.start_units, zone.end_units))
}

/// `beats 2-4.2`: the time from `start_units` to `end_units`.
pub(super) fn beats_label(start_units: i64, end_units: i64) -> String {
    // A pattern's units are far under 2^53: the conversion is exact.
    let beats = |units: i64| num::round2(units as f64 / BEAT_UNITS as f64 + 1.0);
    format!("beats {}-{}", beats(start_units), beats(end_units))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::session::session_selection::NoteFocus;
    use crate::ui::Ui;
    use crate::ui_input::{Button, Key, KeyEvent, Modifiers};
    use crate::view::Spot;
    use ordrumbox_core::Library;

    use crate::test_support::SIZE;

    /// KICK on every beat, SNARE on beats 2 and 4, HAT empty.
    fn session() -> Session {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","tracks":[
                {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]},
                {"name":"SNARE","notes":[{"beat":1},{"beat":3}]},
                {"name":"HAT"}]}]}"#,
        )
        .unwrap();
        let mut session = Session::for_tests(library);
        session.set_size(SIZE);
        session
    }

    /// How many notes the block copied holds, if one is.
    fn copied_notes(s: &Session) -> Option<usize> {
        match &s.selection.clipboard {
            Some(Clipboard::Block(b)) => Some(b.note_count()),
            _ => None,
        }
    }

    /// The centre of a step's cell in a window of `size`.
    fn centre(s: &Session, size: (i32, i32, Scale), t: usize, beat: i32, step: i32) -> (i32, i32) {
        let pattern = s.pattern().unwrap();
        let r = s.grid_layout(size).unwrap().cell_rect(t, beat, step, &pattern.tracks[t]).unwrap();
        r.center()
    }

    /// The session in a window of the layout's size, driven by its input.
    fn ui() -> (Ui, (i32, i32, Scale)) {
        let mut ui = Ui::new(session());
        let (w, h) = ui.needed_size();
        ui.set_size(w, h, Scale::ONE);
        (ui, (w, h, Scale::ONE))
    }

    /// The pointer on a step's cell.
    fn point(ui: &mut Ui, size: (i32, i32, Scale), (t, beat, step): (usize, i32, i32)) {
        let (x, y) = centre(&ui.session, size, t, beat, step);
        ui.pointer_moved(f64::from(x), f64::from(y));
    }

    /// Shift+drag with the mouse from one step to another.
    fn drag_zone(ui: &mut Ui, size: (i32, i32, Scale), from: (usize, i32, i32), to: (usize, i32, i32)) {
        ui.set_modifiers(Modifiers::SHIFT);
        point(ui, size, from);
        assert!(ui.pointer_pressed(Button::Left));
        point(ui, size, to);
        ui.pointer_released(Button::Left);
        ui.set_modifiers(Modifiers::default());
    }

    /// A key pressed with `modifiers` held.
    fn press(ui: &mut Ui, modifiers: Modifiers, key: Key) {
        ui.set_modifiers(modifiers);
        let event = KeyEvent { key, pressed: true, repeat: false, text: None, unmodified: None };
        assert!(ui.key(&event), "{key:?} taken");
        ui.set_modifiers(Modifiers::default());
    }

    fn labels(s: &Session) -> Vec<String> {
        s.chrome.widgets.dropdown().map(|d| d.labels().to_vec()).unwrap_or_default()
    }

    /// Shift+drag from one step to another.
    fn draw_zone(s: &mut Session, from: (usize, i32, i32), to: (usize, i32, i32)) {
        let (x0, y0) = centre(s, SIZE, from.0, from.1, from.2);
        let (x1, y1) = centre(s, SIZE, to.0, to.1, to.2);
        s.select_step_note(from.0, from.1, from.2);
        s.press_zone_drag(from.0, from.1, from.2, x0, y0);
        s.mouse_move(SIZE, x1, y1, true);
        s.mouse_up();
    }

    fn beats(s: &Session, t: usize) -> Vec<i32> {
        let mut beats: Vec<i32> = s.pattern().unwrap().tracks[t].notes.iter().map(|n| n.beat).collect();
        beats.sort_unstable();
        beats
    }

    #[test]
    fn a_shift_click_without_moving_draws_no_zone() {
        let mut s = session();
        let (x, y) = centre(&s, SIZE, 0, 1, 0);
        s.select_step_note(0, 1, 0);
        s.press_zone_drag(0, 1, 0, x, y);
        assert!(!s.mouse_move(SIZE, x + 1, y + 1, true), "a small move is still a click");
        s.mouse_up();
        assert_eq!(s.selection.zone, None);
        assert!(s.selection.selected.is_some(), "the note stays selected");
    }

    #[test]
    fn a_shift_press_selects_the_step_s_track() {
        let mut s = session();
        let (x, y) = centre(&s, SIZE, 1, 2, 0);
        s.click(Spot::Name(0));
        assert!(s.grid_shift_press(SIZE, x, y));
        assert_eq!(s.selection.cursor, Some(StepAt { track: 1, beat: 2, step: 0 }));
        assert_eq!(s.selection.note_focus, Some(NoteFocus::Step { track: 1, beat: 2, step: 0 }));
        assert_eq!(s.editor_track(), Some(1));
        s.mouse_up();
    }

    #[test]
    fn copy_and_paste_a_zone_row_by_row() {
        let mut s = session();
        // KICK and SNARE, beats 1 and 2.
        draw_zone(&mut s, (0, 0, 0), (1, 1, 3));
        let zone = s.selection.zone.expect("a zone");
        assert_eq!((zone.first_track, zone.last_track), (0, 1));
        s.run(Command::CopyStep);
        assert!(copied_notes(&s) == Some(3));
        // Pasted from SNARE's beat 3: the KICK row on SNARE, the SNARE row on HAT.
        s.click(Spot::Name(1));
        s.selection.put_cursor(StepAt { track: 1, beat: 2, step: 0 });
        s.run(Command::Paste);
        assert_eq!(beats(&s, 0), [0, 1, 2, 3], "KICK unchanged");
        assert_eq!(beats(&s, 1), [1, 2, 3], "beat 4 replaced by beat 2's note");
        assert_eq!(beats(&s, 2), [3]);
        let pasted = s.selection.zone.expect("the zone shows the pasted notes");
        assert_eq!((pasted.first_track, pasted.last_track), (1, 2));
        s.run(Command::Undo);
        assert_eq!(beats(&s, 1), [1, 3], "one undo step");
        assert_eq!(beats(&s, 2), Vec::<i32>::new());
    }

    #[test]
    fn cut_and_delete_clear_the_zone_in_one_undo_step() {
        let mut s = session();
        draw_zone(&mut s, (1, 3, 3), (0, 1, 0));
        s.run(Command::Cut);
        assert_eq!(beats(&s, 0), [0]);
        assert_eq!(beats(&s, 1), Vec::<i32>::new());
        assert!(copied_notes(&s) == Some(5));
        s.run(Command::Undo);
        assert_eq!(beats(&s, 0), [0, 1, 2, 3]);
        assert_eq!(beats(&s, 1), [1, 3]);
        draw_zone(&mut s, (0, 2, 0), (0, 3, 0));
        s.delete_step();
        assert_eq!(beats(&s, 0), [0, 1]);
        s.run(Command::Undo);
        assert_eq!(beats(&s, 0), [0, 1, 2, 3]);
    }

    #[test]
    fn a_click_or_escape_leaves_the_zone() {
        let mut s = session();
        draw_zone(&mut s, (0, 0, 0), (1, 1, 0));
        s.deselect();
        assert_eq!(s.selection.zone, None);
        draw_zone(&mut s, (0, 0, 0), (1, 1, 0));
        s.click(Spot::Cell { track: 2, beat: 0, step: 0 });
        assert_eq!(s.selection.zone, None);
    }

    #[test]
    fn a_drag_past_the_grid_stops_at_its_edge() {
        let mut s = session();
        let (x0, y0) = centre(&s, SIZE, 0, 0, 0);
        s.press_zone_drag(0, 0, 0, x0, y0);
        assert!(s.mouse_move(SIZE, 5000, 5000, true));
        let zone = s.selection.zone.expect("a zone");
        assert_eq!(zone.last_track, 2, "the last row");
        let pattern = s.pattern().unwrap();
        let (t, beat, step) = s.grid_layout(SIZE).unwrap().nearest_cell(pattern, 5000, 5000).unwrap();
        assert_eq!((t, step), (2, 3), "the last step of the last row");
        let start = StepAt::FIRST;
        assert_eq!(Some(zone), Zone::between(pattern, start, StepAt { track: t, beat, step }));
        assert_eq!(beat + 1, s.grid_layout(SIZE).unwrap().start_beat() + 4, "the page's last beat");
    }

    #[test]
    fn the_keys_copy_paste_cut_and_delete_a_zone_drawn_with_the_mouse() {
        let (mut ui, size) = ui();
        // KICK and SNARE, beats 1 and 2.
        drag_zone(&mut ui, size, (0, 0, 0), (1, 1, 3));
        let zone = ui.session.selection.zone.expect("a zone");
        assert_eq!((zone.first_track, zone.last_track), (0, 1));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('C'));
        assert!(copied_notes(&ui.session) == Some(3));
        // The arrows take the cursor to SNARE's beat 3.
        press(&mut ui, Modifiers::NONE, Key::ArrowDown);
        for _ in 0..8 {
            press(&mut ui, Modifiers::NONE, Key::ArrowRight);
        }
        assert_eq!(ui.session.selection.cursor, Some(StepAt { track: 1, beat: 2, step: 0 }));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('V'));
        assert_eq!(beats(&ui.session, 0), [0, 1, 2, 3], "KICK unchanged");
        assert_eq!(beats(&ui.session, 1), [1, 2, 3], "beat 4 replaced by beat 2's note");
        assert_eq!(beats(&ui.session, 2), [3]);
        press(&mut ui, Modifiers::CONTROL, Key::Letter('Z'));
        assert_eq!((beats(&ui.session, 1), beats(&ui.session, 2)), (vec![1, 3], vec![]), "one undo step");

        drag_zone(&mut ui, size, (1, 3, 3), (0, 1, 0));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('X'));
        assert_eq!((beats(&ui.session, 0), beats(&ui.session, 1)), (vec![0], vec![]));
        assert!(copied_notes(&ui.session) == Some(5));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('Z'));
        assert_eq!((beats(&ui.session, 0), beats(&ui.session, 1)), (vec![0, 1, 2, 3], vec![1, 3]));

        drag_zone(&mut ui, size, (0, 2, 0), (0, 3, 0));
        press(&mut ui, Modifiers::NONE, Key::Delete);
        assert_eq!(beats(&ui.session, 0), [0, 1]);
        assert!(copied_notes(&ui.session) == Some(5), "kept");
        press(&mut ui, Modifiers::CONTROL, Key::Letter('Z'));
        assert_eq!(beats(&ui.session, 0), [0, 1, 2, 3]);
    }

    #[test]
    fn the_step_menu_pastes_a_zone_on_the_step_clicked() {
        let (mut ui, size) = ui();
        drag_zone(&mut ui, size, (0, 0, 0), (1, 1, 3));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('C'));
        // A right-click on HAT's beat 3: the zone's top row goes there.
        point(&mut ui, size, (2, 2, 0));
        assert!(ui.pointer_pressed(Button::Right));
        assert_eq!(labels(&ui.session)[..3], ["Copy notes", "Paste notes", "Add random note"]);
        ui.session.pick_labelled("Paste notes");
        assert_eq!(beats(&ui.session, 2), [2, 3], "KICK's row, past HAT the SNARE row is dropped");
        assert_eq!(beats(&ui.session, 1), [1, 3], "SNARE unchanged");
        let pasted = ui.session.selection.zone.expect("the zone shows the pasted notes");
        assert_eq!((pasted.first_track, pasted.last_track), (2, 2));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('Z'));
        assert_eq!(beats(&ui.session, 2), Vec::<i32>::new(), "one undo step");
        // The block stays in the clipboard: pasted again elsewhere.
        point(&mut ui, size, (1, 2, 0));
        assert!(ui.pointer_pressed(Button::Right));
        ui.session.pick_labelled("Paste notes");
        assert_eq!((beats(&ui.session, 1), beats(&ui.session, 2)), (vec![1, 2, 3], vec![3]));
    }

    #[test]
    fn a_right_click_inside_the_zone_copies_cuts_or_deletes_all_of_it() {
        let (mut ui, size) = ui();
        drag_zone(&mut ui, size, (0, 0, 0), (1, 1, 3));
        // A right-click on a step of the zone, empty or not.
        point(&mut ui, size, (1, 0, 2));
        assert!(ui.pointer_pressed(Button::Right));
        assert_eq!(labels(&ui.session)[..4], ["Copy zone", "Cut zone", "Delete zone", "Add random note"]);
        ui.session.pick_labelled("Copy zone");
        assert!(copied_notes(&ui.session) == Some(3));
        assert!(ui.session.selection.zone.is_some(), "the zone stays");
        // Outside it, the step's own menu, with the zone to paste.
        point(&mut ui, size, (1, 2, 0));
        assert!(ui.pointer_pressed(Button::Right));
        assert_eq!(labels(&ui.session)[..3], ["Copy notes", "Paste notes", "Add random note"]);
        ui.session.pick_labelled("Paste notes");
        assert_eq!((beats(&ui.session, 1), beats(&ui.session, 2)), (vec![1, 2, 3], vec![3]));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('Z'));

        drag_zone(&mut ui, size, (0, 0, 0), (1, 1, 3));
        point(&mut ui, size, (0, 1, 0));
        assert!(ui.pointer_pressed(Button::Right));
        ui.session.pick_labelled("Cut zone");
        assert_eq!((beats(&ui.session, 0), beats(&ui.session, 1)), (vec![2, 3], vec![3]));
        assert!(copied_notes(&ui.session) == Some(3));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('Z'));
        assert_eq!((beats(&ui.session, 0), beats(&ui.session, 1)), (vec![0, 1, 2, 3], vec![1, 3]), "one undo step");

        point(&mut ui, size, (0, 0, 0));
        assert!(ui.pointer_pressed(Button::Right));
        ui.session.pick_labelled("Delete zone");
        assert_eq!((beats(&ui.session, 0), beats(&ui.session, 1)), (vec![2, 3], vec![3]));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('Z'));
        assert_eq!((beats(&ui.session, 0), beats(&ui.session, 1)), (vec![0, 1, 2, 3], vec![1, 3]), "one undo step");
    }

    fn zone_tracks_and_beats(s: &Session) -> Option<(usize, usize, i64, i64)> {
        s.selection.zone.map(|z| (z.first_track, z.last_track, z.start_units, z.end_units))
    }

    #[test]
    fn ctrl_a_selects_the_whole_pattern_and_what_the_zone_takes_follows() {
        let (mut ui, _) = ui();
        press(&mut ui, Modifiers::CONTROL, Key::Letter('A'));
        let zone = ui.session.selection.zone.expect("a zone");
        assert_eq!((zone.first_track, zone.last_track, zone.start_units), (0, 2, 0));
        assert!(ui.session.message().starts_with("selected all"), "{}", ui.session.message());
        press(&mut ui, Modifiers::CONTROL, Key::Letter('C'));
        assert!(copied_notes(&ui.session) == Some(6));
        press(&mut ui, Modifiers::NONE, Key::Delete);
        assert_eq!((beats(&ui.session, 0), beats(&ui.session, 1)), (Vec::<i32>::new(), Vec::<i32>::new()));
        press(&mut ui, Modifiers::CONTROL, Key::Letter('Z'));
        assert_eq!(beats(&ui.session, 0), [0, 1, 2, 3]);
    }

    #[test]
    fn shift_arrows_grow_the_zone_from_the_cursor_and_back_to_it() {
        let (mut ui, _) = ui();
        ui.session.click(Spot::Cell { track: 0, beat: 1, step: 0 });
        press(&mut ui, Modifiers::SHIFT, Key::ArrowRight);
        let one = zone_tracks_and_beats(&ui.session).expect("a zone");
        assert_eq!((one.0, one.1), (0, 0));
        press(&mut ui, Modifiers::SHIFT, Key::ArrowRight);
        let two = zone_tracks_and_beats(&ui.session).unwrap();
        assert_eq!(two.2, one.2, "the anchor stays");
        assert!(two.3 > one.3, "the far corner moves");
        press(&mut ui, Modifiers::SHIFT, Key::ArrowDown);
        assert_eq!(zone_tracks_and_beats(&ui.session).map(|z| (z.0, z.1)), Some((0, 1)));
        // Back over the way it came: the zone shrinks to the step.
        press(&mut ui, Modifiers::SHIFT, Key::ArrowUp);
        press(&mut ui, Modifiers::SHIFT, Key::ArrowLeft);
        press(&mut ui, Modifiers::SHIFT, Key::ArrowLeft);
        assert_eq!(zone_tracks_and_beats(&ui.session).map(|z| (z.0, z.1)), Some((0, 0)));
        // A plain arrow starts over: the next Shift+arrow grows from the new step.
        press(&mut ui, Modifiers::NONE, Key::ArrowDown);
        press(&mut ui, Modifiers::SHIFT, Key::ArrowRight);
        assert_eq!(zone_tracks_and_beats(&ui.session).map(|z| (z.0, z.1)), Some((1, 1)));
    }

    #[test]
    fn alt_arrows_nudge_the_note_and_shift_arrows_select() {
        let (mut ui, _) = ui();
        ui.session.select_step_note(0, 1, 0);
        let at =
            |s: &Session| s.pattern().unwrap().tracks[0].notes.iter().map(|n| (n.beat, n.step)).collect::<Vec<_>>();
        assert!(at(&ui.session).contains(&(1, 0)));
        press(&mut ui, Modifiers::ALT, Key::ArrowRight);
        assert!(at(&ui.session).contains(&(1, 1)), "one step later: {:?}", at(&ui.session));
        assert!(ui.session.selection.zone.is_none());
        press(&mut ui, Modifiers::SHIFT, Key::ArrowRight);
        assert!(at(&ui.session).contains(&(1, 1)), "Shift+arrow moves no note");
        assert!(ui.session.selection.zone.is_some());
    }

    #[test]
    fn ctrl_click_takes_a_step_into_the_zone() {
        let (mut ui, size) = ui();
        point(&mut ui, size, (0, 0, 0));
        ui.pointer_pressed(Button::Left);
        ui.pointer_released(Button::Left);
        let revision = ui.session.library_revision();
        ui.set_modifiers(Modifiers::CONTROL);
        point(&mut ui, size, (1, 1, 0));
        assert!(ui.pointer_pressed(Button::Left));
        ui.pointer_released(Button::Left);
        ui.set_modifiers(Modifiers::NONE);
        assert_eq!(ui.session.library_revision(), revision, "no note switched");
        assert_eq!(zone_tracks_and_beats(&ui.session).map(|z| (z.0, z.1)), Some((0, 1)));
        assert_eq!(ui.session.selection.cursor, Some(StepAt { track: 1, beat: 1, step: 0 }));
        assert_eq!(
            ui.session.selection.note_focus,
            Some(NoteFocus::Step { track: 1, beat: 1, step: 0 }),
            "the note editor follows the track clicked"
        );
        assert_eq!(ui.session.selection.selected, None, "the zone, not a note, is selected");
        assert_eq!(ui.session.editor_track(), Some(1));
        // A second Ctrl+click grows it again from the same corner.
        ui.set_modifiers(Modifiers::CONTROL);
        point(&mut ui, size, (2, 3, 0));
        ui.pointer_pressed(Button::Left);
        ui.pointer_released(Button::Left);
        ui.set_modifiers(Modifiers::NONE);
        assert_eq!(zone_tracks_and_beats(&ui.session).map(|z| (z.0, z.1)), Some((0, 2)));
        assert_eq!(ui.session.selection.cursor, Some(StepAt { track: 2, beat: 3, step: 0 }));
        assert_eq!(ui.session.editor_track(), Some(2));
    }
}
