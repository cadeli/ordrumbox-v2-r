use super::super::session_song::tests::{clips, find_spot, menu, session};
use crate::command::Command;
use crate::menu_action::SongAction;
use crate::song_view::SongSpot;
use crate::test_support::SIZE;
use crate::ui_input::Button;

#[test]
fn a_clip_clicked_is_selected_then_removed_or_repeated_by_its_keys() {
    let mut s = session();
    let (x, y) = find_spot(&s, |spot| spot == SongSpot::Clip(0));
    s.song_click(SIZE, x, y, Button::Left);
    s.song_release(SIZE);
    assert_eq!(s.selected_clips(), [0]);
    assert!(menu(&s).is_empty(), "a left click opens no menu");

    assert!(s.repeat_selected_clips());
    assert_eq!(clips(&s), [("b".into(), 0, 2.0), ("b".into(), 2, 2.0)]);
    assert_eq!(s.selected_clips(), [1], "the copy selected");
    assert!(s.remove_selected_clips());
    assert_eq!(clips(&s), [("b".into(), 0, 2.0)]);
    assert!(s.selected_clips().is_empty());
    assert!(!s.remove_selected_clips(), "nothing selected");
    s.undo();
    assert_eq!(clips(&s).len(), 2, "one undo step");

    // The right button opens its menu, and selects it; the menu shows the keys.
    s.song_click(SIZE, x, y, Button::Right);
    assert_eq!(menu(&s), [SongAction::RepeatClip(0).into(), SongAction::RemoveClip(0).into()]);
    let shortcuts = s.chrome.widgets.dropdown().map(|d| d.shortcuts().to_vec()).unwrap_or_default();
    assert_eq!(shortcuts, crate::menu::shown_shortcuts(&["Ctrl+D", "Delete"]));
    assert_eq!(s.selected_clips(), [0]);
}

#[test]
fn several_clips_are_selected_repeated_copied_and_removed_together() {
    let mut s = session();
    s.song_menu_pick(SongAction::Add { measure: 2, pattern_id: "a".into() });
    s.run(Command::SelectAll);
    assert_eq!(s.selected_clips(), [0, 1]);
    // Ctrl+D: the block of 2.75 measures again, from measure 4.
    assert!(s.repeat_selected_clips());
    let copies = [("b".into(), 3, 2.0), ("a".into(), 5, 0.75)];
    assert_eq!(clips(&s)[2..], copies);
    assert_eq!(s.selected_clips(), [2, 3]);
    s.run(Command::Cut);
    assert_eq!(clips(&s).len(), 2);
    s.set_song_cursor(1);
    s.run(Command::Paste);
    assert_eq!(clips(&s)[2..], [("b".into(), 1, 2.0), ("a".into(), 3, 0.75)]);
    s.undo();
    assert_eq!(clips(&s).len(), 2, "a paste is one undo step");
    s.run(Command::Deselect);
    assert!(!s.clear_clip_selection(), "nothing left selected");
}

#[test]
fn shift_click_adds_a_clip_to_the_selection_and_takes_it_out() {
    let mut s = session();
    s.song_menu_pick(SongAction::Add { measure: 2, pattern_id: "a".into() });
    let first = find_spot(&s, |spot| spot == SongSpot::Clip(0));
    let second = find_spot(&s, |spot| spot == SongSpot::Clip(1));
    assert!(s.song_shift_click(SIZE, first.0, first.1));
    assert!(s.song_shift_click(SIZE, second.0, second.1));
    assert_eq!(s.selected_clips(), [0, 1]);
    assert!(s.song_shift_click(SIZE, first.0, first.1));
    assert_eq!(s.selected_clips(), [1]);
}

#[test]
fn the_name_under_the_pointer_is_marked() {
    let mut s = session();
    let (x, y) = find_spot(&s, |spot| spot == SongSpot::RowName(0));
    assert!(s.song_hover(SIZE, x, y));
    let layout = s.song_layout(SIZE);
    let rows = s.song_rows();
    assert_eq!(s.song_view_data(&rows, &layout).hovered, Some(SongSpot::RowName(0)));
    assert!(!s.song_hover(SIZE, x, y), "the same: nothing to redraw");
}
