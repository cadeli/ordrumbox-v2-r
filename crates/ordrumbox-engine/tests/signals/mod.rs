//! What the end-to-end render tests share: their synthetic sources (a noise,
//! a sine) in a kit of their own, a render written to a 16-bit WAV file and
//! read back, and the measurements made on it.

#![allow(clippy::expect_used, reason = "a test: a failed expectation fails the test")]

use std::sync::Arc;

use ordrumbox_core::Scales;
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::kit::{BankSample, KitSample};
use ordrumbox_engine::offline::{EXPORT_RATE, RenderSetup};
use ordrumbox_engine::{SampleBank, SynthPresets, wav};
use ordrumbox_test_support::Noise;

pub const RATE: f64 = EXPORT_RATE as f64;

/// The frequency of the sines.
pub const TONE_HZ: f64 = 440.0;

/// White noise `seconds` long at `level`, the same at every run, with 1 ms
/// fades so that it has no click of its own.
pub fn noise(seconds: f64, level: f64) -> Vec<f32> {
    let frames = frame(seconds);
    let white = Noise::new(0x1234_5678);
    white.take(frames).enumerate().map(|(i, x)| (x * level * edge(i, frames, frame(0.001))) as f32).collect()
}

/// A sine of `TONE_HZ`, `frames` long, at `first` for its first half and
/// `second` for the other, with 2 ms fades.
pub fn sine(frames: usize, (first, second): (f64, f64)) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            let level = if i < frames / 2 { first } else { second };
            let phase = std::f64::consts::TAU * TONE_HZ * i as f64 / RATE;
            (phase.sin() * level * edge(i, frames, frame(0.002))) as f32
        })
        .collect()
}

/// A render of kit `t`, whose `samples` are named by their instrument; each
/// one decays to -60 dB in 100 s, flat over a render.
pub fn setup(samples: Vec<(&str, Vec<f32>)>) -> RenderSetup {
    let sample = |(key, buffer): (&str, Vec<f32>)| BankSample {
        kit: "t".into(),
        sample: KitSample {
            key: Some(key.into()),
            display_name: key.to_lowercase(),
            path: format!("t/{key}.wav"),
            decay_ms: Some(100_000.0),
            ..Default::default()
        },
        buffer: SampleBuffer::mono(buffer, EXPORT_RATE).into(),
    };
    RenderSetup {
        bank: Arc::new(SampleBank::from_samples(samples.into_iter().map(sample).collect())),
        scales: Scales::default(),
        synths: SynthPresets::default(),
        kit: "t".into(),
        sample_rate: EXPORT_RATE,
        seed: 1,
        master: Default::default(),
        returns: Default::default(),
        is_binaural: false,
    }
}

/// The frame `seconds` into a render.
pub fn frame(seconds: f64) -> usize {
    (seconds * RATE).round() as usize
}

/// A linear fade in and out of `fade` frames over `frames`, at frame `i`.
pub fn edge(i: usize, frames: usize, fade: usize) -> f64 {
    (i.min(frames - 1 - i) as f64 / fade as f64).min(1.0)
}

/// The stereo channels of a WAV file.
#[derive(Debug, Clone, PartialEq)]
pub struct Wav {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

/// `left` and `right` written to a 16-bit WAV file and read back, unclipped.
pub fn through_wav(left: &[f32], right: &[f32]) -> Wav {
    let file = wav::decode(&wav::encode(left, right, EXPORT_RATE).unwrap()).expect("reads back");
    assert_eq!(file.sample_rate(), EXPORT_RATE);
    let right = file.right().expect("a stereo file");
    assert!(file.left().iter().chain(right).all(|s| s.abs() < 1.0), "no clipping");
    Wav { left: file.left().to_vec(), right: right.to_vec() }
}

pub fn energy(signal: &[f32]) -> f64 {
    signal.iter().map(|&s| f64::from(s).powi(2)).sum()
}

/// The signal between two times, seconds.
pub fn span(signal: &[f32], from: f64, to: f64) -> &[f32] {
    &signal[frame(from)..frame(to)]
}

/// Energy of the first difference over energy: about 2 for white noise,
/// near 0 for a signal without highs.
pub fn brightness(signal: &[f32]) -> f64 {
    let diff: f64 = signal.windows(2).map(|w| f64::from(w[1] - w[0]).powi(2)).sum();
    diff / energy(signal)
}

/// Amplitude of the `hz` component of `signal` (a Goertzel filter).
pub fn amplitude_at(signal: &[f32], hz: f64) -> f64 {
    let coefficient = 2.0 * (std::f64::consts::TAU * hz / RATE).cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for &x in signal {
        let s = f64::from(x) + coefficient * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    (s1 * s1 + s2 * s2 - coefficient * s1 * s2).sqrt() * 2.0 / signal.len() as f64
}
