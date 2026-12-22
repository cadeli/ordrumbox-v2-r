use super::*;
use crate::test_support::{SIZE, click};
use crate::ui_input::{Button, PointerShape};
use ordrumbox_core::Library;
use ordrumbox_core::midi_keys::MIDDLE_C;

/// The Chords tab open on a track of a pattern in E minor, its cursor on the second beat.
fn session() -> Session {
    let json =
        r#"{"patterns":[{"name":"p","beatCount":4,"autoKeyOffset":4,"tracks":[{"name":"PIANO"},{"name":"PAD"}]}]}"#;
    let mut s = Session::for_tests(Library::parse(json).unwrap().0);
    s.set_size(SIZE);
    s.editors.tab = EditorTab::Chords;
    s.select_cell(StepAt { track: 0, beat: 1, step: 0 }, None);
    let scales = r#"{"natural minor":{"scaleSteps":[0,2,3,5,7,8,10]}}"#;
    s.generators.scales = ordrumbox_core::Scales::from_json(&ordrumbox_core::json::parse(scales).unwrap()).0;
    s
}

fn rect(s: &Session, control: ChordControl) -> Rect {
    let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
    panel::find(&items, Id::Chord(control)).expect("the control").rect
}

/// The middle of slice `i`.
fn slice(s: &Session, i: usize) -> (i32, i32) {
    ChordWheel::new(rect(s, ChordControl::Wheel), SIZE.2).slice_center(i)
}

/// The notes of track `t`: beat, step, MIDI key, length.
fn notes(s: &Session, t: usize) -> Vec<(i32, i32, i32, f64)> {
    let track = s.track(t).unwrap();
    track
        .notes
        .iter()
        .map(|n| (n.beat, n.step, (MIDDLE_C + track.transpose + n.pitch) as i32, n.length_steps))
        .collect()
}

/// Slice `i` dragged to `to`, the button still down.
fn drag(s: &mut Session, i: usize, to: (i32, i32)) {
    let from = slice(s, i);
    assert!(s.mouse_down(SIZE, from.0, from.1, Button::Left, false));
    assert!(s.mouse_move(SIZE, to.0, to.1, false));
}

#[test]
fn a_click_chooses_a_chord_and_writes_nothing() {
    let mut s = session();
    assert_eq!(s.chords_view().map(|view| view.key), Some("E minor".into()));
    let (x, y) = slice(&s, 3);
    s.control_hover(SIZE, x, y);
    assert!(s.is_over_chord());
    assert_eq!(s.pointer_shape(SIZE, x, y), PointerShape::Move);
    click(&mut s, x, y);
    s.mouse_up();
    assert_eq!(s.message, "Am7: A3 C4 E4 G4");
    assert!(s.is_chord_heard());
    assert!(notes(&s, 0).is_empty());
    assert_eq!(s.editor.history().undo_len(), 0);
}

#[test]
fn the_button_adds_the_chord_at_the_cursor_which_goes_on() {
    let mut s = session();
    s.set_chord_length("2 beats");
    let (x, y) = rect(&s, ChordControl::NoteCount(3)).center();
    click(&mut s, x, y);
    s.mouse_up();
    let (x, y) = rect(&s, ChordControl::Add).center();
    click(&mut s, x, y);
    assert_eq!(notes(&s, 0), [(1, 0, 64, 8.0), (1, 0, 67, 8.0), (1, 0, 71, 8.0)]);
    assert_eq!(s.editor.history().next_undo(), Some("Add Em chord on PIANO in \"p\""));
    assert_eq!(s.selection.cursor, Some(StepAt { track: 0, beat: 3, step: 0 }));
    // Enter on the wheel, after an arrow: the next chord, there, and the cursor round to the first beat but one.
    assert!(s.chord_wheel_key(PanelKey::Left));
    assert!(s.chord_wheel_key(PanelKey::Enter));
    assert_eq!(notes(&s, 0)[3..], [(3, 0, 62, 8.0), (3, 0, 66, 8.0), (3, 0, 69, 8.0)]);
    assert_eq!(s.selection.cursor, Some(StepAt { track: 0, beat: 1, step: 0 }));
    s.undo();
    s.undo();
    assert!(notes(&s, 0).is_empty(), "a chord is one undo step");
}

#[test]
fn a_chord_dragged_to_the_grid_goes_on_the_track_there() {
    let mut s = session();
    let track = s.track(1).unwrap();
    let to = s.grid_layout(SIZE).unwrap().cell_rect(1, 2, 0, track).unwrap().center();
    drag(&mut s, 0, to);
    let preview = s.chord_preview().expect("shown before it is written");
    assert_eq!(preview.pattern.tracks[1].notes.len(), 4);
    assert!(notes(&s, 1).is_empty());
    s.mouse_up();
    assert_eq!(notes(&s, 1), [(2, 0, 64, 4.0), (2, 0, 67, 4.0), (2, 0, 71, 4.0), (2, 0, 74, 4.0)]);
    assert!(s.chord_preview().is_none());
    // Let go off the steps: nothing.
    drag(&mut s, 0, (2, 2));
    s.mouse_up();
    assert_eq!(s.editor.history().undo_len(), 1);
}

#[test]
fn a_chord_dragged_to_the_piano_roll_takes_the_octave_there() {
    let mut s = session();
    s.toggle_piano_roll();
    let layout = s.roll_layout(SIZE);
    let grid = layout.grid;
    // The lowest row in sight, on the first step.
    let to = (grid.x + 2, grid.bottom() - 3);
    let spot = layout.spot_at(&s.roll_view(&layout).unwrap(), to.0, to.1);
    let Some(RollSpot::Cell { step: 0, row }) = spot else { panic!("a cell: {spot:?}") };
    drag(&mut s, 0, to);
    s.mouse_up();
    let written = notes(&s, 0);
    assert_eq!((written.len(), written[0].0, written[0].2 % 12), (4, 0, 4), "Em7 on the first beat");
    assert!((written[0].2 - row_midi(row)).abs() <= 6, "its root near the pointer: {written:?}, {}", row_midi(row));
}

#[test]
fn a_double_click_adds_the_chord() {
    let mut s = session();
    let (x, y) = slice(&s, 5);
    for _ in 0..2 {
        click(&mut s, x, y);
        s.mouse_up();
    }
    assert_eq!(notes(&s, 0).first(), Some(&(1, 0, 60, 4.0)));
    assert_eq!(notes(&s, 0).len(), 4, "once");
}
