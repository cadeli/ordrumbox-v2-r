//! Files out and back in: kits, synth presets and songs.

use super::super::Session;
use super::super::session_files::{SYNTHS_FILE_NAME, WavSource};
use super::{KICKS, RATE, bank, demo_session, draw, run, session};
use crate::command::Command;
use crate::file_request::{Export, FileKind};
use crate::overlay_key::OverlayKey;
use crate::panel::{Step, SynthButton};
use crate::picker::Outcome;
use crate::session::WavDrop;
use crate::synths::{merged_synths, read_user_synths};
use crate::view::NoticeButton;
use ordrumbox_core::{Library, json};
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::{AudioSide, SynthPresets, wav};
use ordrumbox_system::store;
use ordrumbox_test_support::scratch_dir;
use std::path::Path;

// ─── Files out and back in ──────────────────────────────────────────────────

/// A WAV file of `frames` frames of a sine at `level`.
fn write_wav(path: &Path, level: f32, frames: usize) -> Vec<u8> {
    let buffer = SampleBuffer::mono((0..frames).map(|i| level * (i as f32 * 0.3).sin()).collect(), RATE as u32);
    let bytes = wav::encode_float(&buffer).unwrap();
    std::fs::write(path, &bytes).unwrap();
    bytes
}

/// Sample `sample` of the kit in use, clicked in the kit editor: the energy heard.
fn heard(s: &mut Session, audio: &mut AudioSide, sample: usize) -> f64 {
    s.kit_click(sample);
    run(s, audio, 1024)
}

#[test]
fn a_wav_export_plays_the_master_as_the_mixer_has_it() {
    let dir = scratch_dir("export-master");
    let (mut s, _audio) = session(KICKS);
    s.render = s.render_setup(&bank(RATE as u32), "x".into());
    let mut peak = |volume: f64| {
        s.set_master_value("volume", volume);
        let path = dir.join(format!("{volume}.wav"));
        s.write_wav(WavSource::Pattern { index: 0, loop_count: 1 }, &path).unwrap();
        let file = wav::decode(&std::fs::read(&path).unwrap()).unwrap();
        file.left().iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
    };
    assert!(peak(1.0) > 0.1);
    assert_eq!(peak(0.0), 0.0, "silent from the first hit on");
}

#[test]
fn a_folder_dropped_becomes_a_kit_and_a_wav_dropped_with_shift_replaces_a_sample() {
    let dir = scratch_dir("kit-files");
    let samples = dir.join("samples");
    let (mut s, mut audio) = demo_session(&samples);
    let kit_count = s.kits.kits().len();

    // A folder of WAV files, with a file that is not one and one that does not decode.
    let folder = dir.join("my kit");
    std::fs::create_dir_all(&folder).unwrap();
    let kick = write_wav(&folder.join("Kick01.wav"), 0.8, 800);
    let snare = write_wav(&folder.join("Snare.wav"), 0.5, 800);
    std::fs::write(folder.join("broken.wav"), b"not a wav").unwrap();
    std::fs::write(folder.join("notes.txt"), b"not audio").unwrap();
    s.drop_path(&folder, WavDrop::Add);
    assert_eq!(
        s.message,
        "imported 2 files into kit \"my kit\" (not imported: broken.wav: Failed to decode WAV: not a RIFF/WAVE file)"
    );
    assert_eq!(s.kits.kits().len(), kit_count + 1);
    assert_eq!(s.kit_index, kit_count);
    let keys: Vec<Option<&str>> = s.kits.kits()[kit_count].samples.iter().map(|i| i.key.as_deref()).collect();
    assert_eq!(keys, [Some("KICK"), Some("SNARE")]);
    assert_eq!(s.kit_list(), Some((0, 2)), "the kit editor is on its first sample");
    // The audio is kept in the user's samples folder, as it came, in a folder of the kit's.
    assert_eq!(std::fs::read(samples.join("imported/my_kit/Kick01.wav")).unwrap(), kick);
    assert_eq!(std::fs::read(samples.join("imported/my_kit/Snare.wav")).unwrap(), snare);
    let loud = heard(&mut s, &mut audio, 0);
    assert!(loud > 0.0, "the imported sample is heard");
    draw(&mut s);

    // Shift + a WAV dropped: new audio for the selected sample, same url.
    let quiet = dir.join("quiet.wav");
    write_wav(&quiet, 0.1, 800);
    s.drop_path(&quiet, WavDrop::Replace);
    assert_eq!(s.message, "Replaced with \"quiet.wav\"");
    let sample = &s.kits.kits()[kit_count].samples[0];
    assert_eq!(
        (sample.path.as_str(), sample.display_name.as_str(), sample.key.as_deref()),
        ("imported/my_kit/Kick01.wav", "quiet.wav", Some("KICK"))
    );
    let saved = wav::decode(&std::fs::read(samples.join("imported/my_kit/Kick01.wav")).unwrap()).unwrap();
    assert_eq!(saved.left(), wav::decode(&std::fs::read(&quiet).unwrap()).unwrap().left());
    let replaced = heard(&mut s, &mut audio, 0);
    assert!(replaced > 0.0 && replaced * 10.0 < loud, "the new audio is heard: {replaced} vs {loud}");
    assert_eq!(s.kits.kits()[kit_count].samples.len(), 2, "replaced, not added");

    // A file that does not decode replaces nothing.
    s.drop_path(&folder.join("broken.wav"), WavDrop::Replace);
    assert!(s.message.contains(": Failed to decode WAV"), "{}", s.message);
    assert_eq!(s.kits.kits()[kit_count].samples[0].display_name, "quiet.wav");

    // The folder again: the kit of that name is replaced, not doubled.
    s.drop_path(&folder, WavDrop::Add);
    assert_eq!(s.kits.kits().len(), kit_count + 1);
    assert_eq!(s.kits.kits()[kit_count].samples[0].display_name, "Kick01.wav");
    let back = heard(&mut s, &mut audio, 0);
    assert!(back > replaced * 10.0, "the folder's audio is back: {back} vs {replaced}");

    // A folder without audio: no kit.
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    s.drop_path(&empty, WavDrop::Add);
    assert_eq!(s.message, format!("{}: no WAV file in it", empty.display()));
    assert_eq!(s.kits.kits().len(), kit_count + 1);
    draw(&mut s);
}

#[test]
fn a_json_dropped_is_read_as_a_project_or_a_kit_mapping() {
    let dir = scratch_dir("json-drop");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    let kit_count = s.kits.kits().len();
    // A project: the import asks first, as from its picker.
    let project = dir.join("song.json");
    std::fs::write(&project, r#"{"name":"song","patterns":[{"name":"verse","tracks":[{"name":"KICK"}]}]}"#).unwrap();
    s.drop_path(&project, WavDrop::Add);
    assert!(s.notice_confirm_open(), "a project, not a kit mapping: {}", s.message);
    s.set_confirm_focus(NoticeButton::Run);
    s.run_confirm();
    assert_eq!(s.pattern().and_then(|p| p.name.as_deref()), Some("verse"));
    // Anything else: a kit mapping, refused here as one.
    let mapping = dir.join("kit.json");
    std::fs::write(&mapping, r#"{"name":"dropped","samples":[]}"#).unwrap();
    s.drop_path(&mapping, WavDrop::Add);
    assert!(!s.notice_confirm_open());
    assert!(s.message.starts_with("Invalid kit mapping"), "{}", s.message);
    assert_eq!(s.kits.kits().len(), kit_count);
}

#[test]
fn synth_presets_exported_are_imported_and_saved_ones_read_at_start() {
    let dir = scratch_dir("synth-files");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    let presets = |text: &str| SynthPresets::from_json(&json::parse(text).unwrap()).unwrap();
    s.set_asset_synths(presets(r#"{"bass":{"vco1":{"gain":0.5}},"lead":{"vco1":{"gain":0.25}}}"#));
    let exported = s.synths.presets().to_json().to_json();

    // Export, from the synth editor's preset bar: a folder picked.
    s.run(Command::SynthEditor);
    s.synth_button(SynthButton::Export);
    assert!(s.overlay_open());
    s.picker_outcome(Outcome::Picked(dir.to_path_buf()));
    let file = dir.join(SYNTHS_FILE_NAME);
    assert_eq!(s.message, format!("synth presets exported to {}", file.display()));
    assert_eq!(store::load_synths(&file).unwrap().unwrap().to_json().to_json(), exported);

    // Import, in another session: the file's presets join its own, the same
    // names replaced; the preset being edited is the imported one.
    let (mut other, _audio) = demo_session(&dir.join("samples"));
    other.set_asset_synths(presets(r#"{"lead":{"vco1":{"gain":0.75}},"pad":{}}"#));
    other.run(Command::SynthEditor);
    other.load_synth("lead");
    other.synth_button(SynthButton::Import);
    other.picker_outcome(Outcome::Picked(file.clone()));
    assert_eq!(other.message, "imported 2 synth presets");
    assert_eq!(other.synth_keys(), ["bass", "lead", "pad"]);
    assert_eq!(other.synths.presets().get("lead"), s.synths.presets().get("lead"));
    assert!(other.saving.library.is_pending(), "the imported presets wait to be saved with the library");
    draw(&mut other);
    // Revert goes back to the imported preset, not the one it replaced.
    other.synth_button(SynthButton::Revert);
    assert_eq!(other.synths.presets().get("lead"), s.synths.presets().get("lead"));

    // Files that are not presets change nothing.
    let before = other.synths.presets().to_json().to_json();
    for (name, text, message) in [
        ("list.json", "[1]", "import failed: "),
        ("cut.json", "{", "import failed: "),
        ("missing.json", "", "import failed: "),
    ] {
        let path = dir.join(name);
        if !text.is_empty() {
            std::fs::write(&path, text).unwrap();
        }
        other.import_synths(&path);
        assert!(other.message.starts_with(message), "{name}: {}", other.message);
        assert_eq!(other.synths.presets().to_json().to_json(), before, "{name}");
    }
    // The same presets again change nothing, and say so; what is not a preset is said.
    other.import_synths(&file);
    assert_eq!(other.message, "no synth preset changed: the presets are the same");
    let mixed = dir.join("mixed.json");
    std::fs::write(&mixed, r#"{"keys":{"vco1":3},"broken":3}"#).unwrap();
    other.import_synths(&mixed);
    assert!(
        other.message.starts_with("imported 1 synth preset; 1 entry not a preset, left out; mixed.json: keys.vco1"),
        "{}",
        other.message
    );

    // A presets file of an earlier version, for a library without presets of
    // its own: those it holds that the assets do not hold as they are; an
    // asset's preset it does not hold is kept.
    let assets = presets(r#"{"bass":{"vco1":{"gain":0.5}},"new":{"vco1":{"gain":1}}}"#);
    let mut status = Vec::new();
    let own = read_user_synths(Some(file.clone()), &assets, &mut status).expect("read");
    assert!(status.is_empty(), "{status:?}");
    assert_eq!(json::Value::Object(own.clone()).to_json(), r#"{"lead":{"vco1":{"gain":0.25}}}"#);
    let merged = merged_synths(Some(&own), &assets);
    assert_eq!(merged.keys(), ["lead", "bass", "new"]);
    // No file: none of its own.
    for path in [Some(dir.join("none.json")), None] {
        assert_eq!(read_user_synths(path, &assets, &mut status), Some(json::Object::new()));
    }
    assert!(status.is_empty(), "{status:?}");
    // A file that cannot be read: said, and read again at the next start.
    assert_eq!(read_user_synths(Some(dir.join("cut.json")), &assets, &mut status), None);
    assert_eq!(status.len(), 1);
    assert!(status[0].starts_with("synth presets not loaded: "), "{}", status[0]);
}

#[test]
fn a_project_saved_comes_back_from_the_open_menu() {
    let dir = scratch_dir("song-files");
    let songs = dir.join("songs");
    let (mut s, _audio) = demo_session(&dir.join("samples"));

    // No user data folder: nothing saved, nothing to load.
    s.run(Command::SaveProject);
    assert_eq!(s.message, "save failed: no user data folder");
    s.run(Command::LoadProject);
    assert_eq!(s.message, "no user data folder: no saved projects");

    s.saving.projects_dir = Some(songs.clone());
    assert!(s.menu_state().can_save_project && !s.menu_state().has_saved_projects);
    s.run(Command::LoadProject);
    assert_eq!(s.message, "no saved projects found");

    // Saved, in the songs folder (made at need).
    let saved = s.editor.library().to_file_text();
    s.run(Command::SaveProject);
    assert!(s.message.starts_with("project \"") && s.message.ends_with("\" saved"), "{}", s.message);
    let files = store::list_projects(&songs).unwrap();
    assert_eq!(files.len(), 1);
    assert!(s.menu_state().has_saved_projects);

    // Changed, then loaded back from the list, once confirmed: one undo step.
    let count = s.editor.library().patterns.len();
    s.run(Command::DuplicatePattern);
    s.run(Command::NewGeneratedPattern);
    assert_eq!(s.editor.library().patterns.len(), count + 2);
    s.run(Command::LoadProject);
    let menu = s.chrome.widgets.dropdown().expect("the Open list");
    assert_eq!(menu.labels().len(), 1);
    draw(&mut s);
    s.pick(0);
    assert!(s.notice_confirm_open(), "loading replaces the library: asked first");
    draw(&mut s);
    s.overlay_key(OverlayKey::Move(1));
    s.overlay_key(OverlayKey::Enter);
    assert!(s.message.starts_with("project \"") && s.message.ends_with("\" opened"), "{}", s.message);
    assert_eq!(s.editor.library().patterns.len(), count);
    assert_eq!(s.editor.library().to_file_text(), saved);
    assert_eq!(s.editor.history().next_undo(), Some("Open project"));
    s.run(Command::Undo);
    assert_eq!(s.editor.library().patterns.len(), count + 2);

    // Saved again: the same file, written over.
    s.run(Command::SaveProject);
    assert_eq!(store::list_projects(&songs).unwrap(), files);

    // Another project of the same name: asked first, and ENTER alone keeps the file.
    let (mut other, _audio) = demo_session(&dir.join("samples"));
    other.saving.projects_dir = Some(songs.clone());
    other.run(Command::DuplicatePattern);
    let before = std::fs::read(&files[0]).unwrap();
    other.run(Command::SaveProject);
    assert!(other.notice_confirm_open());
    other.overlay_key(OverlayKey::Enter);
    assert_eq!(std::fs::read(&files[0]).unwrap(), before);
    other.run(Command::SaveProject);
    other.overlay_key(OverlayKey::Move(1));
    other.overlay_key(OverlayKey::Enter);
    assert_ne!(std::fs::read(&files[0]).unwrap(), before, "{}", other.message);
    other.run(Command::SaveProject);
    assert!(!other.overlay_open(), "its own file now");
    // Opened, then undone: the library before it is not the one of that file.
    other.load_project_file(&files[0]);
    other.run(Command::Undo);
    other.run(Command::SaveProject);
    assert!(other.notice_confirm_open());

    // A projects folder that is a file: said, not listed nor written.
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, b"").unwrap();
    s.saving.projects_dir = Some(blocked.clone());
    s.run(Command::SaveProject);
    assert!(s.message.starts_with("Save failed: "), "{}", s.message);
    s.run(Command::LoadProject);
    assert!(s.message.starts_with("projects not listed: "), "{}", s.message);
}

#[test]
fn stems_are_one_wav_per_audible_track_in_a_folder_of_their_own() {
    let dir = scratch_dir("stems");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    let out = dir.join("out");
    s.export_to(Export::PatternStems, &s.export_target(Export::PatternStems).unwrap(), &out);
    assert!(s.message.starts_with("exported"), "{}", s.message);
    let folder = out.join(s.export_file_name(Export::PatternStems).unwrap());
    let mut names: Vec<String> =
        std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert!(!names.is_empty(), "{}", s.message);
    let lengths: Vec<usize> =
        names.iter().map(|n| wav::decode(&std::fs::read(folder.join(n)).unwrap()).unwrap().left().len()).collect();
    assert!(lengths.iter().all(|&l| l == lengths[0] && l > 0), "all as long as the pattern: {lengths:?}");
    assert!(names.iter().all(|n| n.len() > 7 && n.as_bytes()[2] == b'-' && n.ends_with(".wav")), "{names:?}");
    // The mix is not among them, and a second export asks before it writes over the folder.
    s.export_to(Export::PatternStems, &s.export_target(Export::PatternStems).unwrap(), &out);
    assert!(s.overlay_open());
}

#[test]
fn native_dialogs_replace_the_picker_and_a_save_names_the_file_itself() {
    use crate::file_request::FileKind;
    let dir = scratch_dir("native-dialogs");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    s.use_native_dialogs();

    s.run(Command::ImportMidi);
    assert!(!s.overlay_open(), "no picker is drawn");
    let request = s.take_file_request().unwrap();
    assert_eq!(request.kind(), &FileKind::Open(&["mid", "midi"]));
    assert_eq!(s.take_file_request(), None, "asked once");
    s.file_chosen(&request, None);
    assert!(!s.overlay_open(), "a cancelled dialog changes nothing");

    // The loop count first (2), then the file.
    s.run(Command::ExportMidi);
    assert_eq!(s.take_file_request(), None, "the loop count is asked first");
    for key in [OverlayKey::Side(Step::Next), OverlayKey::Move(2), OverlayKey::Enter] {
        s.overlay_key(key);
    }
    assert!(!s.overlay_open());
    let request = s.take_file_request().unwrap();
    let FileKind::Save(name) = request.kind().clone() else { panic!("a file to write: {request:?}") };
    assert!(name.ends_with(".mid"), "{name}");
    let path = dir.join("my name.mid");
    s.file_chosen(&request, Some(path.clone()));
    assert!(path.is_file(), "written under the name chosen, not the suggested one");
    let one_loop = dir.join("one loop.mid");
    s.write_midi(s.pattern_index, 1, &one_loop).unwrap();
    let size = |p: &std::path::Path| std::fs::metadata(p).unwrap().len();
    assert!(size(&path) > size(&one_loop), "two loops are longer than one");
}

#[test]
fn a_song_is_exported_as_midi_and_one_without_a_clip_is_refused() {
    let dir = scratch_dir("song-midi");
    let library = r#"{"songs":[{"id":"s1","name":"s","clips":[{"pattern":"b","startMeasure":0,"measureCount":2}]},
        {"id":"s2","name":"empty"}],"patterns":[{"name":"b","tracks":[{"name":"KICK","notes":[{"beat":0}]}]}]}"#;
    let mut s = Session::for_tests(Library::parse(library).unwrap().0);
    s.use_native_dialogs();
    s.run(Command::ExportSongMidi);
    let request = s.take_file_request().unwrap();
    assert_eq!(request.kind(), &FileKind::Save("ordrumbox-song-s1.mid".into()));
    let path = dir.join("song.mid");
    s.file_chosen(&request, Some(path.clone()));
    assert!(s.message.starts_with("exported "), "{}", s.message);
    assert!(std::fs::read(&path).unwrap().starts_with(b"MThd"));
    let refused = s.write_song_midi(1, &dir.join("empty.mid")).unwrap_err();
    assert!(refused.contains("no playable clip"), "{refused}");
    assert!(!dir.join("empty.mid").exists());
}

#[test]
fn a_project_whose_kit_is_not_here_says_which_one_plays() {
    let dir = scratch_dir("project-missing-kit");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    let path = dir.join("elsewhere.odbox");
    s.save_project_as(&path);
    let mut project = store::load_json(&path).unwrap().as_object().unwrap().clone();
    project.insert("kit", "Kit of a friend".into());
    std::fs::write(&path, json::Value::from(project).to_json()).unwrap();
    s.load_project_file(&path);
    let used = s.kits.kits()[s.kit_index].name.clone();
    let told = format!("; no kit \"Kit of a friend\": kit {used} played");
    assert!(s.message.starts_with("project \"") && s.message.ends_with(&told), "{}", s.message);
}

#[test]
fn what_the_start_says_is_not_hidden_by_the_files_opened_after() {
    let dir = scratch_dir("start-says");
    let mut s = demo_session(&dir).0;
    s.say("your library starts as a copy");
    for name in ["a.txt", "b.txt"] {
        s.open_argument(&dir.join(name));
    }
    let lines: Vec<&str> = s.message().split("; ").collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], "your library starts as a copy");
    assert!(lines[1].contains("a.txt: not a MIDI file") && lines[2].contains("b.txt: not a MIDI file"), "{lines:?}");
}
