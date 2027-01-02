use super::*;
use crate::overlay_key::OverlayKey;
use ordrumbox_core::Library;

use crate::test_support::{SIZE, choose};

fn session() -> Session {
    session_with_pitch(3.0)
}

/// The test session, BASS's note at `pitch`.
fn session_with_pitch(pitch: f64) -> Session {
    let (library, _) = Library::parse(&format!(
        r#"{{"patterns":[{{"name":"p","beatCount":8,"tracks":[{{"name":"KICK","notes":[{{}}]}},
                {{"name":"BASS","pitch":-12,"beatCount":8,"notes":[{{"beat":1,"pitch":{pitch}}}]}}]}}]}}"#
    ))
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

fn notes(s: &Session) -> Vec<(i32, i32, f64, f64)> {
    s.track(1).unwrap().notes.iter().map(|n| (n.beat, n.step, n.pitch, n.velocity)).collect()
}

#[test]
fn clicks_add_and_select() {
    let mut s = session();
    // BASS's note: beat 1 (step 4), pitch 3 on a track an octave down: MIDI 51, row 39.
    let (x, y) = cell(&s, 4, 39);
    assert!(s.roll_click(SIZE, x, y, Button::Left));
    s.mouse_up();
    assert_eq!(s.selection.selected, Some((1, 0)));
    // An empty cell: a note there, selected.
    let (x, y) = cell(&s, 6, 41);
    s.roll_click(SIZE, x, y, Button::Left);
    assert_eq!(notes(&s).len(), 1, "a note is added once the click is over");
    s.mouse_up();
    assert_eq!(notes(&s)[1], (1, 2, 5.0, 0.8));
    assert_eq!(s.selection.selected, Some((1, 1)));
    // A click right after, on the note just added: it stays, selected.
    s.mouse_up();
    s.roll_click(SIZE, x, y, Button::Left);
    s.mouse_up();
    assert_eq!((notes(&s).len(), s.selection.selected), (2, Some((1, 1))));
}

#[test]
fn a_fractional_pitch_is_found_on_its_row() {
    let mut s = session_with_pitch(3.4);
    // Drawn on row 39 (MIDI 51.4 rounds to 51): a click there selects it, adds nothing.
    let (x, y) = cell(&s, 4, 39);
    s.roll_click(SIZE, x, y, Button::Left);
    s.mouse_up();
    assert_eq!((notes(&s).len(), s.selection.selected), (1, Some((1, 0))));
}

#[test]
fn keys_move_the_cursor_and_edit() {
    let mut s = session();
    s.roll_move_cursor(Move::Right);
    assert_eq!(s.roll.cursor(), Some((1, ROLL_KEY_COUNT - 1 - ROLL_KEY_COUNT / 2)));
    s.roll_enter();
    assert_eq!(notes(&s).len(), 2);
    s.roll_nudge(Move::Up);
    assert_eq!(notes(&s)[1].2, 13.0, "Alt+Up: a semitone up");
    s.roll_nudge(Move::Right);
    assert_eq!(notes(&s)[1], (0, 2, 13.0, 0.8), "Alt+Right: one step later");
    s.roll_delete();
    assert_eq!(notes(&s).len(), 1);
    // Left from step 0 wraps to the last step, on page 2.
    s.roll.set_cursor((0, 40));
    s.roll_move_cursor(Move::Left);
    assert_eq!((s.roll.cursor(), s.roll.window().first()), (Some((31, 40)), 4));
}

#[test]
fn up_and_down_without_a_cursor_start_from_the_middle_of_the_keyboard() {
    let middle = ROLL_KEY_COUNT - 1 - ROLL_KEY_COUNT / 2;
    let mut s = session();
    s.roll_move_cursor(Move::Up);
    assert_eq!(s.roll.cursor(), Some((0, middle + 1)), "a key above the middle, not the lowest");
    let mut s = session();
    s.roll_move_cursor(Move::Down);
    assert_eq!(s.roll.cursor(), Some((0, middle - 1)), "a key below the middle, not the highest");
}

#[test]
fn menus_write_chords_and_progressions() {
    let mut s = session();
    let (x, y) = cell(&s, 0, 36);
    s.roll_click(SIZE, x, y, Button::Right);
    s.pick_labelled("Add chord >");
    s.pick_labelled("major");
    assert_eq!(&notes(&s)[1..], [(0, 0, 0.0, 0.8), (0, 0, 4.0, 0.8), (0, 0, 7.0, 0.8)]);
    assert_eq!(s.message, "added major chord (3 notes) on BASS at beat 1.1");
    s.roll_click(SIZE, x, y, Button::Right);
    s.pick_labelled("Add chord >");
    s.pick_labelled("major");
    assert_eq!(s.message, "chord already present");
    // The keyboard at C3 (the track's 0): I-V-vi-IV over 8 beats.
    let layout = s.roll_layout(SIZE);
    s.roll_click(SIZE, layout.keys.x + 4, y, Button::Right);
    choose(&mut s, 1);
    let pitches: Vec<(i32, f64)> = notes(&s).iter().map(|n| (n.0, n.2)).collect();
    assert_eq!(pitches, [(0, 0.0), (0, 4.0), (0, 7.0), (4, 7.0), (4, 11.0), (4, 14.0)]);
    // The next one is the next progression.
    s.roll_click(SIZE, layout.keys.x + 4, y, Button::Right);
    assert!(s.chrome.widgets.dropdown().unwrap().title().unwrap().ends_with("I-vi-IV-V"));
    choose(&mut s, 0); // Clear all
    s.overlay_key(OverlayKey::Enter);
    assert!(notes(&s).is_empty());
}
