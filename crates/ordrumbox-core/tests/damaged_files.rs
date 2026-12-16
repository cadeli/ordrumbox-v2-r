//! Library files that are cut, mistyped or hold values of another type or out
//! of range (`edge_library.json` and `engine_cases.json`, damaged in every
//! place): a file is refused or loaded with its issues, never a panic; what
//! was loaded plays, is saved, and its save loads again, however large the
//! number it holds (a track of a billion beats).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::panic::catch_unwind;

use ordrumbox_core::json;
use ordrumbox_core::{Library, Rng, Scales, expand_hits};
use ordrumbox_test_support::fixture_text;

mod hostile;
use hostile::damages;

/// The characters put in place of each character of a file.
const HOSTILE_CHARS: [char; 8] = ['"', '{', ']', ',', ':', '-', '9', 'e'];
/// Passes played of each pattern of a damaged library.
const PASS_COUNT: u32 = 2;

/// Everything the app does with a library it loaded: play it, save it, load its save.
fn use_library(library: &Library) {
    let scales = Scales::default();
    for pattern in &library.patterns {
        for pass in 0..PASS_COUNT {
            for hit in expand_hits(pattern, pass, &mut Rng::new(1), &scales).values().flatten() {
                assert!(hit.track < pattern.tracks.len(), "a note of no track");
                assert!(hit.velocity.is_finite() && hit.pitch.is_finite() && hit.pan.is_finite(), "{hit:?}");
            }
        }
    }
    let saved = library.to_file_text();
    let (reloaded, _) = Library::parse(&saved).expect("a save parses");
    assert_eq!(reloaded.to_file_text(), saved, "a second save changes the file");
}

#[test]
fn a_value_of_another_type_or_out_of_range_is_repaired_or_reported_never_a_panic() {
    let mut cases = 0;
    let mut failures = Vec::new();
    for name in ["edge_library.json", "engine_cases.json"] {
        let value = json::parse(&fixture_text(env!("CARGO_MANIFEST_DIR"), name)).expect("parses");
        for (what, damaged) in damages(&value) {
            if catch_unwind(|| use_library(&Library::from_json(&damaged).0)).is_err() {
                failures.push(format!("{name}: {what}"));
            }
            cases += 1;
        }
    }
    assert!(cases > 5000, "{cases} cases");
    assert!(failures.is_empty(), "{} panics:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_cut_or_mistyped_file_is_refused_or_loaded_never_a_panic() {
    let text = fixture_text(env!("CARGO_MANIFEST_DIR"), "edge_library.json");
    let cuts = text.char_indices().map(|(at, _)| text[..at].to_owned());
    let typos = text.char_indices().flat_map(|(at, c)| {
        let (before, after) = (&text[..at], &text[at + c.len_utf8()..]);
        HOSTILE_CHARS.iter().map(move |typo| format!("{before}{typo}{after}"))
    });
    let (mut loaded, mut refused) = (0, 0);
    for damaged in cuts.chain(typos) {
        let outcome = catch_unwind(|| Library::parse(&damaged).map(|(library, _)| use_library(&library)).is_ok());
        match outcome {
            Ok(true) => loaded += 1,
            Ok(false) => refused += 1,
            Err(_) => panic!("panics on {damaged}"),
        }
    }
    assert!(loaded > 100 && refused > 100, "{loaded} loaded, {refused} refused");
}
