//! The recipes of the factory wavetables, in the order of their waves
//! (`Wave::Vowel` on): each frame's spectrum, its shape over a cycle, or the
//! spectra measured on a kit sample.

use std::f64::consts::{PI, TAU};

use super::{FRAME_COUNT, MAX_HARMONICS};

mod data;

/// The levels of a frame of a table made from a sample: by harmonic (from 1),
/// in steps of [`SAMPLED_LEVEL_STEP_DB`] under its loudest one.
pub type SampledLevels = [u8; MAX_HARMONICS];
/// The frames of a table made from a sample, the first at its attack.
pub type SampledFrames = [SampledLevels; FRAME_COUNT];
/// What a step of a [`SampledLevels`] is worth, dB.
pub const SAMPLED_LEVEL_STEP_DB: f64 = 0.5;

/// How a table's frame at position `at` (0 the first frame, 1 the last) is made.
#[derive(Debug, Clone, Copy)]
pub(super) enum Recipe {
    /// The sine amount of harmonic `k` (from 1).
    Spectrum(fn(f64, usize) -> f64),
    /// The value at a phase (0–1) of the cycle, band-limited afterwards.
    Shape(fn(f64, f64) -> f64),
    /// The levels measured on a sample (`ordrumbox-probe tables`).
    Sampled(&'static SampledFrames),
}

/// The tables: vowel, organ, resonant, metal, digital, hardsync, then those
/// made from samples: crash, cowbell, tom, hitom, ride.
pub(super) const RECIPES: [Recipe; 11] = [
    Recipe::Spectrum(vowel),
    Recipe::Spectrum(organ),
    Recipe::Spectrum(resonant),
    Recipe::Spectrum(metal),
    Recipe::Shape(digital),
    Recipe::Shape(hard_sync),
    Recipe::Sampled(&data::CRASH),
    Recipe::Sampled(&data::COWBELL),
    Recipe::Sampled(&data::TOM),
    Recipe::Sampled(&data::HI_TOM),
    Recipe::Sampled(&data::RIDE),
];

/// The pitch the vowels' formants are placed for, Hz: C3. A note played
/// higher moves its formants up with it, as a wavetable does.
const VOWEL_PITCH: f64 = 130.812_782_650_299_3;
/// The formants F1, F2 and F3 of a, e, i, o and u, Hz.
const VOWELS: [[f64; 3]; 5] = [
    [730.0, 1090.0, 2440.0],
    [530.0, 1840.0, 2480.0],
    [270.0, 2290.0, 3010.0],
    [570.0, 840.0, 2410.0],
    [300.0, 870.0, 2240.0],
];
/// The level and the width (Hz) of each formant.
const FORMANTS: [(f64, f64); 3] = [(1.0, 130.0), (0.5, 180.0), (0.25, 250.0)];
/// The level every harmonic keeps between the formants.
const VOWEL_FLOOR: f64 = 0.03;

/// A voice singing a, e, i, o and u in turn along the table.
fn vowel(at: f64, k: usize) -> f64 {
    let place = at * (VOWELS.len() - 1) as f64;
    // `as` truncates a place in 0..=4: the vowel before it.
    let first = (place as usize).min(VOWELS.len() - 2);
    let mix = place - first as f64;
    let hz = k as f64 * VOWEL_PITCH;
    let peaks: f64 = VOWELS[first]
        .iter()
        .zip(&VOWELS[first + 1])
        .zip(FORMANTS)
        .map(|((from, to), (level, width))| {
            let formant = from + (to - from) * mix;
            level * (-((hz - formant) / width).powi(2)).exp()
        })
        .sum();
    (VOWEL_FLOOR + peaks) / (k as f64).sqrt()
}

/// The harmonic each drawbar sounds: 8', 4', 2 2/3', 2', 1 3/5', 1 1/3', 1'.
const DRAWBAR_HARMONICS: [usize; 7] = [1, 2, 3, 4, 5, 6, 8];
/// The drawbars (0 to 8) of each frame: from a flute to the full organ.
const REGISTRATIONS: [[u8; 7]; FRAME_COUNT] = [
    [8, 0, 0, 0, 0, 0, 0],
    [8, 8, 0, 0, 0, 0, 0],
    [8, 8, 8, 0, 0, 0, 0],
    [8, 8, 8, 8, 0, 0, 0],
    [8, 8, 8, 8, 6, 0, 4],
    [8, 8, 8, 8, 8, 6, 8],
    [8, 8, 8, 8, 8, 8, 8],
    [6, 8, 8, 8, 8, 8, 8],
];
/// What a drawbar step adds, dB.
const DRAWBAR_STEP_DB: f64 = 3.0;

/// The frame of the table at position `at` (0–1): frames sit at whole
/// sevenths, so rounding finds it.
fn frame_at(at: f64) -> usize {
    (at * (FRAME_COUNT - 1) as f64).round() as usize
}

/// Drawbar organ registrations, one a frame.
fn organ(at: f64, k: usize) -> f64 {
    let frame = frame_at(at);
    let Some(drawbars) = REGISTRATIONS.get(frame) else {
        return 0.0;
    };
    DRAWBAR_HARMONICS
        .iter()
        .zip(drawbars)
        .filter(|(harmonic, level)| **harmonic == k && **level > 0)
        .map(|(_, level)| 10f64.powf((f64::from(*level) - 8.0) * DRAWBAR_STEP_DB / 20.0))
        .sum()
}

/// The harmonic the resonance peaks on at the first frame.
const RESONANCE_FROM: f64 = 2.0;
/// How far the peak rises over the table (48: up to harmonic 96).
const RESONANCE_RISE: f64 = 48.0;
/// How sharp the resonance is.
const RESONANCE_Q: f64 = 5.0;

/// A sawtooth through a resonant lowpass whose peak rises along the table.
fn resonant(at: f64, k: usize) -> f64 {
    let ratio = k as f64 / (RESONANCE_FROM * RESONANCE_RISE.powf(at));
    let response = 1.0 / ((1.0 - ratio * ratio).powi(2) + (ratio / RESONANCE_Q).powi(2)).sqrt();
    response / k as f64
}

/// The harmonics a metal frame is made of: sparse and far apart, as a bell's partials.
const METAL_PARTIALS: [usize; 9] = [1, 3, 7, 12, 18, 25, 33, 42, 52];
/// How fast the partials fade from one to the next at the first frame.
const METAL_FADE: f64 = 1.5;

/// Sparse partials, the high ones coming in along the table.
fn metal(at: f64, k: usize) -> f64 {
    METAL_PARTIALS
        .iter()
        .position(|&partial| partial == k)
        .map_or(0.0, |rank| (-(rank as f64) * (1.0 - at) * METAL_FADE).exp())
}

/// Steps of the phase at the first frame.
const DIGITAL_PHASE_STEPS: f64 = 64.0;
/// Steps of the level at the first frame.
const DIGITAL_LEVEL_STEPS: f64 = 8.0;
/// How many times fewer steps of each the last frame has.
const DIGITAL_FALL: f64 = 8.0;

/// A sine held in steps of phase and of level, fewer along the table.
fn digital(at: f64, phase: f64) -> f64 {
    let fall = DIGITAL_FALL.powf(-at);
    let phase_steps = (DIGITAL_PHASE_STEPS * fall).round();
    let level_steps = (DIGITAL_LEVEL_STEPS * fall).round().max(1.0);
    let held = (phase * phase_steps).floor() / phase_steps;
    ((TAU * held).sin() * level_steps).round() / level_steps
}

/// The highest ratio of the synced sawtooth to its cycle, at the last frame:
/// the frames between fall between whole ratios, where a whole one would
/// only be a sawtooth an octave or a harmonic up.
const SYNC_RATIO_MAX: f64 = 7.5;

/// A sawtooth restarted with every cycle, its own pitch rising along the
/// table from the cycle's to [`SYNC_RATIO_MAX`] times it.
fn hard_sync(at: f64, phase: f64) -> f64 {
    let ratio = 1.0 + (SYNC_RATIO_MAX - 1.0) * at;
    2.0 * (phase * ratio).fract() - 1.0
}

/// The cosine and sine amounts of harmonic `k` (from 1) of the frame of
/// `frames` at position `at`: its measured level, at the phase of a Schroeder
/// sweep, so that the many harmonics of a cymbal add up to a steady wave and
/// not to one spike that the peak scaling would make quiet.
pub(super) fn sampled(frames: &SampledFrames, at: f64, k: usize) -> (f64, f64) {
    let frame = frame_at(at);
    let Some(step) = frames.get(frame).and_then(|levels| k.checked_sub(1).and_then(|index| levels.get(index))) else {
        return (0.0, 0.0);
    };
    let amplitude = 10f64.powf(-f64::from(*step) * SAMPLED_LEVEL_STEP_DB / 20.0);
    let phase = PI * (k * k) as f64 / MAX_HARMONICS as f64;
    (amplitude * phase.sin(), amplitude * phase.cos())
}
