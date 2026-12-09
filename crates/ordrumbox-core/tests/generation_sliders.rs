//! Each generation slider of an auto-mode track has its own effect on the
//! notes the pattern engine plays.
//!
//! Every operation gate but the one under test is closed (so the whole
//! variation budget goes to that effect), the projection is rolled many
//! times, and a one-sided invariant is checked against the written notes: at
//! 0 the effect never appears, at 100 it appears at least once.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use ordrumbox_core::json::Value;
use ordrumbox_core::{Hit, Library, Note, Pattern, Rng, Scales, SetField, Track, expand_hits};

const GATES: [&str; 9] = [
    "autoPitchChance",
    "autoVelocityChance",
    "autoSilenceChance",
    "autoFillChance",
    "autoGhostChance",
    "autoRetriggerChance",
    "autoEuclideanChance",
    "autoNoteProbabilityChance",
    "autoArpChance",
];

/// One note every 4 steps: each has a free step beside it (fill, ghost).
fn sparse_grid() -> Vec<Note> {
    (0..4).map(|beat| Note { beat, ..Note::default() }).collect()
}

/// One note every step: every inner note has a neighbour on both sides (silence).
fn dense_grid() -> Vec<Note> {
    (0..4).flat_map(|beat| (0..4).map(move |beat_step| Note { beat, step: beat_step, ..Note::default() })).collect()
}

/// A 4-beat pattern with one BASS track in auto mode playing `notes`, every
/// gate closed but `keep`, both variation amounts at 100.
fn pattern(notes: Vec<Note>, keep: &str) -> Pattern {
    let (mut library, _) =
        Library::parse(r#"{"patterns":[{"name":"variations","beatCount":4,"tracks":[{"name":"BASS","auto":true}]}]}"#)
            .unwrap();
    let mut pattern = library.patterns.remove(0);
    let track = &mut pattern.tracks[0];
    track.notes = notes;
    track.auto_hit_variation = Some(100.0);
    track.auto_note_variation = Some(100.0);
    for gate in GATES {
        set(track, gate, if gate == keep { 100.0 } else { 0.0 });
    }
    pattern
}

/// A slider moved (a track setting by its key, 0–100 or a range).
fn set(track: &mut Track, key: &str, value: f64) {
    assert_eq!(track.set_field(key, &Value::Number(value)), SetField::Set, "no slider {key}");
}

/// The notes of `rolls` projections, pooled.
fn roll(pattern: &Pattern, rolls: u32, rng: &mut Rng) -> Vec<Hit> {
    (0..rolls).flat_map(|pass| expand_hits(pattern, pass, rng, &Scales::default()).into_values().flatten()).collect()
}

/// `slider` at 0, then at 100: the notes of each.
fn at_0_and_100(mut pattern: Pattern, slider: &str, rolls: u32) -> (Vec<Hit>, Vec<Hit>) {
    let mut rng = Rng::new(11);
    set(&mut pattern.tracks[0], slider, 0.0);
    let base = roll(&pattern, rolls, &mut rng);
    set(&mut pattern.tracks[0], slider, 100.0);
    let varied = roll(&pattern, rolls, &mut rng);
    (base, varied)
}

// ─── Groove panel ───────────────────────────────────────────────────────────

#[test]
fn auto_pitch_chance_never_moves_a_pitch_at_0_always_one_at_100() {
    let (base, varied) = at_0_and_100(pattern(sparse_grid(), "autoPitchChance"), "autoPitchChance", 8);
    assert!(!base.is_empty());
    assert!(base.iter().all(|n| n.pitch == 0.0));
    assert!(varied.iter().any(|n| n.pitch != 0.0));
}

#[test]
fn auto_velocity_chance_never_moves_a_velocity_at_0_always_one_at_100() {
    let (base, varied) = at_0_and_100(pattern(sparse_grid(), "autoVelocityChance"), "autoVelocityChance", 8);
    assert!(base.iter().all(|n| n.velocity == 0.8));
    assert!(varied.iter().any(|n| n.velocity != 0.8));
}

#[test]
fn auto_silence_chance_never_removes_a_note_at_0_always_one_at_100() {
    let (base, varied) = at_0_and_100(pattern(dense_grid(), "autoSilenceChance"), "autoSilenceChance", 4);
    assert_eq!(base.len(), 4 * 16);
    assert!(varied.len() < base.len(), "a Silence of 100 must drop notes");
}

#[test]
fn auto_fill_chance_never_adds_a_note_at_0_always_one_at_100() {
    let (base, varied) = at_0_and_100(pattern(sparse_grid(), "autoFillChance"), "autoFillChance", 4);
    assert_eq!(base.len(), 4 * 4);
    assert!(varied.len() > base.len(), "a Fill of 100 must add notes");
}

#[test]
fn auto_ghost_chance_never_adds_a_soft_note_at_0_always_one_at_100() {
    let (base, varied) = at_0_and_100(pattern(sparse_grid(), "autoGhostChance"), "autoGhostChance", 8);
    assert!(base.iter().all(|n| n.velocity == 0.8 && n.source.is_some()));
    assert!(varied.iter().any(|n| n.source.is_none() && n.velocity < 0.8));
}

#[test]
fn pitch_range_bounds_how_far_a_pitch_can_travel() {
    let mut pattern = pattern(sparse_grid(), "autoPitchChance");
    let mut rng = Rng::new(5);
    set(&mut pattern.tracks[0], "pitchRange", 1.0);
    let tight = roll(&pattern, 8, &mut rng);
    assert!(!tight.is_empty());
    assert!(tight.iter().all(|n| n.pitch.abs() <= 1.0), "a pitch range of 1 keeps every pitch inside ±1");
    set(&mut pattern.tracks[0], "pitchRange", 24.0);
    let wide = roll(&pattern, 8, &mut rng);
    assert!(wide.iter().any(|n| n.pitch.abs() > 12.0), "a pitch range of 24 throws pitches past an octave");
}

#[test]
fn pitch_scale_lock_keeps_every_varied_pitch_inside_the_scale() {
    let mut pattern = pattern(sparse_grid(), "autoPitchChance");
    set(&mut pattern.tracks[0], "pitchRange", 24.0);
    // No scale named: the major scale, below the root too (-1 is B).
    let on_scale = |pitch: f64| [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0].contains(&pitch.rem_euclid(12.0));
    let mut rng = Rng::new(9);
    pattern.tracks[0].pitch_scale_lock = true;
    let locked = roll(&pattern, 12, &mut rng);
    assert!(!locked.is_empty());
    assert!(locked.iter().all(|n| on_scale(n.pitch)), "Scale Lock never leaves the scale");
    pattern.tracks[0].pitch_scale_lock = false;
    let free = roll(&pattern, 12, &mut rng);
    assert!(free.iter().any(|n| !on_scale(n.pitch)), "without Scale Lock a wide range leaves the scale");
}

// ─── Engine panel ───────────────────────────────────────────────────────────

#[test]
fn auto_retrigger_chance_never_retriggers_at_0_always_at_100() {
    let (base, varied) = at_0_and_100(pattern(sparse_grid(), "autoRetriggerChance"), "autoRetriggerChance", 8);
    assert_eq!(base.len(), 8 * 4, "each written note once");
    // More notes, all from the written ones: repeats.
    assert!(varied.len() > base.len());
    assert!(varied.iter().all(|n| n.source.is_some()));
}

#[test]
fn auto_euclidean_chance_never_fills_a_beat_at_0_always_one_at_100() {
    let (base, varied) = at_0_and_100(pattern(sparse_grid(), "autoEuclideanChance"), "autoEuclideanChance", 8);
    assert_eq!(base.len(), 8 * 4);
    assert!(varied.len() > base.len(), "an Euclid of 100 adds fill pulses");
}

#[test]
fn auto_note_probability_chance_never_randomizes_a_play_probability_at_0_always_at_100() {
    // A probability below 1 shows as notes left out of a pass.
    let (base, varied) =
        at_0_and_100(pattern(sparse_grid(), "autoNoteProbabilityChance"), "autoNoteProbabilityChance", 8);
    assert_eq!(base.len(), 8 * 4);
    assert!(varied.len() < base.len());
}

#[test]
fn auto_note_probability_range_stretches_how_far_the_draw_can_fall() {
    let mut pattern = pattern(sparse_grid(), "autoNoteProbabilityChance");
    let mut rng = Rng::new(4);
    set(&mut pattern.tracks[0], "autoNoteProbabilityRange", 0.0);
    assert_eq!(roll(&pattern, 8, &mut rng).len(), 8 * 4, "a range of 0 leaves the notes alone");
    set(&mut pattern.tracks[0], "autoNoteProbabilityRange", 100.0);
    assert!(roll(&pattern, 8, &mut rng).len() < 8 * 4);
}
