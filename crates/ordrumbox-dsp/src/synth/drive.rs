//! The drive: the voice's saturation, in two stages. Before the filter, the
//! oscillators and the noise are pushed into a soft clipper, up to
//! [`PRE_GAIN_MAX`] times; after it, what the filter lets through is bent
//! again, lighter and lopsided, so that harmonics a low cutoff took away come
//! back, even ones among them. Each stage holds the level of a signal at
//! [`REFERENCE`] where it is: more drive changes the timbre, not the volume.
//! Under [`FULL_WET`] each stage is mixed with the dry signal, so the knob
//! starts from the clean sound. A DC blocker after the second stage takes off
//! what its lopsidedness adds.

use super::{Block, SynthVoice};
use crate::denormal::flush_finite;

/// The most the first stage raises the signal before clipping it (about +24 dB).
const PRE_GAIN_MAX: f64 = 16.0;
/// The most the second stage raises the filtered signal (+12 dB).
const POST_GAIN_MAX: f64 = 4.0;
/// How far off centre the second stage clips at full drive: its even harmonics.
const POST_BIAS_MAX: f64 = 0.25;
/// The peak level each stage keeps where it was: a voice's usual level.
const REFERENCE: f64 = 0.5;
/// The drive from which both stages are wholly wet.
const FULL_WET: f64 = 0.2;
/// The DC blocker's corner, Hz: under the lowest bass note.
const DC_CORNER_HZ: f64 = 10.0;

/// `x` softly clipped to ±1: a rational fit of `tanh`, exact at 0 and from ±3 on.
#[inline]
#[must_use]
pub fn soft_clip(x: f64) -> f64 {
    if x.abs() >= 3.0 {
        return x.signum();
    }
    let square = x * x;
    x * (27.0 + square) / (27.0 + 9.0 * square)
}

/// `x` through the drive's first stage at `drive` (0–1): what the editor's
/// scope shows. Works the stage out each call: not for the render path.
#[must_use]
pub fn saturate(x: f64, drive: f64) -> f64 {
    Drive::new(drive).pre(x)
}

/// One stage of the drive, worked out from its amount.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stage {
    gain: f64,
    bias: f64,
    /// The clipper's output at rest (its bias), taken off.
    offset: f64,
    /// What brings a signal at [`REFERENCE`] back to it.
    level: f64,
    /// The share of the clipped signal in the output.
    wet: f64,
}

impl Stage {
    /// A stage raising the signal `gain_max` to the power `drive` times and clipping it
    /// `bias_max` off centre, at `drive` (0–1).
    fn new(drive: f64, gain_max: f64, bias_max: f64) -> Self {
        // Exponential: the knob moves by equal steps in dB, fine at the bottom.
        let gain = gain_max.powf(drive);
        let bias = drive * bias_max;
        let offset = soft_clip(bias);
        let reached = soft_clip(gain * REFERENCE + bias) - offset;
        let level = if reached > 0.0 { REFERENCE / reached } else { 1.0 };
        Self { gain, bias, offset, level, wet: (drive / FULL_WET).min(1.0) }
    }

    #[inline]
    fn apply(&self, x: f64) -> f64 {
        let clipped = (soft_clip(self.gain * x + self.bias) - self.offset) * self.level;
        x + (clipped - x) * self.wet
    }
}

/// The drive at one amount: both stages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Drive {
    pre: Stage,
    post: Stage,
}

impl Drive {
    /// The drive at `amount` (0–1, held to it).
    pub(super) fn new(amount: f64) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        Self { pre: Stage::new(amount, PRE_GAIN_MAX, 0.0), post: Stage::new(amount, POST_GAIN_MAX, POST_BIAS_MAX) }
    }

    /// The oscillators and the noise, before the filter.
    #[inline]
    pub(super) fn pre(&self, x: f64) -> f64 {
        self.pre.apply(x)
    }

    /// The filter's output, before the DC blocker.
    #[inline]
    pub(super) fn post(&self, x: f64) -> f64 {
        self.post.apply(x)
    }
}

impl SynthVoice {
    /// The filter's output, left and right, through the drive's second stage and the DC blocker.
    #[inline]
    pub(super) fn drive_post(&mut self, b: &Block, drive: &Drive, x: [f64; 2]) -> [f64; 2] {
        let [left_blocker, right_blocker] = &mut self.dc_blockers;
        let left = left_blocker.apply(drive.post(x[0]), b.dc_pole);
        let right = if b.is_stereo { right_blocker.apply(drive.post(x[1]), b.dc_pole) } else { left };
        [left, right]
    }
}

/// The share of its last output the DC blocker keeps a sample at `sample_rate`.
pub(super) fn dc_pole(sample_rate: f64) -> f64 {
    (1.0 - std::f64::consts::TAU * DC_CORNER_HZ / sample_rate).clamp(0.0, 1.0)
}

/// A one-pole high-pass under the audible range: what the second stage adds as DC, taken off.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct DcBlocker {
    input: f64,
    output: f64,
}

impl DcBlocker {
    #[inline]
    pub(super) fn apply(&mut self, x: f64, pole: f64) -> f64 {
        self.output = x - self.input + pole * self.output;
        self.input = x;
        flush_finite(&mut self.output);
        self.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The peak of a sine of `peak` through `shape`, and its third and second harmonics against its first.
    fn measure(peak: f64, shape: impl Fn(f64) -> f64) -> (f64, f64, f64) {
        let n = 2048;
        let y: Vec<f64> =
            (0..n).map(|i| shape(peak * (std::f64::consts::TAU * i as f64 / f64::from(n)).sin())).collect();
        let harmonic = |k: f64| {
            let (re, im) = y.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, v)| {
                let a = std::f64::consts::TAU * k * i as f64 / f64::from(n);
                (re + v * a.cos(), im + v * a.sin())
            });
            f64::hypot(re, im)
        };
        let first = harmonic(1.0);
        (y.iter().fold(0.0, |m: f64, v| m.max(v.abs())), harmonic(3.0) / first, harmonic(2.0) / first)
    }

    #[test]
    fn the_soft_clip_is_tanh_like() {
        assert_eq!(soft_clip(0.0), 0.0);
        assert_eq!((soft_clip(3.0), soft_clip(-7.0)), (1.0, -1.0));
        assert!((soft_clip(0.5) - 0.5f64.tanh()).abs() < 0.01);
        // Rising all the way.
        let steps: Vec<f64> = (0..400).map(|i| soft_clip(f64::from(i) / 100.0)).collect();
        assert!(steps.windows(2).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn no_drive_is_the_clean_signal_and_a_little_is_a_little() {
        let none = Drive::new(0.0);
        assert_eq!((none.pre(0.7), none.post(-0.3)), (0.7, -0.3));
        let little = Drive::new(0.01);
        assert!((little.pre(0.7) - 0.7).abs() < 0.01, "{}", little.pre(0.7));
    }

    #[test]
    fn more_drive_more_harmonics_at_the_same_level() {
        let mut last_third = 0.0;
        for amount in [0.25, 0.5, 1.0] {
            let drive = Drive::new(amount);
            let (peak, third, _) = measure(REFERENCE, |x| drive.pre(x));
            assert!((peak - REFERENCE).abs() < 1e-9, "{amount}: {peak}");
            assert!(third > last_third, "{amount}: {third}");
            last_third = third;
        }
        // Full drive: the third harmonic under 6 dB from the first (a sine near a square).
        assert!(last_third > 0.25, "{last_third}");
    }

    #[test]
    fn the_second_stage_adds_even_harmonics() {
        let (_, _, clean) = measure(REFERENCE, |x| Drive::new(0.0).post(x));
        let (_, _, driven) = measure(REFERENCE, |x| Drive::new(1.0).post(x));
        assert!(clean < 1e-9 && driven > 0.03, "{clean} {driven}");
    }

    #[test]
    fn the_dc_blocker_takes_off_a_constant() {
        let pole = dc_pole(44_100.0);
        let mut blocker = DcBlocker::default();
        let last = (0..44_100).fold(0.0, |_, _| blocker.apply(0.3, pole));
        assert!(last.abs() < 1e-3, "{last}");
    }
}
