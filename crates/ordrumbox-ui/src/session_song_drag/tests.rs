use super::super::session_song::tests::{clips, find_spot, session};
use crate::command::Command;
use crate::menu_action::SongAction;
use crate::song_view::{MeasureZoom, SongSpot};
use crate::test_support::SIZE;
use crate::ui_input::Button;

/// The two-clip song, measures 24 px wide.
fn two_clips() -> crate::session::Session {
    let mut s = session();
    s.song_panel.set_zoom(MeasureZoom::new(24));
    s.song_menu_pick(SongAction::Add { measure: 3, pattern_id: "a".into() });
    s
}

#[test]
fn a_clip_s_right_edge_dragged_repeats_its_pattern_in_one_step() {
    let mut s = two_clips();
    let (x, y) = find_spot(&s, |spot| spot == SongSpot::ClipEnd(0));
    assert!(s.song_click(SIZE, x, y, Button::Left));
    assert!(s.mouse_move(SIZE, x + 4 * 24, y, false));
    assert!(s.song_release(SIZE));
    assert_eq!(clips(&s)[0], ("b".into(), 0, 6.0), "whole repeats of its measure");
    assert_eq!(s.selected_clips(), [0]);
    // Back past its start: one repeat at least.
    let (x, y) = find_spot(&s, |spot| spot == SongSpot::ClipEnd(0));
    assert!(s.song_click(SIZE, x, y, Button::Left));
    s.mouse_move(SIZE, 0, y, false);
    assert!(s.song_release(SIZE));
    assert_eq!(clips(&s)[0].2, 1.0);
    s.undo();
    s.undo();
    assert_eq!(clips(&s)[0].2, 2.0);
}

#[test]
fn the_clips_selected_are_dragged_together() {
    let mut s = two_clips();
    s.run(Command::SelectAll);
    let (x, y) = find_spot(&s, |spot| spot == SongSpot::Clip(0));
    assert!(s.song_click(SIZE, x + 2, y, Button::Left));
    assert!(s.mouse_move(SIZE, x + 2 + 2 * 24, y, false));
    assert!(s.song_release(SIZE));
    assert_eq!(clips(&s), [("b".into(), 2, 2.0), ("a".into(), 5, 0.75)]);
    assert_eq!(s.message, "2 clips moved");
    // Past the first measure: they stop together, their gap kept.
    let (x, y) = find_spot(&s, |spot| spot == SongSpot::Clip(1));
    assert!(s.song_click(SIZE, x + 2, y, Button::Left));
    s.mouse_move(SIZE, 0, y, false);
    assert!(s.song_release(SIZE));
    assert_eq!(clips(&s), [("b".into(), 0, 2.0), ("a".into(), 3, 0.75)]);
}

#[test]
fn the_bare_grid_takes_a_clip_on_a_double_click_only() {
    let mut s = two_clips();
    s.run(Command::SelectAll);
    let (x, y) = find_spot(&s, |spot| matches!(spot, SongSpot::Cell { measure: 6, .. }));
    assert!(s.song_click(SIZE, x, y, Button::Left));
    assert_eq!((clips(&s).len(), s.selected_clips().len()), (2, 0), "a click selects nothing, adds nothing");
    assert!(s.song_click(SIZE, x, y, Button::Left));
    assert_eq!(clips(&s).len(), 3);
    assert_eq!(s.selected_clips(), [2]);
}

#[test]
fn the_right_button_let_go_keeps_a_clip_dragged_with_the_left() {
    let mut s = two_clips();
    let (x, y) = find_spot(&s, |spot| spot == SongSpot::Clip(1));
    assert!(s.song_click(SIZE, x, y, Button::Left));
    assert!(s.mouse_move(SIZE, x - 3 * 24, y, false));
    assert!(!s.lane_paint_release(), "no lane painted");
    assert!(s.song_release(SIZE), "the clip is still held");
    assert_eq!(clips(&s)[1].1, 0, "dropped where the left button let it go");
}
