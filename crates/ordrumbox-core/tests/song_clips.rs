//! The clips a song plays at a tick, as explicit tables.
//!
//! A row that changes is a change of behaviour (`DEVELOPMENT.md`, "Snapshots").

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::collections::HashSet;

use ordrumbox_core::json;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Library, Song, song};
use ordrumbox_test_support::fixture_text;

/// What a clip plays at a tick: pattern, clip index, repetition, tick in the pattern, pattern length.
type Source = (&'static str, usize, u64, u64, u64);

/// A tick of the transport ([`TICK`] a beat, a measure is `4 * TICK` = 384) and the clips playing.
type Expected = (u64, &'static [Source]);

fn demo_library() -> Library {
    Library::parse(&fixture_text(env!("CARGO_MANIFEST_DIR"), "song.json")).unwrap().0
}

fn check_sources(library: &Library, song: &Song, expected: &[Expected]) {
    assert_eq!(TICK, 96, "the ticks of these tables are at 96 a beat");
    for &(tick, want) in expected {
        let got: Vec<(&str, usize, u64, u64, u64)> = song
            .active_clips_at(&library.patterns, tick)
            .iter()
            .map(|s| {
                (
                    library.patterns[s.pattern_index].id.as_str(),
                    s.clip_index,
                    s.loop_index,
                    s.local_tick,
                    s.pattern_ticks,
                )
            })
            .collect();
        assert_eq!(got, want, "{} at tick {tick}", song.id);
    }
}

#[test]
fn the_demo_song_plays_its_clips_in_turn() {
    let library = demo_library();
    // Clips: rock (8 beats) on measures 0–1, basrock 2, smrock 3, basrock 4, …,
    // funkfill 38, basrock 64–65; the song loops over 66 measures.
    #[rustfmt::skip]
    let expected: &[Expected] = &[
        (0, &[("rock", 0, 0, 0, 768)]),
        (767, &[("rock", 0, 0, 767, 768)]),
        (768, &[("basrock", 1, 0, 0, 384)]),
        (1151, &[("basrock", 1, 0, 383, 384)]),
        (1152, &[("smrock", 2, 0, 0, 384)]),
        (1535, &[("smrock", 2, 0, 383, 384)]),
        (1536, &[("basrock", 3, 0, 0, 384)]),
        (3840, &[("rock", 6, 0, 0, 768)]),
        (14592, &[("funkfill", 13, 0, 0, 384)]),
        (14975, &[("funkfill", 13, 0, 383, 384)]),
        (24959, &[("basrock", 23, 0, 383, 384)]),
        // Measure 66 wraps to measure 0; the repetitions of a clip go on counting from round to round.
        (25344, &[("rock", 0, 1, 0, 768)]),
        (26112, &[("basrock", 1, 1, 0, 384)]),
    ];
    check_sources(&library, &library.songs[0], expected);
}

#[test]
fn overlapping_and_fractional_clips() {
    let library = demo_library();
    let known: HashSet<String> = library.patterns.iter().map(|p| p.id.clone()).collect();
    let raw = json::parse(
        r#"[{"id": "hand", "name": "hand", "bpm": 100, "loopMeasureCount": 5, "clips": [
            {"pattern": "rock", "startMeasure": 0, "measureCount": 3},
            {"pattern": "disco", "startMeasure": 1, "measureCount": 1.5},
            {"pattern": "rock", "startMeasure": 3, "measureCount": 2},
            {"pattern": "nowhere", "startMeasure": 4, "measureCount": 1}]}]"#,
    )
    .unwrap();
    let (songs, dropped) = song::songs_from_json(&raw, &known, &mut Vec::new());
    assert_eq!(dropped.len(), 1, "the clip of an unknown pattern is dropped");
    // rock is 8 beats (768 ticks), disco 4 (384).
    #[rustfmt::skip]
    let expected: &[Expected] = &[
        (0, &[("rock", 0, 0, 0, 768)]),
        (383, &[("rock", 0, 0, 383, 768)]),
        (384, &[("rock", 0, 0, 384, 768), ("disco", 1, 0, 0, 384)]),
        (767, &[("rock", 0, 0, 767, 768), ("disco", 1, 0, 383, 384)]),
        (768, &[("rock", 0, 1, 0, 768), ("disco", 1, 1, 0, 384)]),
        (959, &[("rock", 0, 1, 191, 768), ("disco", 1, 1, 191, 384)]),
        // Half a measure later disco's 1.5 measures are over.
        (960, &[("rock", 0, 1, 192, 768)]),
        (1151, &[("rock", 0, 1, 383, 768)]),
        (1152, &[("rock", 2, 0, 0, 768)]),
        (1535, &[("rock", 2, 0, 383, 768)]),
        (1536, &[("rock", 2, 0, 384, 768)]),
        (1919, &[("rock", 2, 0, 767, 768)]),
        // The loop of 5 measures wraps: rock, cut in its second repetition, starts over.
        (1920, &[("rock", 0, 2, 0, 768)]),
        (2304, &[("rock", 0, 2, 384, 768), ("disco", 1, 2, 0, 384)]),
        (3840, &[("rock", 0, 4, 0, 768)]),
    ];
    check_sources(&library, &songs[0], expected);
}
