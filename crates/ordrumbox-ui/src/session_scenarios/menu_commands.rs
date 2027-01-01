//! The menu commands as the menu bar runs them (`Session::run`): the file
//! dialog each one asks for, and what the Edit, Generate, View, Play and Song
//! menus change.

use super::super::Session;
use super::{LIBRARY, demo_session, session};
use crate::command::Command;
use crate::file_request::FileKind;
use crate::play_mode::PlayMode;
use crate::session::session_panel::PanelKey;
use crate::test_support::SIZE;
use ordrumbox_core::Library;
use ordrumbox_logic::block::StepAt;
use ordrumbox_test_support::scratch_dir;

/// Two tracks, notes on both.
const TRACKS: &str = r#"{"patterns":[{"name":"a","tracks":[
    {"name":"KICK","notes":[{"beat":0},{"beat":2}]},{"name":"SNARE","notes":[{"beat":1}]}]}]}"#;

/// What a dialog asks for, without the name a save offers.
fn kind_of(kind: &FileKind) -> &'static str {
    match kind {
        FileKind::Open(_) => "open",
        FileKind::Folder => "folder",
        FileKind::Save(_) => "save",
    }
}

fn track_names(s: &Session) -> Vec<String> {
    s.pattern().unwrap().tracks.iter().map(|t| t.name.clone()).collect()
}

fn beats(s: &Session, t: usize) -> Vec<i32> {
    s.pattern().unwrap().tracks[t].notes.iter().map(|n| n.beat).collect()
}

fn cursor_on(s: &mut Session, track: usize, beat: i32) {
    s.selection.put_cursor(StepAt { track, beat, step: 0 });
}

// ─── File ───────────────────────────────────────────────────────────────────

#[test]
fn each_file_command_asks_its_own_dialog() {
    let dir = scratch_dir("menu-file-dialogs");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    s.use_native_dialogs();
    let cases = [
        (Command::ExportSongWav, "Export song as WAV to folder", "save"),
        (Command::ExportStems, "Export pattern stems to folder", "folder"),
        (Command::ExportSongStems, "Export song stems to folder", "folder"),
        (Command::ExportSong, "Export the selected song to folder", "save"),
        (Command::ExportPatternJson, "Export pattern as JSON to folder", "save"),
        (Command::SaveProjectAs, "Save project to folder", "save"),
        (Command::ExportMapping, "Export kit mapping to folder", "save"),
        (Command::ExportKitFolder, "Export kit with its samples to folder", "folder"),
        (Command::ExportLibrary, "Export library to folder", "save"),
        (Command::ImportProject, "Import project (replaces all)", "open"),
        (Command::ImportSong, "Import song into the project", "open"),
        (Command::ImportLibrary, "Import library", "open"),
        (Command::ImportFolder, "Import folder as kit", "folder"),
        (Command::AddSample, "Add sample to the kit", "open"),
        (Command::ReplaceSample, "Replace the selected sample", "open"),
        (Command::LoadMapping, "Load kit mapping", "open"),
    ];
    for (command, title, kind) in cases {
        s.run(command);
        let request = s.take_file_request().unwrap_or_else(|| panic!("{command:?}: no dialog ({})", s.message));
        assert_eq!((request.title(), kind_of(request.kind())), (title, kind), "{command:?}");
        assert!(request.start().is_none_or(std::path::Path::is_dir), "{command:?}: {:?}", request.start());
        assert_eq!(s.take_file_request(), None, "{command:?}: asked once");
    }
}

#[test]
fn the_library_exported_from_the_menu_reads_back_whole() {
    let dir = scratch_dir("menu-export-library");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    s.use_native_dialogs();
    s.run(Command::ExportLibrary);
    let request = s.take_file_request().expect("a dialog");
    let path = dir.join("library copy.json");
    s.file_chosen(&request, Some(path.clone()));
    let (written, issues) = Library::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(issues.issues.is_empty(), "{issues:?}");
    assert_eq!(written.to_file_text(), s.editor.library().to_file_text());
}

#[test]
fn an_export_that_needs_sound_is_refused_without_a_kit() {
    let (mut s, _audio) = session(TRACKS);
    s.use_native_dialogs();
    for command in [Command::ExportSongWav, Command::ExportStems, Command::ExportSongStems] {
        s.message.clear();
        s.run(command);
        assert_eq!(s.take_file_request(), None, "{command:?}");
        assert!(!s.message.is_empty(), "{command:?}: the refusal is said");
    }
}

// ─── Edit ───────────────────────────────────────────────────────────────────

#[test]
fn a_track_is_copied_pasted_undone_redone_and_removed_from_the_edit_menu() {
    let (mut s, _audio) = session(TRACKS);
    s.run(Command::PasteTrack);
    assert_eq!(s.message, "clipboard is empty");

    cursor_on(&mut s, 0, 0);
    s.run(Command::CopyTrack);
    assert_eq!(s.message, "copied track \"KICK\" (2 notes)");
    cursor_on(&mut s, 1, 0);
    s.run(Command::PasteTrack);
    assert_eq!(track_names(&s), ["KICK", "SNARE", "KICK copy"], "pasted after the focused track");
    assert_eq!(beats(&s, 2), [0, 2]);

    s.run(Command::Undo);
    assert_eq!(track_names(&s), ["KICK", "SNARE"]);
    s.run(Command::Redo);
    assert_eq!(track_names(&s), ["KICK", "SNARE", "KICK copy"]);

    cursor_on(&mut s, 2, 0);
    s.run(Command::RemoveTrack);
    assert_eq!(track_names(&s), ["KICK", "SNARE"]);
    assert!(s.message.starts_with("track deleted"), "{}", s.message);
    cursor_on(&mut s, 1, 0);
    s.run(Command::RemoveTrack);
    cursor_on(&mut s, 0, 0);
    s.run(Command::RemoveTrack);
    assert_eq!(track_names(&s), ["KICK"], "the last track stays");
    assert!(s.message.starts_with("cannot delete the track"), "{}", s.message);

    // A step copied is no track.
    s.run(Command::CopyStep);
    s.run(Command::PasteTrack);
    assert_eq!(s.message, "no track copied");
}

#[test]
fn clear_step_empties_the_cursor_step_and_deselect_lets_go_of_the_track() {
    let (mut s, _audio) = session(TRACKS);
    cursor_on(&mut s, 0, 2);
    s.run(Command::ClearStep);
    assert_eq!(beats(&s, 0), [0]);
    s.run(Command::Undo);
    assert_eq!(beats(&s, 0), [0, 2]);

    s.run(Command::Deselect);
    s.run(Command::TrackEditor);
    assert_eq!(s.focus_track(), None);
    // Without a track, on screen either, the track commands do nothing, or say why.
    s.run(Command::RemoveTrack);
    s.run(Command::Solo);
    s.run(Command::ClearStep);
    assert_eq!(track_names(&s), ["KICK", "SNARE"]);
    assert_eq!(beats(&s, 0), [0, 2]);
    s.run(Command::RandomTrack);
    assert_eq!(s.message, "select a track first");
}

// ─── Generate, Play, View ───────────────────────────────────────────────────

#[test]
fn the_generate_menu_writes_bass_chords_and_random_notes_each_one_undo_step() {
    let (mut s, _audio) = session(TRACKS);
    for (command, part) in [(Command::GenerateBass, "bass"), (Command::GenerateChords, "chords")] {
        let before = s.pattern().unwrap().clone();
        s.run(command);
        assert!(s.message.starts_with(&format!("{part}: generated")), "{command:?}: {}", s.message);
        assert_ne!(s.pattern().unwrap(), &before, "{command:?}");
        s.run(Command::Undo);
        assert_eq!(s.pattern().unwrap(), &before, "{command:?}: undone");
    }
    cursor_on(&mut s, 1, 0);
    let before = s.pattern().unwrap().tracks[1].clone();
    s.run(Command::RandomTrack);
    assert!(s.message.starts_with("randomized \"SNARE\""), "{}", s.message);
    assert_ne!(s.pattern().unwrap().tracks[1], before);
    s.run(Command::Undo);
    assert_eq!(s.pattern().unwrap().tracks[1], before);
}

#[test]
fn solo_from_the_menu_goes_to_the_focused_track() {
    let (mut s, _audio) = session(TRACKS);
    cursor_on(&mut s, 1, 0);
    s.run(Command::Solo);
    let solos: Vec<bool> = s.pattern().unwrap().tracks.iter().map(|t| t.solo).collect();
    assert_eq!(solos, [false, true]);
    s.run(Command::Solo);
    assert!(s.pattern().unwrap().tracks.iter().all(|t| !t.solo));
}

#[test]
fn rewind_from_the_menu_takes_the_song_cursor_back_and_toasts_switch_off_and_on() {
    let (mut s, _audio) = session(TRACKS);
    s.show_mode(PlayMode::Song);
    s.transport.song_cursor = 3;
    s.run(Command::Rewind);
    assert_eq!(s.transport.song_cursor, 0);

    s.run(Command::ToggleToasts);
    assert_eq!(s.message, "toasts off");
    s.run(Command::ToggleToasts);
    assert_eq!(s.message, "toasts on");
}

// ─── Text entries ───────────────────────────────────────────────────────────

#[test]
fn pattern_tags_and_project_description_open_their_entry_and_keep_what_is_typed() {
    let (mut s, _audio) = session(TRACKS);
    s.run(Command::PatternTags);
    assert!(s.entry_open());
    for c in "funk".chars() {
        s.panel_text(c);
    }
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert!(!s.entry_open());
    assert_eq!(s.pattern().unwrap().tags, ["funk"]);

    s.run(Command::ProjectDescription);
    assert!(s.entry_open());
    for c in "night".chars() {
        s.panel_text(c);
    }
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert_eq!(s.info("description"), "night");
    s.run(Command::Undo);
    assert_eq!(s.info("description"), "");
}

// ─── Song ───────────────────────────────────────────────────────────────────

#[test]
fn the_song_menu_steps_through_removes_and_swaps_songs() {
    let dir = scratch_dir("menu-songs");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    let song_count = s.editor.library().songs.len();
    assert!(song_count >= 2, "the demo has songs to step through");
    s.run(Command::NextSong);
    assert_eq!(s.editor.selected_song(), 1);
    for _ in 1..song_count {
        s.run(Command::NextSong);
    }
    assert_eq!(s.editor.selected_song(), 0, "around to the first again");

    s.show_mode(PlayMode::Song);
    let clips = s.song().unwrap().clips.clone();
    s.run(Command::SwapParts);
    assert!(s.message.starts_with("swapped "), "{}", s.message);
    assert_ne!(s.song().unwrap().clips, clips);
    s.run(Command::Undo);
    assert_eq!(s.song().unwrap().clips, clips);

    s.run(Command::RemoveSong);
    assert_eq!(s.editor.library().songs.len(), song_count - 1);
    s.run(Command::Undo);
    assert_eq!(s.editor.library().songs.len(), song_count);
}

#[test]
fn the_song_menu_renames_the_song() {
    let dir = scratch_dir("menu-rename-song");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    let name = s.song().unwrap().name.clone();
    s.run(Command::RenameSong);
    for c in "Night".chars() {
        s.panel_text(c);
    }
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert!(name != "Night" && s.song().unwrap().name.ends_with("Night"), "{}", s.song().unwrap().name);
    s.run(Command::Undo);
    assert_eq!(s.song().unwrap().name, name);
}

#[test]
fn the_pattern_menu_deletes_the_pattern_with_its_clips_in_one_undo_step() {
    let dir = scratch_dir("menu-delete-pattern");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    let before = s.editor.library().clone();
    let id = s.song().unwrap().clips[0].pattern_id.clone();
    s.pattern_index = before.patterns.iter().position(|p| p.id == id).unwrap();
    s.run(Command::RemovePattern);
    assert!(s.message.starts_with("deleted the pattern "), "{}", s.message);
    assert!(s.editor.library().pattern(&id).is_none());
    assert!(s.editor.library().songs.iter().all(|song| song.clips.iter().all(|clip| clip.pattern_id != id)));
    assert!(s.pattern().is_some(), "another one is shown");
    s.run(Command::Undo);
    assert_eq!(s.editor.library().patterns.len(), before.patterns.len());
    assert_eq!(s.song().unwrap().clips, before.songs[s.editor.selected_song()].clips);
}

#[test]
fn the_last_pattern_is_not_deleted() {
    let (mut s, _audio) = session(TRACKS);
    assert!(!s.menu_state().can_remove_pattern, "greyed out");
    s.run(Command::RemovePattern);
    assert_eq!(s.message, "The last pattern of the library stays");
    assert_eq!(track_names(&s), ["KICK", "SNARE"]);
}

#[test]
fn the_song_menu_without_a_song_says_so() {
    let (mut s, _audio) = session(TRACKS);
    s.run(Command::NextSong);
    assert_eq!(s.message, "no song in the library");
    s.run(Command::RemoveSong);
    assert_eq!(s.message, "no song to delete");
}

#[test]
fn undoing_a_new_pattern_goes_back_to_the_one_shown_before() {
    let (mut s, _audio) = session(r#"{"patterns":[{"name":"a"},{"name":"b"},{"name":"c"}]}"#);
    let name = |s: &Session| s.pattern().unwrap().display_name().to_owned();
    for add in [Command::NewPattern, Command::DuplicatePattern] {
        s.run(add);
        assert_ne!(name(&s), "a");
        s.undo();
        assert_eq!(name(&s), "a", "{add:?}: where it was made from, not the last pattern");
    }
    assert!(s.message.starts_with("undone: duplicate pattern"), "{}", s.message);
}

#[test]
fn an_edit_is_told_as_done_and_a_clip_by_its_patterns_name() {
    let (mut s, _audio) = session(
        r#"{"patterns":[{"id":"verse-1","name":"Verse"}],
            "songs":[{"name":"s","clips":[{"pattern":"verse-1","startMeasure":0,"measureCount":1}]}]}"#,
    );
    s.run(Command::NewPattern);
    assert!(s.message.starts_with("added pattern "), "{}", s.message);
    assert!(s.editor.remove_song_clips(None, &[0]));
    s.undo();
    assert_eq!(s.message, "undone: delete clip \"Verse\"");
}

#[test]
fn evolve_with_every_track_locked_says_there_is_none_to_write() {
    let mut s = session(TRACKS).0;
    for t in 0..2 {
        cursor_on(&mut s, t, 0);
        s.run(Command::LockTrack);
    }
    s.run(Command::AutoAll);
    assert_eq!(s.message(), "evolve: no unlocked track to write lines for");
    assert!(!s.is_pattern_auto());
    s.run(Command::LockTrack);
    s.run(Command::AutoAll);
    assert_eq!(s.message(), "evolve: the unlocked tracks get new lines as they play");
}

#[test]
fn low_cpu_is_ticked_in_the_menu_and_comes_back_at_the_next_start() {
    let dir = ordrumbox_test_support::scratch_dir("low-cpu");
    let path = dir.join("settings.json");
    let open = |path: &std::path::Path| {
        let (mut s, _) = session(LIBRARY);
        s.open_settings(Some(path.to_path_buf()));
        s.load_master();
        s
    };
    let mut s = open(&path);
    assert!(!s.menu_state().is_low_cpu, "off until asked for");
    s.run(Command::LowCpu);
    assert!(s.menu_state().is_low_cpu && s.message.starts_with("low CPU on"), "{}", s.message);
    s.saving.expire_all();
    assert_eq!(s.flush_output(), None, "saved");
    let mut again = open(&path);
    assert!(again.menu_state().is_low_cpu);
    again.run(Command::LowCpu);
    assert!(!again.menu_state().is_low_cpu && again.message == "low CPU off");
    std::fs::write(&path, r#"{"lowCpu":3}"#).unwrap();
    let wrong = open(&path);
    assert!(!wrong.menu_state().is_low_cpu);
    assert_eq!(wrong.status, ["settings.json: lowCpu: not true or false, off"]);
}
