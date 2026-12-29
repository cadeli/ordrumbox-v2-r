use super::*;
use crate::command::Command;
use crate::panel::{self, item_at};
use crate::ui::Ui;
use crate::ui_input::{Button, Key, KeyEvent};
use crate::view::{Shown, min_window_size};
use ordrumbox_core::{FilterType, Library};

/// The smallest window that shows all the pedals without scrolling.
fn window() -> (i32, i32, Scale) {
    let (w, h) = min_window_size(Scale::ONE, Shown { track_editor: false, grid: false, note_editor: false });
    (w, h, Scale::ONE)
}

/// The pedals of BASS, which KICK ducks.
fn session() -> Session {
    let json = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","echoSend":0.3},
        {"name":"BASS","duckAmount":0.7,"sidechainSource":"KICK"}]}]}"#;
    let mut s = Session::for_tests(Library::parse(json).unwrap().0);
    s.set_size(window());
    s.select_track(1);
    s.run(Command::Pedals);
    s
}

fn items(s: &Session) -> Vec<Item> {
    let (w, h, scale) = window();
    s.panel_layout(w, h, scale).items
}

fn rect(s: &Session, id: Id) -> Rect {
    panel::find(&items(s), id).unwrap_or_else(|| panic!("{id:?} is not shown")).rect
}

fn press(s: &mut Session, id: Id) {
    let (x, y) = rect(s, id).center();
    assert!(s.mouse_down(window(), x, y, Button::Left, false), "{id:?}");
    s.mouse_up();
}

#[test]
fn every_setting_of_every_effect_is_on_its_pedal_once() {
    let s = session();
    let items = items(&s);
    let count = |id: Id| items.iter().filter(|item| item.id == Some(id)).count();
    for (i, fx) in (0..).zip(&FX_DEFS) {
        assert_eq!(count(Id::FxPower(i)), 1, "{}", fx.label);
        for &key in fx.controls.iter().copied().flatten() {
            assert_eq!(count(Id::Fx(key)) + count(Id::TrackSelect(key)), 1, "{key}");
        }
    }
    let on_board: Vec<&Item> = items.iter().filter(|i| matches!(i.id, Some(Id::Fx(_) | Id::TrackSelect(_)))).collect();
    for item in &on_board {
        let (x, y) = item.rect.center();
        assert_eq!(item_at(&items, x, y).and_then(|i| i.id), item.id, "hidden under another");
    }
}

#[test]
fn a_step_on_a_switch_wakes_the_pedal_and_moves_nothing() {
    let mut s = session();
    let places = |s: &Session| items(s).iter().map(|item| (item.id, item.rect)).collect::<Vec<_>>();
    let before = places(&s);
    press(&mut s, Id::FxPower(0));
    assert_eq!(s.track(1).unwrap().filter_type, FilterType::Lowpass);
    assert_eq!(s.track(0).unwrap().filter_type, FilterType::Allpass, "the other track's stays");
    assert_eq!(places(&s), before, "no layout shift");
    s.undo();
    assert_eq!(s.track(1).unwrap().filter_type, FilterType::Allpass, "one undo step");
}

#[test]
fn a_track_of_the_row_shows_its_own_pedals() {
    let mut s = session();
    assert!(matches!(send(&s, 1), Some(0.0)));
    press(&mut s, Id::MixerName(0));
    assert_eq!(s.editor_track(), Some(0));
    assert_eq!(send(&s, 0), Some(0.3));
    press(&mut s, Id::Jam(JamControl::Track(0)));
    assert!(s.track(0).unwrap().mute);
}

/// What the plate of the echo shows of track `t`.
fn send(s: &Session, t: usize) -> Option<f64> {
    match panel::find(&items(s), Id::MixerKnob(t, SENDS[0]))?.kind {
        Kind::Value { value, .. } => Some(value),
        _ => None,
    }
}

#[test]
fn solo_leaves_the_track_of_the_pedals_alone_and_moves_nothing() {
    let mut s = session();
    let is_soloed = |s: &Session| [0, 1].map(|t| s.track(t).unwrap().solo);
    let solo = Id::MixerToggle(1, Switch::Solo);
    let is_lit = |s: &Session| matches!(panel::find(&items(s), solo).unwrap().kind, Kind::Button { on: true, .. });
    let place = rect(&s, solo);
    press(&mut s, solo);
    assert_eq!(is_soloed(&s), [false, true]);
    assert!(is_lit(&s) && rect(&s, solo) == place);
    press(&mut s, solo);
    assert_eq!(is_soloed(&s), [false, false]);
    assert!(!is_lit(&s));
}

#[test]
fn the_switch_stays_put_from_the_stage_to_the_pedals_and_back() {
    let mut s = session();
    let tabs = StageFace::ALL.map(|face| Id::Jam(JamControl::Face(face)));
    let places = |s: &Session| tabs.map(|tab| rect(s, tab));
    let before = places(&s);
    assert!(s.is_pedals_open() && s.stage_layout(window()).is_none() && !s.is_track_editor_shown());
    // A tab shows its face, and the one shown stays.
    for (tab, is_pedals) in [(tabs[1], true), (tabs[0], false), (tabs[0], false), (tabs[1], true)] {
        press(&mut s, tab);
        assert_eq!((s.is_pedals_open(), s.is_jam_open()), (is_pedals, !is_pedals));
        assert_eq!(places(&s), before);
    }
    let mut ui = Ui::new(s);
    let (w, h, scale) = window();
    ui.set_size(w, h, scale);
    let escape = KeyEvent { key: Key::Escape, pressed: true, repeat: false, text: None, unmodified: None };
    ui.key(&escape);
    assert!(ui.session.is_stage_open() && !ui.session.is_pedals_open());
    ui.key(&escape);
    assert!(ui.session.is_grid_shown());
}
