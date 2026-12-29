//! Each view from the keyboard, through [`Ui`] as the window sends the keys:
//! opened, worked in and left; the menus walked; a file dropped.

use std::fs;

use super::super::Session;
use super::super::session_types::MainEditor;
use super::{RATE, WINDOW, demo_session, listen};
use crate::command::Command;
use crate::menu::Open;
use crate::panel::ViewButton;
use crate::ui::Ui;
use crate::ui_input::{Key, KeyEvent, Modifiers};
use ordrumbox_core::Library;
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::{AudioSide, wav};
use ordrumbox_logic::block::StepAt;
use ordrumbox_test_support::{ScratchDir, scratch_dir};

const LIBRARY: &str = r#"{"patterns":[{"id":"b1","name":"beat","bpm":120,"tracks":[
        {"name":"KICK","notes":[{"beat":0},{"beat":2}]},{"name":"SNARE","notes":[{"beat":1}]},{"name":"CHH"}]}],
    "songs":[{"id":"s1","name":"song","clips":[
        {"pattern":"b1","startMeasure":0,"measureCount":1},{"pattern":"b1","startMeasure":4,"measureCount":1}]}]}"#;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers { alt: true, ..Modifiers::NONE };

/// The window on [`LIBRARY`], the demo's kits and sound; its samples go to folder `name`.
fn ui(name: &str) -> (Ui, AudioSide, ScratchDir) {
    let dir = scratch_dir(name);
    let (mut session, audio) = demo_session(&dir.join("samples"));
    session.put_library(Library::parse(LIBRARY).unwrap().0, "the test's library");
    let mut ui = Ui::new(session);
    ui.set_size(WINDOW.0, WINDOW.1, WINDOW.2);
    ui.session.set_size(WINDOW);
    (ui, audio, dir)
}

/// `key` pressed and let go, `modifiers` held; whether the press was taken.
fn press_with(ui: &mut Ui, key: Key, modifiers: Modifiers) -> bool {
    ui.set_modifiers(modifiers);
    let event = |pressed| KeyEvent { key, pressed, repeat: false, text: None, unmodified: None };
    let taken = ui.key(&event(true));
    ui.key(&event(false));
    ui.set_modifiers(Modifiers::default());
    taken
}

fn press(ui: &mut Ui, key: Key) {
    assert!(press_with(ui, key, Modifiers::default()), "{key:?} does nothing");
}

/// The menus opened with Alt alone.
fn open_menus(ui: &mut Ui) {
    press_with(ui, Key::Alt, Modifiers::default());
    assert!(ui.session.open_menu().is_some(), "Alt opens the menus");
}

/// The energy heard over the next `frames`.
fn heard(ui: &mut Ui, audio: &mut AudioSide, frames: usize) -> f64 {
    super::run(&mut ui.session, audio, frames)
}

fn edited_track(s: &Session) -> &str {
    s.editor_track().and_then(|t| s.track(t)).map_or("", |t| t.name.as_str())
}

#[test]
fn the_menus_are_walked_and_a_command_run() {
    let (mut ui, _audio, _dir) = ui("keys-menu");
    let title = |ui: &Ui| ui.session.menus()[ui.session.open_menu().expect("a menu open").menu].title;
    let label = |ui: &Ui| {
        let Open { menu, item } = ui.session.open_menu().unwrap();
        ui.session.menus()[menu].items[item.expect("an item")].label().unwrap().to_owned()
    };
    open_menus(&mut ui);
    let first = title(&ui);
    press(&mut ui, Key::ArrowRight);
    assert_ne!(title(&ui), first);
    press(&mut ui, Key::ArrowLeft);
    assert_eq!(title(&ui), first);
    let top = label(&ui);
    press(&mut ui, Key::ArrowDown);
    assert_ne!(label(&ui), top);
    press(&mut ui, Key::End);
    let last = label(&ui);
    press(&mut ui, Key::ArrowDown);
    assert_eq!(label(&ui), top, "round again after {last}");
    press(&mut ui, Key::Home);
    press(&mut ui, Key::ArrowUp);
    assert_eq!(label(&ui), last);
    press(&mut ui, Key::Escape);
    assert!(ui.session.open_menu().is_none());

    // Alt+E, then the letter of the command, then ENTER: every note selected, then cleared.
    assert!(press_with(&mut ui, Key::Letter('E'), ALT));
    assert_eq!(title(&ui), "Edit");
    let select_all = |ui: &Ui| {
        let Open { menu, item } = ui.session.open_menu().unwrap();
        ui.session.menus()[menu].items[item.unwrap()].runnable() == Some(Command::SelectAll)
    };
    let mut tries = 0;
    while !select_all(&ui) {
        press(&mut ui, Key::Letter('S'));
        tries += 1;
        assert!(tries < 20, "Select all is not reached by its letter");
    }
    press(&mut ui, Key::Enter);
    assert!(ui.session.open_menu().is_none());
    press(&mut ui, Key::Delete);
    assert!(ui.session.pattern().unwrap().tracks.iter().all(|t| t.notes.is_empty()));
}

#[test]
fn the_grid_accents_and_clears() {
    let (mut ui, _audio, _dir) = ui("keys-grid");
    let is_accented = |ui: &Ui| ui.session.track(0).unwrap().notes.iter().any(|n| n.velocity > 0.99);
    // The cursor on the kick of the first beat.
    press(&mut ui, Key::ArrowRight);
    assert_eq!(ui.session.selection.cursor, Some(StepAt::FIRST));
    let before = ui.session.track(0).unwrap().notes[0].clone();
    press(&mut ui, Key::Letter('L'));
    assert!(ui.session.message().starts_with("accent on KICK"), "{}", ui.session.message());
    assert!(is_accented(&ui));
    press(&mut ui, Key::Letter('L'));
    assert!(ui.session.message().starts_with("no accent on KICK"), "{}", ui.session.message());
    assert!(ui.session.track(0).unwrap().notes[0].velocity <= before.velocity.max(0.99));

    let library = ui.session.editor.library().clone();
    ui.session.run(Command::ClearPattern);
    assert!(ui.session.pattern().unwrap().tracks.iter().all(|t| t.notes.is_empty()));
    ui.session.undo();
    assert_eq!(ui.session.editor.library(), &library);
}

#[test]
fn the_piano_roll_writes_moves_and_deletes_a_note() {
    let (mut ui, _audio, _dir) = ui("keys-roll");
    press(&mut ui, Key::F(4));
    assert_eq!(ui.session.main_editor(), MainEditor::PianoRoll);
    let count = |ui: &Ui| ui.session.track(ui.session.editor_track().unwrap()).unwrap().notes.len();
    let before = count(&ui);
    press(&mut ui, Key::ArrowRight);
    press(&mut ui, Key::ArrowUp);
    press(&mut ui, Key::Enter);
    assert_eq!(count(&ui), before + 1);
    let pitch = |ui: &Ui| {
        let (t, n) = ui.session.selection.selected.expect("the note added is selected");
        ui.session.track(t).unwrap().notes[n].pitch
    };
    let low = pitch(&ui);
    assert!(press_with(&mut ui, Key::ArrowUp, ALT));
    assert_eq!(pitch(&ui), low + 1.0);
    press(&mut ui, Key::Delete);
    assert_eq!(count(&ui), before);
    // Escape lets the cursor go, then leaves.
    press(&mut ui, Key::Escape);
    assert_eq!(ui.session.main_editor(), MainEditor::PianoRoll);
    press(&mut ui, Key::Escape);
    assert_eq!(ui.session.main_editor(), MainEditor::Grid);
}

#[test]
fn the_song_view_selects_moves_and_removes_clips() {
    let (mut ui, _audio, _dir) = ui("keys-song");
    press(&mut ui, Key::F(3));
    assert_eq!(ui.session.main_editor(), MainEditor::Song);
    press(&mut ui, Key::ArrowRight);
    assert_eq!(ui.session.message(), "cursor at measure 2");
    press(&mut ui, Key::ArrowLeft);
    press(&mut ui, Key::ArrowLeft);
    assert_eq!(ui.session.message(), "cursor at measure 1", "stops at the start");
    let starts = |ui: &Ui| ui.session.song().unwrap().clips.iter().map(|c| c.start_measure).collect::<Vec<_>>();
    assert!(!press_with(&mut ui, Key::Delete, Modifiers::default()), "no clip selected");
    assert!(press_with(&mut ui, Key::Letter('A'), Modifiers::CONTROL));
    assert!(press_with(&mut ui, Key::ArrowRight, ALT));
    assert_eq!(starts(&ui), [1, 5]);
    assert!(press_with(&mut ui, Key::ArrowLeft, ALT));
    assert_eq!(starts(&ui), [0, 4]);
    // Escape lets the clips go before it leaves the song.
    press(&mut ui, Key::Escape);
    assert_eq!(ui.session.main_editor(), MainEditor::Song);
    assert!(press_with(&mut ui, Key::Letter('A'), Modifiers::CONTROL));
    press(&mut ui, Key::Delete);
    assert!(starts(&ui).is_empty());
    press(&mut ui, Key::Escape);
    assert_eq!(ui.session.main_editor(), MainEditor::Grid);
}

#[test]
fn the_mixer_and_the_stage_go_from_track_to_track() {
    let (mut ui, _audio, _dir) = ui("keys-mixer");
    press(&mut ui, Key::F(12));
    assert_eq!(ui.session.main_editor(), MainEditor::Mixer);
    press(&mut ui, Key::ArrowRight);
    assert_eq!(edited_track(&ui.session), "SNARE");
    press(&mut ui, Key::ArrowLeft);
    assert_eq!(edited_track(&ui.session), "KICK");
    press(&mut ui, Key::Escape);
    assert_eq!(ui.session.main_editor(), MainEditor::Grid);

    assert!(press_with(&mut ui, Key::Digit(6), Modifiers::CONTROL));
    assert_eq!(ui.session.main_editor(), MainEditor::Stage);
    press(&mut ui, Key::ArrowDown);
    assert_eq!(edited_track(&ui.session), "SNARE");
    // Alt moves it: to the left, and back in the room, which is quieter.
    let before = ui.session.track(1).unwrap().clone();
    assert!(press_with(&mut ui, Key::ArrowLeft, ALT));
    assert!(press_with(&mut ui, Key::ArrowUp, ALT));
    let moved = ui.session.track(1).unwrap();
    assert!(moved.pan < before.pan && moved.volume < before.volume, "{} {}", moved.pan, moved.volume);
    press(&mut ui, Key::Escape);
    assert_eq!(ui.session.main_editor(), MainEditor::Grid);
}

#[test]
fn the_kit_editor_and_its_map_play_their_sounds() {
    let (mut ui, mut audio, _dir) = ui("keys-kit");
    assert!(press_with(&mut ui, Key::Letter('K'), Modifiers::CONTROL));
    assert_eq!(ui.session.kit_list(), Some((0, 4)));
    press(&mut ui, Key::ArrowDown);
    assert_eq!(ui.session.kit_list(), Some((1, 4)));
    press(&mut ui, Key::ArrowUp);
    assert_eq!(heard(&mut ui, &mut audio, 1024), 0.0);
    press(&mut ui, Key::Enter);
    assert!(heard(&mut ui, &mut audio, 1024) > 0.0);
    // A sample removed cannot be undone: asked first.
    press(&mut ui, Key::Delete);
    assert!(ui.session.notice_confirm_open());
    press(&mut ui, Key::Escape);
    assert_eq!(ui.session.kit_list(), Some((0, 4)));
    press(&mut ui, Key::Escape);
    assert_eq!(ui.session.main_editor(), MainEditor::Grid);

    ui.session.run(Command::TryOtherSounds);
    assert!(ui.session.is_sound_map_open());
    assert_eq!(edited_track(&ui.session), "KICK");
    press(&mut ui, Key::ArrowDown);
    assert_eq!(edited_track(&ui.session), "SNARE");
    press(&mut ui, Key::ArrowRight);
    assert_eq!(ui.session.message(), "piano octave +1");
    press(&mut ui, Key::Escape);
    assert!(!ui.session.is_sound_map_open());
}

#[test]
fn the_synth_editor_shifts_its_piano_and_is_left() {
    let (mut ui, _audio, _dir) = ui("keys-synth");
    press(&mut ui, Key::F(6));
    assert_eq!(ui.session.main_editor(), MainEditor::Synth);
    press(&mut ui, Key::ArrowLeft);
    assert_eq!(ui.session.message(), "piano octave -1");
    press(&mut ui, Key::Escape);
    assert_eq!(ui.session.main_editor(), MainEditor::Grid);
}

#[test]
fn a_wav_dropped_on_the_window_joins_the_kit_or_replaces_with_shift() {
    let (mut ui, mut audio, dir) = ui("keys-drop");
    let file = dir.join("Snare99.wav");
    let buffer = SampleBuffer::mono((0..800).map(|i| 0.5 * (i as f32 * 0.3).sin()).collect(), RATE as u32);
    fs::write(&file, wav::encode_float(&buffer).unwrap()).unwrap();
    // A menu open is closed by the drop.
    open_menus(&mut ui);
    assert!(ui.drop_path(&file));
    assert_eq!(ui.session.kit_list(), Some((4, 5)), "added, and shown: {}", ui.session.message());
    ui.session.kit_click(4);
    assert!(heard(&mut ui, &mut audio, 1024) > 0.0);
    ui.session.kit_select(1);
    ui.set_modifiers(SHIFT);
    assert!(ui.drop_path(&file));
    assert_eq!(ui.session.kit_list(), Some((0, 5)), "replaced, not added");
    assert_eq!(ui.session.kits.kits()[0].samples[0].display_name, "Snare99.wav");
}

/// The song played from the song view is the one heard and shown.
#[test]
fn space_with_shift_plays_the_song() {
    let (mut ui, mut audio, _dir) = ui("keys-play");
    assert!(press_with(&mut ui, Key::Space, SHIFT));
    let sound = listen(&mut ui.session, &mut audio, 4000, |_, _| {});
    assert!(ui.session.is_song_playing() && sound.iter().any(|v| *v != 0.0));
    press(&mut ui, Key::Space);
    assert!(!ui.session.is_playing());
}

#[test]
fn a_view_s_button_pressed_again_goes_back_to_the_grid_as_its_key_does() {
    let (mut ui, _audio, _dir) = ui("keys-views");
    let shown = |ui: &Ui| (ui.session.main_editor(), ui.session.kit_editor.is_open());
    let grid = (MainEditor::Grid, false);
    for (n, view) in (1..).zip(ViewButton::ALL).filter(|(_, view)| *view != ViewButton::Grid) {
        ui.session.press_view_button(view);
        let there = shown(&ui);
        assert_ne!(there, grid, "{view:?}: shown");
        ui.session.press_view_button(view);
        assert_eq!(shown(&ui), grid, "{view:?}: its button again");
        assert!(press_with(&mut ui, Key::Digit(n), Modifiers::CONTROL));
        assert_eq!(shown(&ui), there, "{view:?}: Ctrl+{n}");
        assert!(press_with(&mut ui, Key::Digit(n), Modifiers::CONTROL));
        assert_eq!(shown(&ui), grid, "{view:?}: Ctrl+{n} again");
    }
}

#[test]
fn the_help_line_leaves_with_the_view_it_was_about() {
    let (mut ui, _audio, _dir) = ui("hint-follows-view");
    press_with(&mut ui, Key::F(3), Modifiers::NONE);
    let (width, height, _) = WINDOW;
    let on_clip = (0..height).step_by(4).flat_map(|y| (0..width).step_by(4).map(move |x| (x, y))).find(|&(x, y)| {
        ui.pointer_moved(f64::from(x), f64::from(y));
        ui.session.hint().is_some_and(|hint| hint.starts_with("CLIP "))
    });
    assert!(on_clip.is_some(), "a clip is shown");
    press_with(&mut ui, Key::F(12), Modifiers::NONE);
    assert!(ui.session.hint().is_none_or(|hint| !hint.starts_with("CLIP ")), "{:?}", ui.session.hint());
}

/// PANIC cuts the sound whatever is open over the view, which stays open.
#[test]
fn f10_cuts_the_sound_from_anywhere() {
    let (mut ui, mut audio, _dir) = ui("keys-panic");
    let mut cut = |ui: &mut Ui, from: &str| {
        // From a stop, so that the kick of the first beat sounds.
        ui.session.toggle_play();
        assert!(heard(ui, &mut audio, 1024) > 0.0, "{from}: the kick");
        press(ui, Key::F(10));
        assert_eq!(ui.session.message(), "panic: every sound cut", "{from}");
        heard(ui, &mut audio, 512);
        assert_eq!(heard(ui, &mut audio, 1024), 0.0, "{from}: silent");
        assert!(ui.session.is_playing(), "{from}: it plays on");
        ui.session.toggle_play();
        heard(ui, &mut audio, 4096);
    };
    cut(&mut ui, "the grid");
    open_menus(&mut ui);
    cut(&mut ui, "a menu");
    assert!(ui.session.open_menu().is_some(), "the menu stays");
    press(&mut ui, Key::Escape);
    ui.session.run(Command::SearchMenus);
    cut(&mut ui, "a dialog");
    assert!(ui.session.overlay_open(), "the dialog stays");
}
