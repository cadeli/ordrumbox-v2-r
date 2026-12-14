//! The chord progressions of the keyboard menu's "Add sequence" against their
//! Rust snapshot, `composition_rust.txt`: every progression, indices past
//! both ends, several tonics and pattern lengths. `write_the_snapshot`
//! rewrites it when a progression changes on purpose.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::fmt::Write as _;

use ordrumbox_logic::composition::{PROGRESSIONS, Progression, progression, progression_notes};
use ordrumbox_test_support::TextSnapshot;

const TONICS: [f64; 3] = [0.0, -5.0, 7.0];
const BEAT_COUNTS: [i32; 7] = [0, 1, 3, 4, 7, 8, 16];

/// One line a case: `<index> <id> <name> tonic <t> beats <b>:` then each
/// note, `beat:pitch`.
fn rust_snapshot() -> Vec<String> {
    let len = isize::try_from(PROGRESSIONS.len()).unwrap();
    let mut lines = Vec::new();
    for index in -2..len + 2 {
        let s = progression(index);
        for tonic in TONICS {
            for beat_count in BEAT_COUNTS {
                let mut line = format!("{index} {} {} tonic {tonic} beats {beat_count}:", s.id, s.name);
                for (beat, pitch) in progression_notes(s, tonic, beat_count) {
                    write!(line, " {beat}:{pitch}").unwrap();
                }
                lines.push(line);
            }
        }
    }
    lines
}

fn snapshot_file() -> TextSnapshot {
    TextSnapshot::new(env!("CARGO_MANIFEST_DIR"), "composition_rust.txt")
}

/// Writes `composition_rust.txt` from the progressions as they are: `cargo
/// test -p ordrumbox-logic --test composition -- --ignored`, when a
/// progression changes on purpose (`DEVELOPMENT.md`, "Snapshots").
#[test]
#[ignore = "writes the snapshot"]
fn write_the_snapshot() {
    snapshot_file().write(&rust_snapshot());
}

#[test]
fn progressions_match_their_snapshot() {
    snapshot_file().check(&rust_snapshot());
}

#[test]
fn a_progression_without_a_chord_has_no_note() {
    let empty = Progression { id: "empty", name: "", chords: &[] };
    assert!(progression_notes(&empty, 0.0, 16).is_empty());
}
