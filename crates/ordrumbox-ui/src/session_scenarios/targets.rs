//! A gesture, a menu, an entry or an export keeps the target it was started
//! on, whatever the song, a MIDI note or an MCP client changes meanwhile.

use super::super::Session;
use super::super::session_types::Workspace;
use super::{demo_session, run, session};
use crate::command::Command;
use crate::file_request::{Export, FileRequest};
use crate::overlay_key::OverlayKey;
use crate::play_mode::PlayMode;
use crate::session::session_panel::PanelKey;
use crate::test_support::SIZE;
use crate::ui_input::Button;
use ordrumbox_core::json;
use ordrumbox_engine::AudioSide;
use ordrumbox_test_support::scratch_dir;

/// A song of a measure of `a`, then one of `b`.
const SONG: &str = r#"{"songs":[{"name":"s","bpm":120,"clips":[
        {"pattern":"a","startMeasure":0,"measureCount":1},{"pattern":"b","startMeasure":1,"measureCount":1}]}],
    "patterns":[{"name":"a","tracks":[{"name":"KICK","notes":[{"beat":0}]},{"name":"SNARE"}]},
        {"name":"b","tracks":[{"name":"KICK","notes":[{"beat":0},{"beat":2}]},{"name":"CHH"}]}]}"#;

/// Three tracks, a note on each.
const TRACKS: &str = r#"{"patterns":[{"name":"a","tracks":[{"name":"KICK","notes":[{"beat":0}]},
    {"name":"SNARE","notes":[{"beat":1}]},{"name":"CHH","notes":[{"beat":2}]}]},{"name":"b"}]}"#;

/// The song playing `a`, shown in `view`, 0.75 measure from `b`.
fn playing(view: Workspace) -> (Session, AudioSide) {
    let (mut s, mut audio) = session(SONG);
    s.set_size(SIZE);
    s.show_mode(PlayMode::Song);
    s.show_view(view.view_button());
    s.toggle_play();
    run(&mut s, &mut audio, 4000);
    assert_eq!((s.pattern_index, s.workspace), (0, view));
    (s, audio)
}

/// The song goes on into `b`.
fn into_b(s: &mut Session, audio: &mut AudioSide) {
    run(s, audio, 14_000);
    assert_eq!(s.song_clip_playing().map(|clip| clip.pattern_index), Some(1));
}

fn call(s: &mut Session, tool: &str, args: &str) {
    s.mcp_call(tool, &json::parse(args).unwrap()).unwrap();
}

fn cell(s: &Session, t: usize, beat: i32) -> (i32, i32) {
    s.grid_layout(SIZE).unwrap().cell_rect(t, beat, 0, s.track(t).unwrap()).unwrap().center()
}

/// The beats of the notes of track `t` of pattern `p`.
fn beats(s: &Session, p: usize, t: usize) -> Vec<i32> {
    s.editor.library().patterns[p].tracks[t].notes.iter().map(|n| n.beat).collect()
}

/// The dialog of `command`, asked now.
fn asked(s: &mut Session, command: Command) -> FileRequest {
    s.run(command);
    s.take_file_request().expect("a dialog")
}

#[test]
fn a_note_held_while_the_song_changes_pattern_moves_in_its_own() {
    let (mut s, mut audio) = playing(Workspace::Grid);
    let ((x, y), to) = (cell(&s, 0, 0), cell(&s, 0, 3));
    assert!(s.grid_press(SIZE, x, y));
    into_b(&mut s, &mut audio);
    assert_eq!(s.pattern_index, 0, "the pattern stays while a note is held");
    s.mouse_move(SIZE, to.0, to.1, false);
    s.mouse_up();
    assert_eq!((beats(&s, 0, 0), beats(&s, 1, 0)), (vec![3], vec![0, 2]));
    run(&mut s, &mut audio, 256);
    assert_eq!(s.pattern_index, 1, "let go: the song is followed again");
}

#[test]
fn a_menu_an_entry_and_a_window_open_keep_the_pattern_shown() {
    let (mut s, mut audio) = playing(Workspace::Grid);
    s.track_menu(1, 10, 10);
    into_b(&mut s, &mut audio);
    assert_eq!(s.pattern_index, 0);
    s.pick_labelled("Delete track");
    let tracks = |s: &Session, p: usize| s.editor.library().patterns[p].tracks.len();
    assert_eq!((tracks(&s, 0), tracks(&s, 1)), (1, 2));

    let (mut s, mut audio) = playing(Workspace::Grid);
    s.run(Command::PatternInfo);
    into_b(&mut s, &mut audio);
    s.panel_text('!');
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    let names: Vec<_> = s.editor.library().patterns.iter().map(|p| p.display_name().to_owned()).collect();
    assert_eq!(names, ["a!", "b"]);

    let (mut s, mut audio) = playing(Workspace::Grid);
    s.run(Command::Humanize);
    assert!(s.overlay_open());
    into_b(&mut s, &mut audio);
    let b = s.editor.library().patterns[1].clone();
    s.overlay_key(OverlayKey::Enter);
    assert_eq!(s.pattern_index, 0);
    assert_eq!(s.editor.library().patterns[1], b, "the other pattern is left as it was");
}

#[test]
fn an_edit_or_a_choice_from_elsewhere_lets_go_of_what_it_would_turn_elsewhere() {
    // A menu open on SNARE, and KICK removed by an MCP client.
    let (mut s, _audio) = session(TRACKS);
    s.set_size(SIZE);
    s.track_menu(1, 10, 10);
    call(&mut s, "listPatterns", "{}");
    assert!(s.popup_open(), "a tool that only reads leaves it open");
    call(&mut s, "removeTrack", r#"{"patternName":"a","trackName":"KICK"}"#);
    assert!(!s.popup_open());

    // A note held, and the pattern changed by a MIDI note.
    let (x, y) = cell(&s, 0, 1);
    assert!(s.grid_press(SIZE, x, y));
    assert!(s.select_pattern_now(1));
    assert!(s.held().is_none());

    // An entry open: closed and said, but for the project's own.
    s.run(Command::PatternInfo);
    call(&mut s, "selectPattern", r#"{"patternName":"a"}"#);
    assert!(!s.entry_open());
    assert!(s.message.ends_with("its text not applied"), "{}", s.message);
    s.text_entry(crate::panel::Id::ProjectName);
    call(&mut s, "selectPattern", r#"{"patternName":"b"}"#);
    assert!(s.entry_open());
}

#[test]
fn a_note_dragged_in_the_roll_is_let_go_when_its_place_changes() {
    let (mut s, _audio) =
        session(r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","notes":[{"beat":0},{"beat":1},{"beat":2}]}]}]}"#);
    s.set_size(SIZE);
    s.select_roll_track(0);
    s.toggle_piano_roll();
    let layout = s.roll_layout(SIZE);
    let r = layout.note_rect(&s.roll_view(&layout).unwrap(), 1).unwrap();
    let cell = layout.cell;
    // The body moves the note, the right edge draws it out.
    for (x, y) in [r.center(), (r.right() - 1, r.y + r.h / 2)] {
        assert!(s.roll_click(SIZE, x, y, Button::Left));
        assert!(s.editor.delete_note(0, 0, 0), "deleted by the keyboard, under the mouse");
        let left = s.editor.library().patterns[0].clone();
        s.mouse_move(SIZE, x + cell, y, false);
        s.mouse_up();
        assert_eq!(s.editor.library().patterns[0], left, "no other note takes the drag");
        s.undo();
    }
}

#[test]
fn a_drag_is_one_undo_step_however_long_it_pauses() {
    let (mut s, _audio) = session(TRACKS);
    s.set_size(SIZE);
    s.toggle_mixer();
    let before = s.editor.library().clone();
    let id = crate::panel::Id::TrackVolume(0);
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    let rect = layout.items.iter().find(|item| item.id == Some(id)).expect("the fader").rect;
    let (x, y) = rect.center();
    let mut now = 0.0;
    let mut drag = |s: &mut Session| {
        s.editor.set_clock(Some(now));
        s.mouse_down(SIZE, x, y, Button::Left, true);
        for moved in 1..4 {
            now += 1000.0;
            s.editor.set_clock(Some(now));
            assert!(s.mouse_move(SIZE, x, y + moved * 6, true));
        }
        s.mouse_up();
        // Not a double-click.
        s.chrome.widgets.last_click.forget();
    };
    drag(&mut s);
    let first = s.editor.library().clone();
    drag(&mut s);
    assert_eq!(s.editor.history().undo_len(), 2, "a step a drag, close as they are");
    s.undo();
    assert_eq!(s.editor.library(), &first);
    s.undo();
    assert_eq!(s.editor.library(), &before);
}

#[test]
fn a_track_deleted_takes_the_zone_with_it() {
    use ordrumbox_logic::block::StepAt;
    let (mut s, _audio) = session(TRACKS);
    s.set_size(SIZE);
    s.selection.put_cursor(StepAt { track: 1, beat: 0, step: 0 });
    s.extend_zone_to(1, 3, 3);
    assert!(s.selection.zone.is_some());
    s.remove_track();
    assert_eq!((s.selection.zone, s.selection.zone_anchor), (None, None));
    assert_eq!(beats(&s, 0, 1), [2], "CHH, under it, is not in a zone Delete would empty");
}

#[test]
fn an_export_writes_what_was_shown_when_it_was_asked() {
    let dir = scratch_dir("export-target");
    let (mut s, _audio) = session(SONG);
    s.use_native_dialogs();
    let request = asked(&mut s, Command::ExportPatternJson);
    call(&mut s, "selectPattern", r#"{"patternName":"b"}"#);
    let path = dir.join("a.json");
    s.file_chosen(&request, Some(path.clone()));
    let written = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written.get("name").and_then(|v| v.as_str()), Some("a"), "{}", s.message);
    assert!(s.message.starts_with("Pattern \"a\" exported"), "{}", s.message);

    // The file there already, and the pattern changed before the yes.
    s.show_pattern(0);
    let target = s.export_target(Export::PatternJson).unwrap();
    s.export_to(Export::PatternJson, &target, &dir);
    let named = dir.join(s.export_file_name(Export::PatternJson).unwrap());
    let first = std::fs::read(&named).unwrap();
    s.export_to(Export::PatternJson, &target, &dir);
    assert!(s.notice_confirm_open());
    s.select_pattern_now(1);
    s.run_confirm();
    assert_eq!(std::fs::read(&named).unwrap(), first);

    // The pattern gone: said, nothing written.
    s.show_pattern(0);
    let request = asked(&mut s, Command::ExportPatternJson);
    call(&mut s, "removePattern", r#"{"patternName":"a"}"#);
    let gone = dir.join("gone.json");
    s.file_chosen(&request, Some(gone.clone()));
    assert_eq!(s.message, "not exported: the pattern chosen is no longer there");
    assert!(!gone.exists());
}

#[test]
fn a_sample_picked_goes_to_the_kit_it_was_asked_for() {
    let dir = scratch_dir("sample-target");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    let folder = dir.join("other");
    std::fs::create_dir_all(&folder).unwrap();
    let buffer = ordrumbox_dsp::SampleBuffer::mono(vec![0.5; 800], super::RATE as u32);
    let file = folder.join("Kick.wav");
    std::fs::write(&file, ordrumbox_engine::wav::encode_float(&buffer).unwrap()).unwrap();
    s.drop_path(&folder, crate::session::WavDrop::Add);
    let other = s.kit_index;
    s.choose_kit(0);
    let counts = |s: &Session| (s.kits.kits()[0].samples.len(), s.kits.kits()[other].samples.len());
    let (first, second) = counts(&s);
    s.use_native_dialogs();
    let request = asked(&mut s, Command::AddSample);
    s.choose_kit(other);
    s.file_chosen(&request, Some(file));
    assert_eq!(counts(&s), (first + 1, second), "{}", s.message);
    assert_eq!(s.kit_index, 0, "the kit it went to is shown");
}
