use super::*;
use crate::command::Command;
use crate::panel::{self, Id, Rect};
use crate::test_support::SIZE;
use ordrumbox_core::Library;

/// The stage on KICK, loud in the middle, and SNARE, quieter on the left.
fn session() -> Session {
    let json = r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[
        {"name":"KICK","volume":0.8,"notes":[{}]},{"name":"SNARE","volume":0.4,"pan":-0.5}]}]}"#;
    let mut s = Session::for_tests(Library::parse(json).unwrap().0);
    s.set_size(SIZE);
    s.toggle_stage();
    s
}

/// A click on the plate of track `t`.
fn click_name(s: &mut Session, t: usize) {
    let (x, y) = rect(s, Id::Jam(JamControl::Track(t))).center();
    crate::test_support::click(s, x, y);
}

fn rect(s: &Session, id: Id) -> Rect {
    panel::find(&s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items, id).unwrap_or_else(|| panic!("{id:?}")).rect
}

/// Where `grip` of track `t` is.
fn at(s: &Session, t: usize, grip: Grip) -> (i32, i32) {
    let (x, y) = s.stage_layout(SIZE).expect("the stage").grip(s.player(t).unwrap(), grip);
    (x.round() as i32, y.round() as i32)
}

fn drag(s: &mut Session, t: usize, grip: Grip, (dx, dy): (i32, i32)) {
    let from = at(s, t, grip);
    assert!(s.stage_press(SIZE, from));
    s.mouse_move(SIZE, from.0 + dx / 2, from.1 + dy / 2, false);
    s.mouse_move(SIZE, from.0 + dx, from.1 + dy, false);
    s.mouse_up();
}

fn placed(s: &Session, t: usize) -> (f64, f64) {
    let track = s.track(t).unwrap();
    (track.pan, track.volume)
}

#[test]
fn a_track_dragged_takes_its_place_in_one_undo_step() {
    let mut s = session();
    drag(&mut s, 1, Grip::Body, (120, 60));
    let (pan, volume) = placed(&s, 1);
    assert!(pan > -0.5 && volume > 0.4, "{pan} {volume}");
    assert_eq!(s.editor_track(), Some(1), "the track editor's");
    assert_eq!(placed(&s, 0), (0.0, 0.8), "the other one stays");
    s.undo();
    assert_eq!(placed(&s, 1), (-0.5, 0.4), "one step");
}

#[test]
fn a_click_moves_nothing_and_a_second_one_mutes() {
    let mut s = session();
    let place = at(&s, 1, Grip::Body);
    for is_muted in [false, true] {
        assert!(s.stage_press(SIZE, place));
        s.mouse_move(SIZE, place.0 + 1, place.1 + 1, false);
        s.mouse_up();
        assert_eq!((placed(&s, 1), s.track(1).unwrap().mute), ((-0.5, 0.4), is_muted));
    }
}

#[test]
fn the_grips_of_the_selected_track_set_its_sends() {
    let mut s = session();
    let halo = at(&s, 1, Grip::Halo);
    s.stage_press(SIZE, halo);
    s.mouse_up();
    assert_eq!(s.track(1).unwrap().reverb_send, 0.0, "not selected: it has no grips");
    s.select_track(1);
    drag(&mut s, 1, Grip::Halo, (0, -12));
    drag(&mut s, 1, Grip::Ghost, (20, 0));
    let sends = |s: &Session| (s.track(1).unwrap().reverb_send, s.track(1).unwrap().echo_send);
    assert!(sends(&s).0 > 0.0 && sends(&s).1 > 0.0, "{:?}", sends(&s));
    assert_eq!(placed(&s, 1), (-0.5, 0.4));
    let halo = at(&s, 1, Grip::Halo);
    for _ in 0..2 {
        s.stage_press(SIZE, halo);
        s.mouse_up();
    }
    assert_eq!(sends(&s).0, 0.0, "a double-click closes it");
}

#[test]
fn the_keys_move_the_track_and_the_list_shows_every_control() {
    let mut s = session();
    s.select_neighbour(1);
    s.stage_nudge((1.0, -1.0));
    assert_eq!(placed(&s, 1), (-0.45, 0.35));
    s.stage_nudge((0.0, -100.0));
    assert_eq!(placed(&s, 1).1, 0.0, "no further than the back");
    let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
    for id in [Id::MixerKnob(1, "echoSend"), Id::MixerKnob(1, "reverbSend"), Id::MixerToggle(1, Switch::Mute)] {
        assert!(panel::find(&items, id).is_some() && s.control_tip(id).is_some(), "{id:?}");
    }
}

#[test]
fn the_stage_has_the_mouse_only_while_it_is_shown() {
    let mut s = session();
    let place = at(&s, 0, Grip::Body);
    assert!(s.stage_menu(SIZE, place.0, place.1));
    s.mouse_move(SIZE, place.0, place.1, false);
    assert_eq!(s.stage_pointer_shape(SIZE, place.0, place.1), PointerShape::Move);
    assert!(s.grid_hover(SIZE, place.0, place.1), "its tooltip");
    s.toggle_stage();
    assert!(s.is_grid_shown() && !s.stage_press(SIZE, place));
}

#[test]
fn the_binaural_button_stays_put_and_its_setting_comes_back() {
    let dir = ordrumbox_test_support::scratch_dir("binaural");
    let path = dir.join("settings.json");
    let mut s = session();
    s.open_settings(Some(path.clone()));
    let id = Id::Command(Command::Binaural);
    let button = |s: &Session| {
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        let item = panel::find(&items, id).expect("the button").clone();
        (item.rect, matches!(item.kind, panel::Kind::Button { on: true, .. }))
    };
    let (rect, is_lit) = button(&s);
    assert!(!is_lit && s.control_tip(id).is_some());
    let (x, y) = rect.center();
    crate::test_support::click(&mut s, x, y);
    assert_eq!(button(&s), (rect, true));
    s.saving.expire_all();
    assert_eq!(s.flush_output(), None, "saved");
    let mut again = session();
    again.open_settings(Some(path.clone()));
    again.load_master();
    assert!(button(&again).1, "{:?}", again.status);
    std::fs::write(&path, r#"{"binaural":3}"#).unwrap();
    let mut wrong = session();
    wrong.open_settings(Some(path));
    wrong.load_master();
    assert!(!button(&wrong).1);
    assert_eq!(wrong.status, ["settings.json: binaural: not true or false, off"]);
}

#[test]
fn a_click_on_a_name_mutes_and_moves_nothing() {
    let mut s = session();
    for is_muted in [true, false] {
        click_name(&mut s, 1);
        assert_eq!((placed(&s, 1), s.track(1).unwrap().mute), ((-0.5, 0.4), is_muted));
    }
}

#[test]
fn a_player_pulled_forward_keeps_its_pan_and_one_near_the_middle_is_centred() {
    let mut s = session();
    let half = at(&s, 0, Grip::Body).0 - at(&s, 1, Grip::Body).0;
    drag(&mut s, 1, Grip::Body, (4, 60));
    let (pan, volume) = placed(&s, 1);
    assert!(pan == -0.5 && volume > 0.4, "{pan} {volume}");
    drag(&mut s, 1, Grip::Body, (half - 4, 0));
    assert_eq!(placed(&s, 1).0, 0.0);
}

#[test]
fn the_list_folds_apart_with_and_without_the_pads_and_all_comes_back_at_the_next_start() {
    let dir = ordrumbox_test_support::scratch_dir("stage-panels");
    let path = dir.join("settings.json");
    let mut s = session();
    s.open_settings(Some(path.clone()));
    let has_list = |s: &Session| s.stage_layout(SIZE).unwrap().list().is_some();
    let press = |s: &mut Session, control| {
        let (x, y) = rect(s, Id::Jam(control)).center();
        crate::test_support::click(s, x, y);
    };
    assert!(has_list(&s));
    press(&mut s, JamControl::Pads);
    assert!(s.is_jam_open() && !has_list(&s), "folded over the pads");
    press(&mut s, JamControl::List);
    assert!(has_list(&s));
    press(&mut s, JamControl::Pads);
    press(&mut s, JamControl::List);
    assert!(!s.is_jam_open() && !has_list(&s));
    press(&mut s, JamControl::Pads);
    s.save_resume();
    let mut again = session();
    again.open_settings(Some(path));
    again.load_resume();
    assert!(again.is_jam_open() && has_list(&again), "{:?}", again.status);
    again.toggle_jam();
    assert!(again.is_stage_open() && !has_list(&again));
}

#[test]
fn a_grip_is_taken_before_the_name_under_it() {
    let mut s = session();
    let ghost = at(&s, 0, Grip::Ghost);
    // SNARE is put where its name is under the echo grip of KICK, the track edited.
    let name = rect(&s, Id::Jam(JamControl::Track(1))).center();
    let layout = s.stage_layout(SIZE).unwrap();
    let (x, y) = layout.grip(s.player(1).unwrap(), Grip::Body);
    let to = (x + f64::from(ghost.0 - name.0), y + f64::from(ghost.1 - name.1));
    let moved = layout.moved(s.player(1).unwrap(), Grip::Body, to);
    s.set_player(1, Grip::Body, moved);
    let ghost = at(&s, 0, Grip::Ghost);
    assert!(rect(&s, Id::Jam(JamControl::Track(1))).contains(ghost.0, ghost.1), "over the name");
    assert!(!s.mouse_down(SIZE, ghost.0, ghost.1, crate::ui_input::Button::Left, false), "the stage's");
    assert!(!s.track(1).unwrap().mute);
}
