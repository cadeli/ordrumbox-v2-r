use crate::menu_action::{AutomationAction, LoopAction, SongAction};
use crate::session::session_song::tests::{clips, find_spot, menu, session, type_entry};
use crate::song_button::SongButton;
use crate::song_view::{MeasureZoom, SongSpot};
use crate::test_support::SIZE;
use crate::test_support::choose;
use crate::ui_input::Button;
use ordrumbox_core::Switch;
use ordrumbox_core::automation::AutomationTarget;

#[test]
fn loop_without_one_takes_the_clips_selected_or_the_playhead_s_measures() {
    let mut s = session();
    s.song_button(SongButton::Loop);
    assert_eq!(s.song_loop_region(), Some((0, 32)), "from the playhead, to the song's end at most");
    s.song_button(SongButton::ClearLoop);
    assert_eq!(s.song_loop_marks(), None);
    s.song_menu_pick(SongAction::Add { measure: 6, pattern_id: "b".into() });
    s.select_clips(&[1]);
    s.song_button(SongButton::Loop);
    assert_eq!(s.song_loop_region(), Some((96, 112)));
}

#[test]
fn measures_are_inserted_deleted_and_repeated_from_the_ruler() {
    let mut s = session();
    s.loop_menu_pick(LoopAction::InsertMeasure(1));
    assert_eq!(clips(&s), [("b".into(), 0, 1.0), ("b".into(), 2, 1.0)]);
    s.loop_menu_pick(LoopAction::DeleteMeasures { first: 1, end: 2 });
    assert_eq!(clips(&s), [("b".into(), 0, 1.0), ("b".into(), 1, 1.0)]);
    s.undo();
    s.undo();
    s.loop_menu_pick(LoopAction::RepeatMeasures { first: 0, end: 2 });
    assert_eq!(clips(&s), [("b".into(), 0, 2.0), ("b".into(), 2, 2.0)]);
    assert!(s.message.starts_with("repeated measures 1-2"), "{}", s.message);
}

#[test]
fn a_clip_splits_from_its_menu_and_the_keys_move_it() {
    let mut s = session();
    s.set_size(SIZE);
    s.song_panel.set_zoom(MeasureZoom::new(40));
    let (x, y) = find_spot(&s, |spot| spot == SongSpot::Clip(0));
    assert!(s.song_click(SIZE, x + 50, y, Button::Right));
    assert_eq!(menu(&s)[2], SongAction::SplitClip { clip: 0, measure: 1 }.into());
    choose(&mut s, 2);
    assert_eq!(clips(&s), [("b".into(), 0, 1.0), ("b".into(), 1, 1.0)]);
    s.nudge_selected_clips(2);
    assert_eq!(clips(&s)[0], ("b".into(), 2, 1.0));
    s.nudge_selected_clips(-5);
    assert_eq!(clips(&s)[0], ("b".into(), 0, 1.0));
}

#[test]
fn a_lasso_selects_the_clips_it_touches() {
    let mut s = session();
    s.song_menu_pick(SongAction::Add { measure: 4, pattern_id: "a".into() });
    s.set_size(SIZE);
    s.clear_clip_selection();
    let cell = |s: &crate::session::Session, row, measure| find_spot(s, |spot| spot == SongSpot::Cell { row, measure });
    let ((fx, fy), (tx, ty)) = (cell(&s, 0, 6), cell(&s, 1, 3));
    assert!(s.song_click(SIZE, fx, fy, Button::Left));
    assert!(s.mouse_move(SIZE, tx, ty, false));
    assert_eq!(s.selected_clips(), [1], "the clip of row a, from measure 4 to 7");
    // To the first measure: the clip of row b too.
    let first = s.song_layout(SIZE).body_x(0);
    assert!(s.mouse_move(SIZE, first + 2, ty, false));
    assert!(s.song_release(SIZE));
    assert_eq!(s.selected_clips(), [0, 1]);
    assert_eq!(clips(&s).len(), 2, "nothing added");
}

#[test]
fn a_row_is_muted_and_soloed_beside_its_name() {
    let mut s = session();
    s.set_size(SIZE);
    let (x, y) = find_spot(&s, |spot| spot == SongSpot::RowSwitch(0, Switch::Mute));
    assert!(s.song_click(SIZE, x, y, Button::Left));
    assert!(s.song().unwrap().is_row_silent("b"));
    s.undo();
    assert!(!s.song().unwrap().is_row_silent("b"));
}

#[test]
fn a_right_click_on_a_level_lane_types_or_erases_its_value() {
    let mut s = session();
    s.editor.add_track(1, "KICK", 4).unwrap();
    s.editor.add_automation_lane(None, "KICK", AutomationTarget::Pan, None).unwrap();
    s.set_size(SIZE);
    let (x, y) = find_spot(&s, |spot| matches!(spot, SongSpot::LaneStep { lane: 0, step: 2 }));
    assert!(s.song_click(SIZE, x, y, Button::Right));
    assert!(s.song_release(SIZE));
    assert_eq!(menu(&s), [AutomationAction::EnterValue { lane: 0, step: 2 }.into()]);
    choose(&mut s, 0);
    type_entry(&mut s, "-50");
    assert_eq!(s.song().unwrap().automations[0].value_at(2), Some(0.25));
    assert!(s.song_click(SIZE, x, y, Button::Right));
    assert!(s.song_release(SIZE));
    choose(&mut s, 1);
    assert!(s.song().unwrap().automations[0].points().is_empty());
}

#[test]
fn the_track_editor_of_the_song_panel_is_folded_on_its_own() {
    let mut s = session();
    assert_eq!(s.track_editor_width(SIZE.0, SIZE.2), 0);
    s.toggle_track_editor();
    assert!(s.track_editor_width(SIZE.0, SIZE.2) > 0);
    s.toggle_track_editor();
    s.toggle_song_view();
    assert!(s.track_editor_width(SIZE.0, SIZE.2) > 0, "the grid's stays");
}
