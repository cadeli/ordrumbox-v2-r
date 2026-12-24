//! The order of the engine's draws on a note's sub-events, against its Rust
//! snapshot, `draw_order_rust.txt`: notes whose arpeggio is drawn at random,
//! whose repeats and fill draw chances, played twice by a loop or cut by the
//! pattern's end. Every hit of a pass at four seeds, and the next number the
//! generator gives after it: what was drawn, and how many draws there were.
//! The piano roll's ghosts and the engine share where the sub-events fall
//! (`sub_events.rs`); this keeps the draws on them as they were.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use ordrumbox_core::pattern_engine::expand_hits;
use ordrumbox_core::scales::Scales;
use ordrumbox_core::{Library, Rng};
use ordrumbox_test_support::TextSnapshot;

/// Patterns of one note each but the second, which has a plain note after.
const DRAW_CASES: [&str; 3] = [
    r#"{"beatCount":4,"tracks":[{"loopLength":8,"notes":[{"arp":"random","retriggerCount":4,"rate":8,"retriggerProbability":0.5,"euclideanPulses":3}]}]}"#,
    r#"{"beatCount":4,"tracks":[{"notes":[{"retriggerCount":5,"rate":8,"retriggerProbability":0.6,"retriggerFade":0.5,"euclideanPulses":5,"euclideanRotation":1},{"beat":2,"probability":0.7}]}]}"#,
    r#"{"beatCount":2,"tracks":[{"notes":[{"beat":1,"step":2,"arp":[0,4,7],"retriggerCount":6,"rate":8,"retriggerProbability":0.5,"euclideanPulses":4}]}]}"#,
];

/// One line a case and seed: each hit as `tick:pitch:velocity:repeat`, then
/// the generator's next number.
fn rust_snapshot() -> Vec<String> {
    let mut lines = Vec::new();
    for (case, text) in DRAW_CASES.iter().enumerate() {
        let (library, report) = Library::parse(&format!(r#"{{"patterns":[{text}]}}"#)).unwrap();
        assert!(report.issues.is_empty(), "case {case}: {:?}", report.issues);
        let pattern = &library.patterns[0];
        for seed in 0..4 {
            let mut rng = Rng::new(seed);
            let flat = expand_hits(pattern, 0, &mut rng, &Scales::default());
            let hits: Vec<String> = flat
                .iter()
                .flat_map(|(&tick, hits)| hits.iter().map(move |hit| (tick, hit)))
                .map(|(tick, hit)| format!("{tick}:{}:{:.3}:{}", hit.pitch, hit.velocity, u8::from(hit.is_repeat)))
                .collect();
            lines.push(format!("case {case} seed {seed}: {} next {}", hits.join(" "), rng.next_u64()));
        }
    }
    lines
}

fn snapshot_file() -> TextSnapshot {
    TextSnapshot::new(env!("CARGO_MANIFEST_DIR"), "draw_order_rust.txt")
}

/// Writes `draw_order_rust.txt` from the code as it is: `cargo test -p
/// ordrumbox-core --test draw_order -- --ignored`, when the draws change on
/// purpose (`DEVELOPMENT.md`, "Snapshots").
#[test]
#[ignore = "writes the snapshot"]
fn write_the_snapshot() {
    snapshot_file().write(&rust_snapshot());
}

#[test]
fn the_draws_keep_their_order() {
    snapshot_file().check(&rust_snapshot());
}
