//! The processors (strip, master bus, synth voice) on the cases of
//! `render_cases`, quantum by quantum, against Rust snapshots of their output.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

mod render_cases;

use ordrumbox_dsp::synth::patch::{MatrixRoute, MatrixSource};
use ordrumbox_dsp::{MasterBus, MasterSettings, Strip, StripSettings, SynthVoice};
use ordrumbox_test_support::{Noise, RenderSnapshot, thin};
use render_cases::{MASTER_CASES, MasterCase, STRIP_CASES, StripCase, SynthCase, synth_cases};

const QUANTUM: usize = 128;
/// One frame in this many is kept in the snapshots, past `FULL_FRAMES`.
const SNAPSHOT_STRIDE: usize = 4;

/// The snapshots: the synth voice's cases, then the strip's and master bus's.
const SYNTH_SNAPSHOT: &str = "synth_renders.bin";
const EFFECT_SNAPSHOT: &str = "effect_renders.bin";

/// Bursts of decaying noise with a click every 3000 frames, from integer
/// arithmetic only.
fn burst(frames: usize, seed: u32, gain: f64) -> Vec<f32> {
    let mut env = 0.0_f64;
    Noise::new(seed)
        .take(frames)
        .enumerate()
        .map(|(i, noise)| {
            if i % 3000 == 0 {
                env = 1.0;
            }
            let mut x = noise * env * 0.6;
            if i % 3000 == 0 {
                x += 0.9;
            }
            env *= 0.9993;
            (x * gain) as f32
        })
        .collect()
}

fn bursts(frames: usize, (seed_l, seed_r, gain): (u32, u32, f64)) -> (Vec<f32>, Vec<f32>) {
    (burst(frames, seed_l, gain), burst(frames, seed_r, gain))
}

fn render_strip(case: &StripCase) -> (Vec<f32>, Vec<f32>) {
    let frames = case.frames;
    let (in_l, in_r) = bursts(frames, case.input);
    let (mut out_l, mut out_r) = (vec![0.0; frames], vec![0.0; frames]);
    let mut strip = Strip::new(case.sample_rate);
    let mut settings = StripSettings::default();
    for (q, from) in (0..frames).step_by(QUANTUM).enumerate() {
        for (_, change) in case.changes.iter().filter(|(at, _)| *at == q) {
            change(&mut settings);
        }
        let to = (from + QUANTUM).min(frames);
        strip.process(&settings, None, &in_l[from..to], &in_r[from..to], &mut out_l[from..to], &mut out_r[from..to]);
    }
    (out_l, out_r)
}

fn render_master(case: &MasterCase) -> (Vec<f32>, Vec<f32>) {
    let frames = case.frames;
    let (mut l, mut r) = bursts(frames, case.input);
    let mut bus = MasterBus::new(case.sample_rate);
    let mut settings = MasterSettings::default();
    (case.settings)(&mut settings);
    for from in (0..frames).step_by(QUANTUM) {
        let to = (from + QUANTUM).min(frames);
        bus.process(&settings, &mut l[from..to], &mut r[from..to]);
    }
    (l, r)
}

/// One note, started and released, rendered quantum by quantum.
fn render_synth(case: &SynthCase) -> (Vec<f32>, Vec<f32>) {
    let frames = case.frames;
    let mut voice = SynthVoice::default();
    voice.start(&case.patch, 0, case.start_time, 1);
    voice.release_at(case.release_time);
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    for from in (0..frames).step_by(QUANTUM) {
        let to = (from + QUANTUM).min(frames);
        voice.render(case.sample_rate, from as u64, &[], &mut l[from..to], &mut r[from..to]);
    }
    (l, r)
}

/// Every case of a snapshot, rendered by the processors as they are.
fn renders(file: &str) -> Vec<(&'static str, Vec<f32>)> {
    if file == SYNTH_SNAPSHOT {
        return synth_cases().iter().map(|case| (case.name, thin(render_synth(case), SNAPSHOT_STRIDE))).collect();
    }
    let strips = STRIP_CASES.iter().map(|case| (case.name, thin(render_strip(case), SNAPSHOT_STRIDE)));
    strips.chain(MASTER_CASES.iter().map(|case| (case.name, thin(render_master(case), SNAPSHOT_STRIDE)))).collect()
}

fn snapshot(file: &str) -> RenderSnapshot {
    RenderSnapshot::new(env!("CARGO_MANIFEST_DIR"), file)
}

/// Writes the snapshots from the processors as they are: `cargo test -p
/// ordrumbox-dsp --test processors -- --ignored`, when their sound changes on
/// purpose (`DEVELOPMENT.md`, "Snapshots").
#[test]
#[ignore = "writes the snapshots"]
fn write_the_snapshots() {
    for file in [SYNTH_SNAPSHOT, EFFECT_SNAPSHOT] {
        snapshot(file).write(&renders(file));
    }
}

#[test]
fn the_synth_voice_matches_its_snapshot() {
    snapshot(SYNTH_SNAPSHOT).check(&renders(SYNTH_SNAPSHOT));
}

#[test]
fn the_strip_and_master_bus_match_their_snapshot() {
    snapshot(EFFECT_SNAPSHOT).check(&renders(EFFECT_SNAPSHOT));
}

/// A route that changes nothing is a target no snapshot watches.
#[test]
fn every_route_of_the_busy_patches_is_heard() {
    let mut dead = Vec::new();
    for case in synth_cases().iter().filter(|case| case.name.starts_with("busy_")) {
        let whole = render_synth(case);
        for (i, route) in case.patch.matrix.iter().enumerate().filter(|(_, r)| r.source != MatrixSource::Off) {
            let mut patch = case.patch;
            patch.matrix[i] = MatrixRoute::default();
            if render_synth(&SynthCase { patch, ..*case }) == whole {
                dead.push((case.name, route.target));
            }
        }
    }
    assert!(dead.is_empty(), "{dead:?}");
}
