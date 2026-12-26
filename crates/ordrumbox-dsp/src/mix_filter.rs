//! The filter of the whole mix, played by hand: a stereo low-pass
//! (24 dB/oct) that one position moves, from dark to open.

use crate::MAX_FILTER_FREQ;
use crate::svf::{Svf, SvfCoeffs, coefficient};

/// The cutoff at the dark end, Hz: the kick's body is left.
const DARK_HZ: f64 = 80.0;
/// `1 / q` of the two stages: a Butterworth slope, flat up to the cutoff.
const DAMPINGS: [f64; 2] = [1.847_759, 0.765_367];
/// How far from open the filter is heard in full, as a share of its way:
/// nearer, the sound unfiltered comes back in.
const FADE_SHARE: f64 = 0.05;

/// The filter's position when it is open: the mix goes by untouched.
pub const OPEN: f32 = 1.0;

/// The cutoff, Hz, at `position` (0 dark, [`OPEN`] open), as many octaves
/// for each part of the way.
#[must_use]
pub fn cutoff_hz(position: f32) -> f64 {
    DARK_HZ * (MAX_FILTER_FREQ / DARK_HZ).powf(f64::from(position.clamp(0.0, OPEN)))
}

/// The filter and what it remembers of the sound.
#[derive(Debug, Clone)]
pub struct MixFilter {
    sample_rate: f64,
    left: [Svf; 2],
    right: [Svf; 2],
    /// The share of the output that was filtered at the end of the last block.
    wet: f64,
}

impl MixFilter {
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self { sample_rate: f64::from(sample_rate), left: Default::default(), right: Default::default(), wet: 0.0 }
    }

    /// Forget the sound heard.
    pub fn clear(&mut self) {
        self.left = Default::default();
        self.right = Default::default();
        self.wet = 0.0;
    }

    /// Filter a block in place at `position`: left bit for bit as it is once open.
    pub fn process(&mut self, position: f32, left: &mut [f32], right: &mut [f32]) {
        let target = ((1.0 - f64::from(position)) / FADE_SHARE).clamp(0.0, 1.0);
        let frames = left.len().min(right.len());
        if frames == 0 {
            return;
        }
        if target == 0.0 && self.wet == 0.0 {
            return;
        }
        let g = coefficient(cutoff_hz(position), self.sample_rate);
        let coefficients = DAMPINGS.map(|k| SvfCoeffs::new(g, k));
        let step = (target - self.wet) / frames as f64;
        for (stages, side) in [(&mut self.left, &mut left[..frames]), (&mut self.right, &mut right[..frames])] {
            filter_side(stages, &coefficients, (self.wet, step), side);
        }
        self.wet = target;
        if target == 0.0 {
            self.clear();
        }
    }
}

/// One side of a block through both stages, the filtered share going from
/// `wet` by `step` a frame.
#[inline]
fn filter_side(stages: &mut [Svf; 2], coefficients: &[SvfCoeffs; 2], (wet, step): (f64, f64), side: &mut [f32]) {
    let ([first, second], [c1, c2]) = (stages, coefficients);
    let mut wet = wet;
    for s in side {
        wet += step;
        let dry = f64::from(*s);
        let [once, ..] = first.step(dry, c1);
        let [filtered, ..] = second.step(once, c2);
        *s = (dry + (filtered - dry) * wet) as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// The loudest sample of the last blocks of a sine at `hz` through the filter at `position`.
    fn level(hz: f64, position: f32) -> f32 {
        let mut filter = MixFilter::new(RATE);
        let mut peak = 0.0_f32;
        for block in 0..200 {
            let sine = |i: usize| {
                let t = (block * 128 + i) as f64 / f64::from(RATE);
                (std::f64::consts::TAU * hz * t).sin() as f32
            };
            let mut left: Vec<f32> = (0..128).map(sine).collect();
            let mut right = left.clone();
            filter.process(position, &mut left, &mut right);
            assert_eq!(left, right, "both sides alike");
            if block > 150 {
                peak = left.iter().fold(peak, |peak, s| peak.max(s.abs()));
            }
        }
        peak
    }

    #[test]
    fn the_position_goes_from_dark_to_open() {
        assert!((cutoff_hz(0.0) - DARK_HZ).abs() < 1e-9);
        assert!((cutoff_hz(OPEN) - MAX_FILTER_FREQ).abs() < 1e-6);
        assert!((cutoff_hz(0.5) - (DARK_HZ * MAX_FILTER_FREQ).sqrt()).abs() < 1e-6, "halfway: as many octaves");
    }

    #[test]
    fn the_treble_goes_and_the_bass_stays() {
        assert!(level(50.0, 0.4) > 0.97, "{}", level(50.0, 0.4));
        assert!(level(8_000.0, 0.4) < 0.01, "{}", level(8_000.0, 0.4));
    }

    #[test]
    fn once_open_the_mix_goes_by_bit_for_bit() {
        let mut filter = MixFilter::new(RATE);
        let input: Vec<f32> = (0..128).map(|i| (i as f32 * 0.37).sin()).collect();
        let through = |filter: &mut MixFilter, position: f32| {
            let (mut left, mut right) = (input.clone(), input.clone());
            filter.process(position, &mut left, &mut right);
            left
        };
        assert_eq!(through(&mut filter, OPEN), input);
        assert_ne!(through(&mut filter, 0.2), input);
        assert_ne!(through(&mut filter, OPEN), input, "the filter fades out over a block");
        assert_eq!(through(&mut filter, OPEN), input);
    }

    #[test]
    fn a_sound_that_is_not_a_number_does_not_stay_in_the_filter() {
        let mut filter = MixFilter::new(RATE);
        filter.process(0.3, &mut [f32::NAN; 128], &mut [f32::INFINITY; 128]);
        let (mut left, mut right) = ([0.5; 128], [0.5; 128]);
        filter.process(0.3, &mut left, &mut right);
        assert!(left.iter().chain(&right).all(|s| s.is_finite()));
    }
}
