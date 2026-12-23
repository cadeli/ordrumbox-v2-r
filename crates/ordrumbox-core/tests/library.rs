//! A library loaded then saved, against its Rust snapshot: `song.json` (a
//! demo library) and `edge_library.json` (hand-written:
//! repairs, dropped clips, badly typed values). The snapshots,
//! `library_rust.json` and `edge_library_rust.json`, are what the code saves
//! of them; `write_the_snapshots` rewrites them when a load or a save changes
//! on purpose.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::fs;

use ordrumbox_core::json::{self, Object, Value};
use ordrumbox_core::pattern_engine::MAX_PASS_HITS;
use ordrumbox_core::{DropReason, DroppedClip, Library, LoadReport, Rng, Scales, expand_hits};
use ordrumbox_test_support::{fixture_text, fixtures};

/// Each input and the snapshot of its save.
const SNAPSHOTS: [(&str, &str); 2] =
    [("song.json", "library_rust.json"), ("edge_library.json", "edge_library_rust.json")];

fn read_json(name: &str) -> Value {
    json::parse(&fixture_text(env!("CARGO_MANIFEST_DIR"), name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn load(name: &str) -> (Library, LoadReport) {
    Library::from_json(&read_json(name))
}

/// First difference between two values, key order included.
fn diff(actual: &Value, expected: &Value, at: &str) -> Option<String> {
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            let keys = |o: &Object| o.iter().map(|(k, _)| k.to_owned()).collect::<Vec<_>>();
            if keys(a) != keys(e) {
                return Some(format!("{at}: keys {:?} vs {:?}", keys(a), keys(e)));
            }
            a.iter().find_map(|(k, v)| e.get(k).and_then(|ev| diff(v, ev, &format!("{at}.{k}"))))
        }
        (Value::Array(a), Value::Array(e)) if a.len() == e.len() => {
            a.iter().zip(e).enumerate().find_map(|(i, (av, ev))| diff(av, ev, &format!("{at}[{i}]")))
        }
        _ if actual == expected => None,
        _ => Some(format!("{at}: {actual} vs snapshot {expected}")),
    }
}

/// Writes the snapshots from the code as it is: `cargo test -p ordrumbox-core
/// --test library -- --ignored`, when a load or a save changes on purpose
/// (`DEVELOPMENT.md`, "Snapshots").
#[test]
#[ignore = "writes the snapshots"]
fn write_the_snapshots() {
    for (input, snapshot) in SNAPSHOTS {
        fs::write(fixtures(env!("CARGO_MANIFEST_DIR")).join(snapshot), load(input).0.to_file_text()).expect("written");
    }
}

#[test]
fn a_loaded_library_saves_its_snapshot() {
    for (input, snapshot) in SNAPSHOTS {
        let saved = load(input).0.to_file_text();
        let expected = fixture_text(env!("CARGO_MANIFEST_DIR"), snapshot);
        if saved != expected {
            let difference = diff(&json::parse(&saved).expect("saved text parses"), &read_json(snapshot), "");
            panic!("{input} against {snapshot}: {}", difference.as_deref().unwrap_or("same values, other text"));
        }
    }
}

#[test]
fn song_json_loads_without_issue() {
    let (library, report) = load("song.json");
    assert!(report.issues.is_empty(), "{:#?}", report.issues);
    assert!(report.dropped_clips.is_empty(), "{:#?}", report.dropped_clips);
    assert_eq!(library.patterns.len(), 42);
}

#[test]
fn edge_cases_drop_the_clips_they_cannot_play() {
    let (_, report) = load("edge_library.json");
    let dropped = |pattern: &str, reason| DroppedClip { pattern: pattern.to_owned(), reason };
    assert_eq!(
        report.dropped_clips,
        [
            dropped("ghost", DropReason::UnknownPattern),
            dropped("#3", DropReason::NoPattern),
            dropped("#4", DropReason::NotAnObject),
            dropped("#5", DropReason::NotAnObject),
        ]
    );
}

#[test]
fn edge_cases_repair_and_report() {
    let (library, report) = load("edge_library.json");
    let odd = library.patterns[0].tracks.iter().find(|t| t.name == "ODD").expect("ODD track");
    assert_eq!((odd.notes[0].beat, odd.notes[0].velocity), (1, 2.0));
    assert!(!odd.mono);
    let messages: Vec<String> = report.issues.iter().map(|i| format!("{}: {}", i.at, i.message)).collect();
    assert_eq!(
        messages,
        [
            "patterns[0].tracks[0].notes[0].stepPercent: not a percent from 0 to 100 (999), derived from the step",
            "patterns[0].tracks[4].pan: not a number (\"left\"), pan taken from the track name",
            "patterns[0].tracks[4].mono: wrong type (\"yes\"), default kept",
            "patterns[0].tracks[4].notes[0]: more values than noteKeys, extra values ignored",
            "songs[0].clips[1].startMeasure: out of range (-3), default kept",
            "songs[0].clips[6].startMeasure: not a whole measure (3.7), 3 used",
            "songs[1].bpm: 10 outside 20–300, 120 used",
            "songs[2].bpm: 301 outside 20–300, 120 used",
            "songs[3]: \"clips\" must be an array, skipped",
            "songs[4]: not an object, skipped",
        ]
    );
    // An id with spaces is trimmed, so that clips can name it; tags saved as
    // an object (`{"0": "a"}`, a past bug) are read as a list.
    assert_eq!(library.patterns[3].id, "spaced");
    assert_eq!(library.patterns[1].tags, ["legacy", "object"]);
}

/// Saving rounds some values to 2 decimals (0.792 -> 0.79), so the
/// first save may change the model; from then on save/load is stable.
#[test]
fn saving_is_stable() {
    for (name, _) in SNAPSHOTS {
        let (library, _) = load(name);
        let first = library.to_file_text();
        let (reloaded, report) = Library::parse(&first).expect("saved text parses");
        assert!(report.issues.is_empty(), "{name}: {:#?}", report.issues);
        assert!(report.dropped_clips.is_empty(), "{name}: {:#?}", report.dropped_clips);
        let second = reloaded.to_file_text();
        assert_eq!(second, first, "{name}");
        assert_eq!(Library::parse(&second).expect("parses").0, reloaded, "{name}");
    }
}

#[test]
fn the_info_is_kept_as_written() {
    let (library, _) = load("song.json");
    let info: &Object = &library.info;
    assert_eq!(info.get("name").and_then(Value::as_str), Some("orDrumbox Demo lib"));
}

/// What loading `text` repairs, as `at: message`.
fn repairs(text: &str) -> (Library, Vec<String>) {
    let (library, report) = Library::parse(text).unwrap();
    (library, report.issues.iter().map(ToString::to_string).collect())
}

#[test]
fn a_file_whose_settings_multiply_plays_a_bounded_pass_and_says_so() {
    // One step looped over 1024 beats of 96 steps, 64 hits a step: each setting
    // is one a file may give, together they are six million hits a note.
    let note = r#"{"retriggerCount":64}"#;
    let text = format!(
        r#"{{"patterns":[{{"beatCount":1024,"tracks":[{{"stepsPerBeat":96,"loopLength":1,"notes":[{{}},{note},{note}]}}]}}]}}"#
    );
    let (library, repairs) = repairs(&text);
    assert_eq!(repairs, ["patterns[0]: plays more than 1048576 hits a pass: the notes past them are silent"]);
    let hits = expand_hits(&library.patterns[0], 0, &mut Rng::new(1), &Scales::default());
    let count = hits.values().map(Vec::len).sum::<usize>();
    assert!(count == 1024 * 96 && count <= MAX_PASS_HITS, "the first note plays: {count}");
}

#[test]
fn many_patterns_and_songs_of_one_name_load_at_once() {
    let count = 30_000;
    let patterns = vec!["{}"; count].join(",");
    let songs = vec![r#"{"id":"s","clips":[]}"#; count].join(",");
    let (library, _) = repairs(&format!(r#"{{"patterns":[{patterns}],"songs":[{songs}]}}"#));
    assert_eq!(library.patterns[count - 1].id, format!("pattern-{count}"));
    assert_eq!(library.songs[count - 1].id, format!("s-alt-{}", count - 1));
}

#[test]
fn a_note_past_the_last_beat_loads_as_its_save_does() {
    let (library, repairs) =
        repairs(r#"{"patterns":[{"tracks":[{"stepsPerBeat":4,"notes":[{"step":98304},{"retriggerRate":0.004}]}]}]}"#);
    assert_eq!(
        repairs,
        [
            "patterns[0].tracks[0].notes[1].retriggerRate: out of range (0.004), default kept",
            "patterns[0].tracks[0].notes: a note at beat 24576, past 1024: put in the first beat",
        ]
    );
    let (again, report) = Library::parse(&library.to_file_text()).unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    assert_eq!(again.patterns[0].tracks[0].notes, library.patterns[0].tracks[0].notes);
}

#[test]
fn a_loop_that_is_no_length_is_none_and_said() {
    let songs = [r#""abc""#, "-4", "0", "null", "2.5"].map(|loop_measures| {
        let (library, repairs) = repairs(&format!(r#"{{"songs":[{{"clips":[],"loopMeasures":{loop_measures}}}]}}"#));
        (library.songs[0].loop_measures, repairs)
    });
    let said = |what: &str| vec![format!("songs[0].loopMeasures: not a number of measures ({what}): no loop")];
    assert_eq!(
        songs,
        [(None, said(r#""abc""#)), (None, said("-4")), (None, vec![]), (None, vec![]), (Some(2.5), vec![])]
    );
}
