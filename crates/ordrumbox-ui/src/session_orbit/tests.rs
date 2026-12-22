use super::*;
use crate::panel::{self, Id};
use crate::test_support::{SIZE, click as press_control};
use crate::ui_input::Button;
use ordrumbox_core::Library;

/// Orbit on a pattern of `beats`: KICK with a note on its first step and one on beat 2, SNARE empty.
fn session(beats: i32) -> Session {
    let json = format!(
        r#"{{"patterns":[{{"name":"p","beatCount":{beats},"tracks":[
            {{"name":"KICK","notes":[{{"beat":0}},{{"beat":1}}]}},{{"name":"SNARE"}}]}}]}}"#
    );
    let mut s = Session::for_tests(Library::parse(&json).unwrap().0);
    s.set_size(SIZE);
    s.toggle_orbit();
    s
}

/// The middle of step `step` of track `t`.
fn place(s: &Session, t: usize, step: i64) -> (i32, i32) {
    let layout = s.orbit_layout(SIZE).expect("Orbit");
    let (x, y) = layout.note_place((t, s.track(t).unwrap()), step, (0, 1)).expect("on the turn").center;
    (x as i32, y as i32)
}

fn click(s: &mut Session, at: (i32, i32)) {
    assert!(s.orbit_press(SIZE, at, false));
    s.mouse_up();
}

fn control(s: &Session, id: Id) -> panel::Item {
    let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
    panel::find(&items, id).unwrap_or_else(|| panic!("{id:?}")).clone()
}

/// Each note of track `t`: beat, step.
fn notes(s: &Session, t: usize) -> Vec<(i32, i32)> {
    s.track(t).unwrap().notes.iter().map(|n| (n.beat, n.step)).collect()
}

#[test]
fn a_click_on_an_empty_step_adds_a_note_in_one_undo_step() {
    let mut s = session(4);
    let at = place(&s, 1, 6);
    click(&mut s, at);
    assert_eq!(notes(&s, 1), [(1, 2)]);
    s.undo();
    assert_eq!(notes(&s, 1), []);
}

#[test]
fn a_note_is_selected_by_a_click_and_deleted_by_a_second_one() {
    let mut s = session(4);
    let at = place(&s, 0, 4);
    click(&mut s, at);
    assert_eq!(s.selection.selected, Some((0, 1)));
    assert_eq!(notes(&s, 0).len(), 2);
    click(&mut s, at);
    assert_eq!(notes(&s, 0), [(0, 0)]);
}

#[test]
fn a_note_dragged_goes_to_another_ring() {
    let mut s = session(4);
    let (from, to) = (place(&s, 0, 4), place(&s, 1, 9));
    assert!(s.orbit_press(SIZE, from, false));
    s.mouse_move(SIZE, to.0, to.1, false);
    assert_eq!(notes(&s, 0).len(), 2, "still there while it is held");
    s.mouse_up();
    assert_eq!((notes(&s, 0), notes(&s, 1)), (vec![(0, 0)], vec![(2, 1)]));
    s.undo();
    assert_eq!((notes(&s, 0).len(), notes(&s, 1).len()), (2, 0), "one step");
}

#[test]
fn shift_adds_nothing_and_a_right_click_opens_the_step_menu() {
    let mut s = session(4);
    let at = place(&s, 1, 3);
    assert!(s.orbit_press(SIZE, at, true));
    assert_eq!(notes(&s, 1), []);
    assert_eq!(s.selection.cursor, Some(StepAt { track: 1, beat: 0, step: 3 }));
    assert!(s.orbit_menu(SIZE, at.0, at.1));
    assert!(s.chrome.widgets.dropdown_mut().is_some());
}

#[test]
fn the_loop_stepper_shortens_the_ring_of_its_own_track() {
    let mut s = session(4);
    let id = Id::OrbitLoop(1);
    let before = control(&s, id);
    let [minus, ..] = panel::stepper_parts(before.rect, false, SIZE.2);
    assert!(press_control(&mut s, minus.x + 2, minus.y + 2));
    s.mouse_up();
    assert_eq!(s.track(1).unwrap().loop_steps, Some(15));
    assert_ne!(s.track(0).unwrap().loop_steps, Some(15), "the other keeps its own");
    assert_eq!(control(&s, id).rect, before.rect);
    s.undo();
    assert_ne!(s.track(1).unwrap().loop_steps, Some(15));
}

#[test]
fn the_arrows_and_the_wheel_go_through_a_long_pattern() {
    let mut s = session(20);
    let first = |s: &Session| s.orbit_layout(SIZE).unwrap().turn().first_beat;
    let next = Id::Orbit(OrbitControl::Turn(Step::Next));
    for wanted in [8, 16, 16] {
        let rect = control(&s, next).rect;
        press_control(&mut s, rect.x + 2, rect.y + 2);
        s.mouse_up();
        assert_eq!(first(&s), wanted);
    }
    let previous = control(&s, Id::Orbit(OrbitControl::Turn(Step::Previous))).rect;
    press_control(&mut s, previous.x + 2, previous.y + 2);
    assert_eq!(first(&s), 8);
    let at = place(&s, 0, 40);
    assert!(s.orbit_wheel(SIZE, at, 1, WheelMode::Plain));
    assert!(first(&s) < 8, "back");
    assert!(s.orbit_wheel(SIZE, at, 1, WheelMode::Zoom));
    assert!(s.orbit_layout(SIZE).unwrap().turn().beats < 8, "fewer beats a turn");
}

#[test]
fn orbit_opens_and_closes_and_keeps_the_note_editor() {
    let mut s = session(4);
    assert!(s.is_orbit_open() && s.note_editor_shown());
    assert!(!s.mouse_down(SIZE, 2, SIZE.1 / 2, Button::Left, false), "the ground takes nothing");
    s.toggle_orbit();
    assert!(!s.is_orbit_open() && s.is_grid_shown());
    assert!(!s.orbit_press(SIZE, (400, 400), false), "the grid has the mouse again");
}
