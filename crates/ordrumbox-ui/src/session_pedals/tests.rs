use super::super::session_types::Workspace;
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

/// The ways back from the pedals: their FX button, Escape, and the command.
fn ways_back() -> [fn(&mut Ui); 3] {
    [
        |ui| press(&mut ui.session, Id::Tab(EditorTab::Fx)),
        |ui| {
            let escape = KeyEvent { key: Key::Escape, pressed: true, repeat: false, text: None, unmodified: None };
            ui.key(&escape);
        },
        |ui| ui.session.run(Command::Pedals),
    ]
}

#[test]
fn the_pedals_open_over_any_view_and_give_it_back() {
    for workspace in Workspace::ALL {
        for (way, back) in ways_back().into_iter().enumerate() {
            let mut s = session();
            s.set_workspace(workspace);
            let editor = s.main_editor();
            s.run(Command::Pedals);
            assert!(s.is_pedals_open() && !s.is_track_editor_shown() && s.stage_layout(window()).is_none());
            let mut ui = Ui::new(s);
            let (w, h, scale) = window();
            ui.set_size(w, h, scale);
            back(&mut ui);
            assert_eq!((ui.session.main_editor(), ui.session.workspace), (editor, workspace), "way {way}");
        }
    }
}

#[test]
fn the_button_of_the_track_editor_and_the_way_back_are_at_one_place() {
    let mut s = session();
    s.run(Command::Pedals);
    for tab in EditorTab::ALL {
        press(&mut s, Id::Tab(tab));
        let there = rect(&s, Id::Command(Command::Pedals));
        press(&mut s, Id::Command(Command::Pedals));
        let back = rect(&s, Id::Tab(EditorTab::Fx));
        // The mouse still, a click goes there and the next one back.
        let (x, y) = there.center();
        assert!(back.contains(x, y), "{there:?} {back:?}");
        press(&mut s, Id::Tab(EditorTab::Fx));
        assert!(s.is_grid_shown() && s.is_track_editor_shown() && s.editors.tab == EditorTab::Fx, "{tab:?}");
    }
}

#[test]
fn a_view_asked_for_from_the_pedals_is_shown_the_one_under_them_too() {
    for command in [Command::Stage, Command::Mixer, Command::PianoRoll, Command::SongView, Command::SynthEditor] {
        let mut s = session();
        s.run(command);
        let editor = s.main_editor();
        s.run(Command::Pedals);
        s.run(command);
        assert_eq!(s.main_editor(), editor, "{command:?}");
        s.run(Command::Pedals);
        s.press_view_button(s.workspace.view_button());
        assert_eq!(s.main_editor(), editor, "the header's button of {command:?}");
    }
    // The kit editor goes over them.
    let mut s = session();
    s.run(Command::KitEditor);
    assert_eq!(s.main_editor(), MainEditor::Kit);
    s.run(Command::KitEditor);
    assert!(s.is_pedals_open());
}
