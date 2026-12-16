//! The coefficients of a synth voice's filters (the main one and the noise's),
//! whose cutoff and resonance move from one sample to the next.

use std::f64::consts::PI;

use super::within;
use crate::slope::{self, FilterMode};
use crate::svf::SvfCoeffs;

/// Highest filter cutoff, as a fraction of the sample rate.
pub(super) const MAX_CUTOFF_RATIO: f64 = 0.45;

/// Filter coefficient `g` of a cutoff of `freq` Hz, kept in the audible
/// range and under [`MAX_CUTOFF_RATIO`].
pub(super) fn cutoff_coefficient(freq: f64, sample_rate: f64) -> f64 {
    let freq = within(freq, crate::MIN_FILTER_FREQ, crate::MAX_FILTER_FREQ).min(sample_rate * MAX_CUTOFF_RATIO);
    (PI * freq / sample_rate).tan()
}

/// `cutoff` moved `depth` (0–1) of the way to `end`, both Hz, counted in
/// octaves: from 200 Hz halfway to 20 kHz is 2 kHz. A cutoff a modulation
/// pushed out of the audible range starts from its edge.
#[inline]
pub(super) fn octaves_towards(cutoff: f64, end: f64, depth: f64) -> f64 {
    let from = within(cutoff, crate::MIN_FILTER_FREQ, crate::MAX_FILTER_FREQ);
    from * (depth * (end / from).ln()).exp()
}

/// The range a stage's coefficient `g` is kept in: past it the filter
/// blows up or stops passing anything.
const G_RANGE: (f64, f64) = (0.0001, 10.0);
/// The range a stage's damping `k` is kept in (a Q of 20 to 0.1).
const K_RANGE: (f64, f64) = (0.05, 10.0);

/// The coefficients of a stage at coefficient `g` and damping `k`, which a
/// modulation may have pushed out of range.
#[inline]
pub(super) fn coefficients(g: f64, k: f64) -> SvfCoeffs {
    SvfCoeffs::new(within(g, G_RANGE.0, G_RANGE.1), within(k, K_RANGE.0, K_RANGE.1))
}

/// The coefficients of the main filter's stages at one cutoff and damping:
/// the first stage's, and for 24 dB/oct the second's and its output gain.
#[derive(Debug, Clone, Copy)]
pub(super) struct FilterStages {
    pub(super) first: SvfCoeffs,
    pub(super) second: SvfCoeffs,
    pub(super) gain_2: f64,
}

impl FilterStages {
    /// The stages at coefficient `g` and damping `k` of a filter in `mode`,
    /// two of them when `is_steep`.
    #[inline]
    pub(super) fn new(g: f64, k: f64, mode: FilterMode, is_steep: bool) -> Self {
        if !is_steep {
            let first = coefficients(g, k);
            return Self { first, second: first, gain_2: 1.0 };
        }
        let (k1, k2, gain_2) = slope::stages(k, mode);
        Self { first: coefficients(g, k1), second: coefficients(g, k2), gain_2 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cutoff_stops_below_half_the_sample_rate() {
        assert!((cutoff_coefficient(1e9, 8_000.0) - (PI * MAX_CUTOFF_RATIO).tan()).abs() < 1e-9);
        assert_eq!(cutoff_coefficient(0.0, 48_000.0), (PI * crate::MIN_FILTER_FREQ / 48_000.0).tan());
    }

    #[test]
    fn octaves_split_the_way_evenly() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-6 * b;
        assert!(close(octaves_towards(200.0, 20_000.0, 0.5), 2_000.0));
        assert!(close(octaves_towards(200.0, 20_000.0, 0.0), 200.0));
        assert!(close(octaves_towards(200.0, 20_000.0, 1.0), 20_000.0));
        assert!(close(octaves_towards(8_000.0, 20.0, 0.5), 400.0), "closing, down as many octaves");
        assert!(octaves_towards(-50.0, 20_000.0, 0.5).is_finite(), "a cutoff modulated below zero");
    }
}
