//! Where the keyboard edits: the cursor stays in the pattern shown, follows
//! the note it moves, and a zone grows from the step last clicked.

use ordrumbox_core::Library;
use ordrumbox_logic::block::StepAt;

use super::super::Session;
use crate::session::session_types::Move;
use crate::test_support::SIZE;

fn session(library: &str) -> Session {
    let mut s = Session::for_tests(Library::parse(library).unwrap().0);
    s.set_size(SIZE);
    s.editor.set_clock(Some(0.0));
    s
}

fn pattern(beat_count: i32, notes: &str) -> String {
    format!(
        r#"{{"patterns":[{{"name":"p","beatCount":{beat_count},"tracks":[{{"name":"KICK","notes":[{notes}]}}]}}]}}"#
    )
}

fn places(s: &Session) -> Vec<(i32, i32)> {
    s.track(0).unwrap().notes.iter().map(|n| (n.beat, n.step)).collect()
}

#[test]
fn enter_after_the_pattern_got_shorter_adds_the_note_inside_it() {
    let mut s = session(&pattern(4, ""));
    s.set_length(8);
    s.selection.cursor = Some(StepAt { track: 0, beat: 7, step: 2 });
    s.undo();
    s.enter();
    assert_eq!(places(&s), [(3, 2)]);
}

#[test]
fn enter_in_the_roll_after_the_pattern_got_shorter_adds_the_note_inside_it() {
    let mut s = session(&pattern(8, ""));
    s.toggle_piano_roll();
    s.roll_cursor_to(30);
    s.set_length(4);
    s.roll_enter();
    assert_eq!(places(&s), [(3, 3)]);
}

#[test]
fn delete_after_a_note_moved_by_the_keyboard_deletes_that_note() {
    let mut s = session(&pattern(4, r#"{"beat":1}"#));
    s.selection.cursor = Some(StepAt { track: 0, beat: 1, step: 0 });
    s.selection.selected = Some((0, 0));
    s.nudge(Move::Right);
    assert_eq!((places(&s), s.selection.cursor), (vec![(1, 1)], Some(StepAt { track: 0, beat: 1, step: 1 })));
    s.delete_step();
    assert_eq!(places(&s), []);
}

#[test]
fn a_zone_grows_from_the_step_clicked_last() {
    let mut s = session(&pattern(4, ""));
    let press = |s: &mut Session, beat: i32| {
        let rect = s.grid_layout(SIZE).unwrap().cell_rect(0, beat, 0, s.track(0).unwrap()).unwrap();
        let (x, y) = rect.center();
        assert!(s.grid_press(SIZE, x, y));
        s.mouse_up();
    };
    press(&mut s, 0);
    s.extend_zone(Move::Right);
    press(&mut s, 2);
    assert_eq!(s.selection.zone, None);
    s.extend_zone(Move::Right);
    let zone = s.selection.zone.unwrap();
    assert_eq!(zone.start_units, 2 * ordrumbox_logic::block::BEAT_UNITS, "from the second click");
}

#[test]
fn a_note_dragged_past_the_end_of_its_track_says_so() {
    let mut s =
        session(r#"{"patterns":[{"name":"p","beatCount":8,"tracks":[{"name":"KICK","beatCount":4,"notes":[{}]}]}]}"#);
    let moved = s.editor.move_note(0, (0, 0), StepAt { track: 0, beat: 6, step: 0 });
    assert_eq!(moved, Err("the track KICK ends before that step".to_owned()));
}
