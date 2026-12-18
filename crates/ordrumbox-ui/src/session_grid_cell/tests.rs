use super::*;
use crate::panel::Rect;
use crate::test_support::SIZE;
use ordrumbox_core::Library;

/// KICK with a chord on its first step and a note on beat 2, SNARE empty.
fn session() -> Session {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"p","tracks":[
            {"name":"KICK","notes":[{"beat":0},{"beat":0,"pitch":7},{"beat":1}]},
            {"name":"SNARE"}]}]}"#,
    )
    .unwrap();
    let mut s = Session::for_tests(library);
    s.set_size(SIZE);
    s.editor.set_clock(Some(0.0));
    s
}

fn cell(s: &Session, t: usize, beat: i32, step: i32) -> Rect {
    s.grid_layout(SIZE).unwrap().cell_rect(t, beat, step, s.track(t).unwrap()).unwrap()
}

fn click(s: &mut Session, (x, y): (i32, i32)) {
    assert!(s.grid_press(SIZE, x, y));
    s.mouse_up();
}

fn drag(s: &mut Session, (x, y): (i32, i32), (to_x, to_y): (i32, i32)) {
    assert!(s.grid_press(SIZE, x, y));
    s.mouse_move(SIZE, to_x, to_y, false);
    s.mouse_up();
}

/// Each note of track `t`: beat, step, pitch.
fn notes(s: &Session, t: usize) -> Vec<(i32, i32, f64)> {
    s.track(t).unwrap().notes.iter().map(|n| (n.beat, n.step, n.pitch)).collect()
}

#[test]
fn a_click_adds_selects_and_a_double_click_deletes() {
    let mut s = session();
    let at = cell(&s, 1, 2, 0).center();
    assert!(s.grid_press(SIZE, at.0, at.1));
    assert!(notes(&s, 1).is_empty(), "added once the click is over");
    s.mouse_up();
    assert_eq!((notes(&s, 1), s.selection.selected), (vec![(2, 0, 0.0)], Some((1, 0))));
    click(&mut s, at);
    assert_eq!(notes(&s, 1).len(), 1, "a click on a note keeps it");
    click(&mut s, at);
    assert!(notes(&s, 1).is_empty(), "a second one soon after deletes it");
}

#[test]
fn each_note_of_a_chord_is_selected_where_it_is_drawn() {
    let mut s = session();
    let r = cell(&s, 0, 0, 0);
    click(&mut s, (r.right() - 2, r.y + r.h / 2));
    assert_eq!(s.selection.selected, Some((0, 1)));
    assert_eq!(s.shown_note(0).map(|n| n.pitch), Some(7.0), "the note editor shows it");
    click(&mut s, (r.x + 1, r.y + r.h / 2));
    assert_eq!(s.selection.selected, Some((0, 0)));
    assert_eq!(notes(&s, 0).len(), 3);
}

#[test]
fn a_drag_moves_a_note_to_another_step_and_track_in_one_undo_step() {
    let mut s = session();
    let (from, to) = (cell(&s, 0, 1, 0).center(), cell(&s, 1, 2, 1).center());
    drag(&mut s, from, to);
    assert_eq!((notes(&s, 0).len(), notes(&s, 1)), (2, vec![(2, 1, 0.0)]));
    assert_eq!(s.selection.selected, Some((1, 0)));
    s.undo();
    assert_eq!((notes(&s, 0).len(), notes(&s, 1).len()), (3, 0));
}

#[test]
fn a_note_held_is_no_longer_drawn_at_its_target_after_an_edit() {
    let mut s = session();
    let (from, to) = (cell(&s, 0, 1, 0).center(), cell(&s, 1, 2, 1).center());
    assert!(s.grid_press(SIZE, from.0, from.1));
    s.mouse_move(SIZE, to.0, to.1, false);
    assert!(s.grid_note_drop().is_some(), "drawn where it would go");
    // An edit during the press (a key, a tool): the drag is of a pattern that is gone.
    s.editor.set_bpm(90.0, ordrumbox_logic::UndoStep::Own);
    assert_eq!(s.grid_note_drop(), None, "no target drawn, as no move is made");
    s.mouse_up();
}

#[test]
fn the_zone_moves_by_its_icon_and_resizes_by_its_edges() {
    let mut s = session();
    let (from, to) = (cell(&s, 0, 1, 0).center(), cell(&s, 0, 1, 1).center());
    // A zone over KICK's beat 2.
    assert!(s.grid_shift_press(SIZE, from.0, from.1));
    s.mouse_move(SIZE, to.0, to.1, true);
    s.mouse_up();
    let zone = s.selection.zone.expect("a zone");
    let rect = s.grid_layout(SIZE).unwrap().zone_rect(&zone).unwrap();
    // The right edge, two steps further.
    let step = cell(&s, 0, 1, 0).w + 1;
    let right = (rect.right(), rect.y + rect.h / 2);
    drag(&mut s, right, (right.0 + 2 * step, right.1));
    let wider = s.selection.zone.expect("a zone");
    assert!(wider.end_units > zone.end_units && wider.start_units == zone.start_units);
    assert_eq!(notes(&s, 0).len(), 3, "resizing edits nothing");
    // The move icon, a row down and a beat later.
    let rect = s.grid_layout(SIZE).unwrap().zone_rect(&wider).unwrap();
    let beat = cell(&s, 0, 2, 0).x - cell(&s, 0, 1, 0).x;
    drag(&mut s, (rect.x, rect.y), (rect.x + beat, rect.bottom() + rect.h / 2));
    assert_eq!((notes(&s, 0).len(), notes(&s, 1)), (2, vec![(2, 0, 0.0)]));
    assert_eq!(s.selection.zone.map(|z| (z.first_track, z.start_units)), Some((1, 2 * BEAT_UNITS)));
    s.undo();
    assert_eq!((notes(&s, 0).len(), notes(&s, 1).len()), (3, 0));
}

#[test]
fn a_press_on_an_empty_step_selects_its_track_before_the_note_is_added() {
    let mut s = session();
    let (x, y) = cell(&s, 1, 1, 0).center();
    assert!(s.grid_press(SIZE, x, y));
    assert_eq!(s.selection.cursor, Some(StepAt { track: 1, beat: 1, step: 0 }));
    assert_eq!(s.selection.note_focus, Some(NoteFocus::Step { track: 1, beat: 1, step: 0 }));
    assert_eq!(s.selection.selected, None, "nothing selected before the release");
    assert_eq!(s.editor_track(), Some(1), "the track is selected at the press");
    assert!(notes(&s, 1).is_empty(), "the note is added on the release");
    s.mouse_up();
    assert_eq!(s.selection.selected, Some((1, 0)));
}

#[test]
fn a_click_on_a_note_selects_its_track() {
    let mut s = session();
    s.click(Spot::Name(1));
    assert_eq!(s.editor_track(), Some(1));
    let (x, y) = cell(&s, 0, 1, 0).center();
    click(&mut s, (x, y));
    assert_eq!(s.selection.cursor, Some(StepAt { track: 0, beat: 1, step: 0 }));
    assert_eq!(s.selection.note_focus, Some(NoteFocus::Step { track: 0, beat: 1, step: 0 }));
    assert!(s.selection.selected.is_some_and(|(t, _)| t == 0));
    assert_eq!(s.editor_track(), Some(0));
}

#[test]
fn a_press_on_a_zone_grip_selects_the_track_under_it() {
    let mut s = session();
    let (from, to) = (cell(&s, 0, 1, 0).center(), cell(&s, 0, 1, 1).center());
    assert!(s.grid_shift_press(SIZE, from.0, from.1));
    s.mouse_move(SIZE, to.0, to.1, true);
    s.mouse_up();
    let zone = s.selection.zone.expect("a zone");
    let rect = s.grid_layout(SIZE).unwrap().zone_rect(&zone).unwrap();
    s.selection.cursor = Some(StepAt { track: 1, beat: 0, step: 0 });
    assert_eq!(s.editor_track(), Some(1));
    assert!(s.grid_press(SIZE, rect.x, rect.y), "the move icon of the zone");
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(0));
    assert_eq!(s.editor_track(), Some(0));
    assert!(matches!(s.selection.note_focus, Some(NoteFocus::Step { track: 0, .. })));
    s.mouse_up();
    assert_eq!((notes(&s, 0).len(), notes(&s, 1).len()), (3, 0), "a click of a grip edits nothing");
}
