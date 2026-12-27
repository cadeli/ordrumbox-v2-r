//! The keyboard and the wheel through [`Ui`], as the window sends them: a key
//! held, a letter typed with a modifier, the letters of another layout, the
//! keyboard lost to another window, the wheel over the window's scrollbars.

use super::session;

use crate::command::Command;
use crate::panel::Id;
use crate::scale::Scale;
use crate::test_support::SIZE;
use crate::ui::Ui;
use crate::ui_input::{Button, Key, KeyEvent, MACOS, Modifiers, ScrollDelta};

const LIBRARY: &str = r#"{"patterns":[{"id":"a","name":"a","bpm":120,"tracks":[
        {"name":"KICK","notes":[{}]},{"name":"SNARE"}]},{"id":"b","name":"b"},{"id":"c","name":"c"}],
    "songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0}]}]}"#;
const ALT: Modifiers = Modifiers::ALT;

fn ui() -> Ui {
    let (s, _audio) = session(LIBRARY);
    let mut ui = Ui::new(s);
    ui.set_size(SIZE.0, SIZE.1, SIZE.2);
    ui.session.set_size(SIZE);
    ui
}

/// `key` pressed.
pub(super) fn event(key: Key) -> KeyEvent {
    KeyEvent { key, pressed: true, repeat: false, text: None, unmodified: None }
}

/// `key` pressed with `modifiers`, then repeated by the system `repeats` times.
fn hold(ui: &mut Ui, key: Key, modifiers: Modifiers, repeats: usize) {
    ui.set_modifiers(modifiers);
    ui.key(&event(key));
    for _ in 0..repeats {
        ui.key(&KeyEvent { repeat: true, ..event(key) });
    }
    ui.set_modifiers(Modifiers::default());
}

fn typed(ui: &Ui) -> String {
    ui.session.chrome.widgets.entry().map(|e| e.text().to_owned()).expect("an entry open")
}

fn open_title(ui: &Ui) -> Option<&'static str> {
    ui.session.open_menu().map(|open| ui.session.menus()[open.menu].title)
}

#[test]
fn space_held_on_a_button_plays_once_and_leaves_the_button() {
    let mut ui = ui();
    ui.session.show_generation_tab();
    ui.session.chrome.widgets.focus = Some(Id::GenerationAdvanced);
    let before = ui.session.editors.generation_advanced;
    hold(&mut ui, Key::Space, Modifiers::default(), 5);
    assert!(ui.session.is_playing());
    assert_eq!(ui.session.editors.generation_advanced, before);
    // Enter presses it, once.
    hold(&mut ui, Key::Enter, Modifiers::default(), 5);
    assert_eq!(ui.session.editors.generation_advanced, !before);
}

#[test]
fn a_switch_held_switches_once_and_a_step_goes_on() {
    let mut ui = ui();
    let muted = |ui: &Ui| ui.session.pattern().unwrap().tracks[0].mute;
    hold(&mut ui, Key::ArrowRight, Modifiers::default(), 0);
    for key in [Key::Digit(1), Key::Letter('M')] {
        let (was, steps) = (muted(&ui), ui.session.editor.history().undo_len());
        hold(&mut ui, key, Modifiers::default(), 6);
        assert_eq!(muted(&ui), !was, "{key:?}: an even count of repeats, one switch");
        assert_eq!(ui.session.editor.history().undo_len(), steps + 1, "{key:?}");
    }
    let count = ui.session.editor.library().patterns.len();
    hold(&mut ui, Key::Letter('N'), Modifiers::CONTROL, 5);
    assert_eq!(ui.session.editor.library().patterns.len(), count + 1);
    // Undo, a step along the history, goes on: the pattern and both mutes.
    hold(&mut ui, Key::Letter('Z'), Modifiers::CONTROL, 2);
    assert_eq!(ui.session.editor.history().undo_len(), 0);
}

#[test]
fn a_shortcut_types_nothing_in_an_entry() {
    let mut ui = ui();
    ui.session.run(Command::RenamePattern);
    let before = typed(&ui);
    let command = Modifiers { logo: true, ..Modifiers::default() };
    for modifiers in [command, Modifiers::CONTROL] {
        ui.set_modifiers(modifiers);
        ui.key(&KeyEvent { text: Some("c".into()), ..event(Key::Letter('C')) });
        assert_eq!(typed(&ui), before);
    }
    ui.set_modifiers(Modifiers::default());
    ui.key(&KeyEvent { text: Some("c".into()), ..event(Key::Letter('C')) });
    assert_eq!(typed(&ui), format!("{before}c"));
}

#[test]
fn option_writes_its_character_on_a_mac_where_alt_opens_a_menu_elsewhere() {
    let mut ui = ui();
    ui.session.run(Command::RenamePattern);
    let before = typed(&ui);
    ui.set_modifiers(ALT);
    // `@` on a German keyboard; L opens Live.
    let at = KeyEvent { text: Some("@".into()), unmodified: Some('l'), ..event(Key::Letter('L')) };
    ui.key(&at);
    if MACOS {
        assert_eq!(open_title(&ui), None);
        assert_eq!(typed(&ui), format!("{before}@"));
        ui.session.chrome.widgets.close_entry();
        ui.key(&at);
    }
    assert_eq!(open_title(&ui), Some("Live"));
}

#[test]
fn the_letters_of_the_menus_are_those_the_layout_marks() {
    let mut ui = ui();
    // QWERTZ: the key marked Y is in the place of Z.
    ui.set_modifiers(ALT);
    ui.key(&KeyEvent { unmodified: Some('y'), ..event(Key::Letter('Z')) });
    assert_eq!(open_title(&ui), Some("Play"));
    ui.set_modifiers(Modifiers::default());
    ui.key(&event(Key::Escape));
    // AZERTY: the key marked Q is in the place of A.
    ui.set_modifiers(ALT);
    ui.key(&event(Key::Letter('F')));
    ui.set_modifiers(Modifiers::default());
    ui.key(&KeyEvent { unmodified: Some('q'), ..event(Key::Letter('A')) });
    let open = ui.session.open_menu().expect("File");
    let label = ui.session.menus()[open.menu].items[open.item.unwrap()].label().unwrap().to_owned();
    assert!(label.starts_with('Q'), "{label}");
}

#[test]
fn the_tempo_keys_work_in_every_view() {
    let mut ui = ui();
    for command in [
        Command::Grid,
        Command::PianoRoll,
        Command::Mixer,
        Command::Stage,
        Command::Jam,
        Command::Orbit,
        Command::SynthEditor,
        Command::KitEditor,
        Command::SongView,
    ] {
        ui.session.run(command);
        ui.session.chrome.widgets.focus = None;
        let before = ui.session.tempo();
        ui.key(&event(Key::Equal));
        assert_eq!(ui.session.tempo(), before + 1.0, "{command:?}");
        ui.key(&event(Key::Minus));
        assert_eq!(ui.session.tempo(), before, "{command:?}");
    }
}

#[test]
fn a_perform_key_held_is_let_go_when_the_window_loses_the_keyboard() {
    let mut ui = ui();
    ui.session.toggle_play();
    hold(&mut ui, Key::F(1), Modifiers::SHIFT, 0);
    assert_eq!(ui.session.chrome.widgets.perform_holds.len(), 1);
    ui.focus_lost();
    assert!(ui.session.chrome.widgets.perform_holds.is_empty());
    // Alt+Tab: Alt let go in the other window, or as this one comes back, opens no menu.
    ui.key(&event(Key::Alt));
    ui.focus_lost();
    ui.key(&KeyEvent { pressed: false, ..event(Key::Alt) });
    assert_eq!(open_title(&ui), None);
}

#[test]
fn the_window_s_scrollbars_hide_what_is_under_them() {
    let mut ui = ui();
    // Far smaller than the layout both ways: two bars, 12 pixels thick.
    let (width, height) = (400, 300);
    ui.set_size(width, height, Scale::ONE);
    let mut pixels = vec![0; (width * height) as usize];
    ui.draw(&mut pixels, width as usize, height as usize);
    let shown = |ui: &mut Ui| {
        let mut pixels = vec![0; (width * height) as usize];
        ui.draw(&mut pixels, width as usize, height as usize);
        pixels
    };
    let steps = ui.session.editor.history().undo_len();
    let tempo = ui.session.tempo();
    for y in (0..height - 12).step_by(4) {
        ui.pointer_moved(f64::from(width - 5), f64::from(y));
        assert_eq!(ui.session.chrome.control_hover, None, "at {y}");
        ui.pointer_pressed(Button::Right);
        ui.pointer_released(Button::Right);
        assert!(!ui.session.popup_open() && ui.session.open_menu().is_none(), "a menu at {y}");
        let before = shown(&mut ui);
        assert!(ui.wheel(ScrollDelta::Lines(0.0, -1.0)), "at {y}");
        assert!(shown(&mut ui) != before, "the window scrolls, at {y}");
        assert!(ui.wheel(ScrollDelta::Lines(0.0, 1.0)));
    }
    assert_eq!((ui.session.editor.history().undo_len(), ui.session.tempo()), (steps, tempo), "nothing hidden changed");
}
