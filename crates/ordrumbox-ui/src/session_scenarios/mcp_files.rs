//! The files the MCP tools write, read back: patterns, songs and kits.

use std::fs;
use std::path::{Path, PathBuf};

use super::super::Session;
use super::demo_session;
use ordrumbox_core::json::{self, Value};
use ordrumbox_core::{Library, Pattern};
use ordrumbox_engine::offline::EXPORT_RATE;
use ordrumbox_engine::wav;
use ordrumbox_test_support::scratch_dir;

/// Two patterns of four beats at 120 bpm (two seconds), and a song of three measures of them.
const LIBRARY: &str = r#"{"patterns":[
    {"id":"b1","name":"beat","bpm":120,"tracks":[
        {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]},
        {"name":"SNARE","notes":[{"beat":1},{"beat":3}]},
        {"name":"CHH","notes":[]}]},
    {"id":"f1","name":"fill","bpm":120,"tracks":[{"name":"SNARE","notes":[{"beat":3},{"beat":3,"step":2}]}]}],
  "songs":[{"id":"s1","name":"Opening","bpm":120,"clips":[
    {"pattern":"b1","startMeasure":0,"measureCount":2},{"pattern":"f1","startMeasure":2,"measureCount":1}]}]}"#;
const PATTERN_SECONDS: f64 = 2.0;
const SONG_SECONDS: f64 = 6.0;

/// The demo's kits on [`LIBRARY`], its exports under `dir`.
fn session(dir: &Path) -> Session {
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    s.put_library(Library::parse(LIBRARY).unwrap().0, "the test's library");
    s.saving.exports_dir = Some(dir.join("exports"));
    s
}

fn call(s: &mut Session, tool: &str, args: &str) -> Value {
    s.mcp_call(tool, &json::parse(args).unwrap()).unwrap_or_else(|e| panic!("{tool}: {e}"))
}

/// The answer of `tool`, given the file at `path`.
fn call_on_file(s: &mut Session, tool: &str, path: &Path) -> Value {
    let mut args = json::Object::new();
    args.insert("filePath", Value::from(path.display().to_string()));
    call(s, tool, &Value::Object(args).to_json())
}

/// The file or folder `tool` says it wrote: there, in the exports folder.
fn written(s: &mut Session, tool: &str, args: &str) -> PathBuf {
    let answer = call(s, tool, args);
    let path = PathBuf::from(answer.get("filePath").and_then(Value::as_str).expect("a filePath"));
    assert!(path.exists(), "{tool}: {}", path.display());
    assert_eq!(path.parent(), s.saving.exports_dir.as_deref(), "{tool}");
    path
}

/// The left channel of the WAV file at `path`.
fn left(path: &Path) -> Vec<f32> {
    wav::decode(&fs::read(path).unwrap()).unwrap().left().to_vec()
}

fn seconds(frames: usize) -> f64 {
    frames as f64 / f64::from(EXPORT_RATE)
}

/// The stems in folder `dir`, by name.
fn stems(dir: &Path) -> Vec<(String, Vec<f32>)> {
    let mut stems: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap())
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), left(&entry.path())))
        .collect();
    stems.sort_by(|a, b| a.0.cmp(&b.0));
    stems
}

/// The notes of each track of `pattern`, by name.
fn note_counts(pattern: &Pattern) -> Vec<(&str, usize)> {
    pattern.tracks.iter().filter(|t| !t.notes.is_empty()).map(|t| (t.name.as_str(), t.notes.len())).collect()
}

#[test]
fn an_export_already_there_is_replaced_only_when_asked() {
    let dir = scratch_dir("mcp-export-twice");
    let mut s = session(&dir);
    for (tool, args) in [
        ("savePatternToJson", r#""patternName":"beat""#),
        ("exportPatternWav", r#""patternName":"beat""#),
        ("exportPatternStems", r#""patternName":"beat""#),
        ("exportPatternMidi", r#""patternName":"beat""#),
        ("exportSongWav", r#""song":0"#),
        ("exportSongMidi", r#""song":0"#),
        ("exportSongStems", r#""song":0"#),
        ("exportSong", r#""song":0"#),
        ("exportKitMapping", r#""kit":"b""#),
    ] {
        let file = written(&mut s, tool, &format!("{{{args}}}"));
        let refused = s.mcp_call(tool, &json::parse(&format!("{{{args}}}")).unwrap()).unwrap_err();
        assert!(refused.contains("already exists: pass overwrite"), "{tool}: {refused}");
        assert_eq!(written(&mut s, tool, &format!(r#"{{{args},"overwrite":true}}"#)), file, "{tool}");
    }
}

#[test]
fn a_pattern_exported_by_the_tools_is_read_back() {
    let dir = scratch_dir("mcp-pattern-files");
    let mut s = session(&dir);
    let beat = s.editor.library().patterns[0].clone();

    let json_file = written(&mut s, "savePatternToJson", r#"{"patternName":"beat"}"#);
    assert_eq!(json::parse(&fs::read_to_string(json_file).unwrap()).unwrap(), beat.to_json());

    let wav_file = written(&mut s, "exportPatternWav", r#"{"patternName":"beat","loopCount":2}"#);
    let mix = left(&wav_file);
    assert!(seconds(mix.len()) >= 2.0 * PATTERN_SECONDS, "{} s", seconds(mix.len()));
    assert!(mix.iter().any(|v| *v != 0.0));

    // A stem for each track heard, none for the empty one.
    let folder = written(&mut s, "exportPatternStems", r#"{"patternName":"beat"}"#);
    let stems = stems(&folder);
    let names: Vec<&str> = stems.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["01-KICK.wav", "02-SNARE.wav"]);
    let first_sound = |samples: &[f32]| seconds(samples.iter().position(|v| v.abs() > 0.001).unwrap());
    assert!(first_sound(&stems[0].1) < 0.1, "the kick is on the first beat");
    assert!((first_sound(&stems[1].1) - 0.5).abs() < 0.1, "the snare on the second");

    // The MIDI file comes back as the same notes, twice as many for two loops.
    let midi = written(&mut s, "exportPatternMidi", r#"{"patternName":"beat","loopCount":2}"#);
    call_on_file(&mut s, "importMidi", &midi);
    assert_eq!(note_counts(s.pattern().unwrap()).iter().map(|(_, count)| count).sum::<usize>(), 12);
}

#[test]
fn a_song_exported_by_the_tools_is_read_back() {
    let dir = scratch_dir("mcp-song-files");
    let mut s = session(&dir);
    let song = r#"{"song":"Opening"}"#;

    let mix = left(&written(&mut s, "exportSongWav", song));
    assert!((SONG_SECONDS..SONG_SECONDS + 5.0).contains(&seconds(mix.len())), "{} s", seconds(mix.len()));
    let folder = written(&mut s, "exportSongStems", song);
    let stems = stems(&folder);
    assert!(!stems.is_empty());
    for (name, stem) in &stems {
        assert!(seconds(stem.len()) >= SONG_SECONDS, "{name} starts and ends with the song");
    }

    // The song alone, into a project that has a pattern of the same name.
    let file = written(&mut s, "exportSong", song);
    let (mut other, _audio) = demo_session(&dir.join("other"));
    let (library, _) = Library::parse(r#"{"patterns":[{"name":"beat","tracks":[{"name":"TOM"}]}]}"#).unwrap();
    other.put_library(library, "another project");
    let before = other.editor.library().clone();
    let answer = call_on_file(&mut other, "importSong", &file);
    let message = answer.get("message").and_then(Value::as_str).unwrap();
    assert!(message.starts_with("song \"Opening\" imported with 2 new patterns; renamed"), "{message}");
    let library = other.editor.library();
    assert_eq!(library.patterns.len(), 3);
    assert_eq!(library.patterns[0], before.patterns[0], "the project's own pattern is left as it is");
    let clips = &library.songs[0].clips;
    let played: Vec<_> = clips
        .iter()
        .map(|clip| note_counts(library.patterns.iter().find(|p| p.id == clip.pattern_id).expect("its pattern")))
        .collect();
    assert_eq!(played, [vec![("KICK", 4), ("SNARE", 2)], vec![("SNARE", 2)]]);
    call(&mut other, "undo", "{}");
    assert_eq!(other.editor.library(), &before, "one undo step");

    // Two measures of six notes and one of two.
    let midi = written(&mut s, "exportSongMidi", song);
    let pattern_count = s.editor.library().patterns.len();
    call_on_file(&mut s, "importMidi", &midi);
    let imported = &s.editor.library().patterns[pattern_count..];
    assert_eq!(imported.iter().flat_map(note_counts).map(|(_, count)| count).sum::<usize>(), 14);
}

#[test]
fn a_kit_mapping_exported_by_the_tool_restores_the_kit() {
    let dir = scratch_dir("mcp-kit-mapping");
    let mut s = session(&dir);
    let kit = s.kits.kits()[1].clone();
    let file = written(&mut s, "exportKitMapping", r#"{"kit":"b"}"#);
    assert!(s.kits.kit_mut(1).unwrap().remove_sample(0).is_some());
    call_on_file(&mut s, "loadKitMapping", &file);
    let paths = |samples: &[ordrumbox_engine::kit::KitSample]| {
        samples.iter().map(|sample| (sample.key.clone(), sample.path.clone())).collect::<Vec<_>>()
    };
    assert_eq!(paths(&s.kits.kits()[1].samples), paths(&kit.samples));
}

#[test]
fn a_song_that_lasts_hours_is_refused_before_it_is_rendered() {
    let dir = scratch_dir("mcp-long-song");
    let mut s = session(&dir);
    let long = LIBRARY.replace(r#""startMeasure":2"#, r#""startMeasure":9998"#).replace("120", "20");
    s.put_library(Library::parse(&long).unwrap().0, "a long song");
    for tool in ["exportSongWav", "exportSongStems"] {
        let error = s.mcp_call(tool, &json::parse(r#"{"song":"Opening"}"#).unwrap()).unwrap_err();
        assert!(error.contains("too long"), "{tool}: {error}");
    }
}

#[test]
fn only_an_ordinary_file_of_this_computer_is_read() {
    let dir = scratch_dir("mcp-file-paths");
    let mut s = session(&dir);
    let mut refusal = |tool: &str, key: &str, path: &str| {
        let mut args = json::Object::new();
        args.insert(key, Value::from(path));
        args.insert("samplePath", s.kits.kits()[0].samples.first().map_or(Value::Null, |k| Value::from(&*k.path)));
        s.mcp_call(tool, &Value::Object(args)).unwrap_err()
    };
    let readers = ["importMidi", "importSong", "openProject", "addSampleToKit", "replaceKitSample", "loadKitMapping"];
    let readers = readers.map(|tool| (tool, "filePath"));
    for (tool, key) in readers.into_iter().chain([("importKitFolder", "folderPath")]) {
        for path in [r"\\server\share\a.mid", "//server/share/a.mid", r"\/server\a.mid", r"\??\UNC\server\a.mid"] {
            let error = refusal(tool, key, path);
            assert!(error.contains("network path"), "{tool} {path}: {error}");
        }
    }
    for (tool, key) in readers {
        let error = refusal(tool, key, &dir.display().to_string());
        assert!(error.contains("not a file"), "{tool}: {error}");
        if cfg!(unix) {
            let error = refusal(tool, key, "/dev/zero");
            assert!(error.contains("not a file"), "{tool}: {error}");
        }
    }
}

#[test]
fn the_stems_of_a_song_are_its_instruments_whatever_their_place_in_a_pattern() {
    let dir = scratch_dir("mcp-song-stems");
    let mut s = session(&dir);
    // The kick is first in one pattern and second in the other, which adds a hat.
    let library = r#"{"patterns":[
        {"id":"a","name":"a","tracks":[{"name":"KICK","notes":[{}]}]},
        {"id":"b","name":"b","tracks":[{"name":"SNARE","notes":[{"beat":1}]},{"name":"KICK","notes":[{"beat":2}]},
            {"name":"CHH","notes":[{"beat":3}]}]}],
      "songs":[{"name":"Mixed","bpm":120,"clips":[
        {"pattern":"a","startMeasure":0,"measureCount":1},{"pattern":"b","startMeasure":1,"measureCount":1}]}]}"#;
    s.put_library(Library::parse(library).unwrap().0, "the test's library");
    let stems = stems(&written(&mut s, "exportSongStems", r#"{"song":"Mixed"}"#));
    let starts: Vec<(&str, f64)> = stems
        .iter()
        .map(|(name, stem)| (name.as_str(), seconds(stem.iter().position(|v| v.abs() > 0.001).unwrap())))
        .collect();
    let expected = [("01-KICK.wav", 0.0), ("02-SNARE.wav", 2.5), ("03-CHH.wav", 3.5)];
    assert_eq!(starts.len(), 3, "{starts:?}");
    for ((name, start), (expected_name, expected_start)) in starts.iter().zip(expected) {
        assert!(*name == expected_name && (start - expected_start).abs() < 0.1, "{starts:?}");
    }
    let kick = &stems[0].1;
    assert!(kick[kick.len() * 3 / 4..].iter().any(|v| v.abs() > 0.001), "the kick of both patterns");
}

#[test]
fn a_midi_file_imported_twice_makes_two_names() {
    let dir = scratch_dir("mcp-midi-twice");
    let mut s = session(&dir);
    let midi = written(&mut s, "exportPatternMidi", r#"{"patternName":"beat"}"#);
    let mut names = Vec::new();
    for _ in 0..2 {
        call_on_file(&mut s, "importMidi", &midi);
        names.push(s.pattern().unwrap().display_name().to_owned());
    }
    assert_eq!(names[1], format!("{} 2", names[0]));
}
