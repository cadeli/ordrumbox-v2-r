//! The 24 dB/oct filter shared by the channel strip and the synth voice: two
//! 12 dB/oct state-variable stages in series.

use std::f64::consts::FRAC_1_SQRT_2;

/// Q of the first stage of a 4-pole Butterworth: at the default Q (0.707)
/// the 24 dB/oct lowpass and highpass are flat up to the cutoff.
const BUTTERWORTH_Q1: f64 = 0.541_196_100_146_197;
/// Q of the second stage of a 4-pole Butterworth.
const BUTTERWORTH_Q2: f64 = 1.306_562_964_876_376_5;

/// How steeply a filter cuts: 12 dB per octave (one stage), or 24 (two in
/// series). The same as `ordrumbox_core::FilterSlope`, which a track's file
/// holds; this one a synth preset's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterSlope {
    #[default]
    Db12,
    Db24,
}

impl FilterSlope {
    /// From this many dB per octave up, two stages.
    const DB24_FROM: f64 = 18.0;

    /// The slope of `db_per_octave`: the nearer of 12 and 24 (NaN is 12).
    #[must_use]
    pub fn from_db_per_octave(db_per_octave: f64) -> Self {
        if db_per_octave >= Self::DB24_FROM { Self::Db24 } else { Self::Db12 }
    }

    /// Its dB per octave.
    #[must_use]
    pub const fn db_per_octave(self) -> f64 {
        match self {
            Self::Db12 => 12.0,
            Self::Db24 => 24.0,
        }
    }

    /// Whether it takes two stages.
    #[inline]
    #[must_use]
    pub const fn is_steep(self) -> bool {
        matches!(self, Self::Db24)
    }
}

/// What a state-variable filter lets through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterMode {
    #[default]
    Lowpass,
    Highpass,
    Bandpass,
    Notch,
}

impl FilterMode {
    /// Every mode, each at its code.
    pub const ALL: [Self; 4] = [Self::Lowpass, Self::Highpass, Self::Bandpass, Self::Notch];

    /// Its code: its place in [`Self::ALL`].
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The mode a strip's `filter_mode` setting stands for: the nearest code,
    /// the notch above the last (NaN is the notch).
    #[must_use]
    pub fn from_setting(setting: f64) -> Self {
        if setting < 0.5 {
            Self::Lowpass
        } else if setting < 1.5 {
            Self::Highpass
        } else if setting < 2.5 {
            Self::Bandpass
        } else {
            Self::Notch
        }
    }
}

/// Damping (1/Q) of the stage of a 24 dB/oct lowpass or highpass that carries
/// the resonance, whose single stage would have damping `k`: the lowest a stage takes.
#[inline]
pub(crate) const fn resonant_damping(k: f64) -> f64 {
    k * FRAC_1_SQRT_2 / BUTTERWORTH_Q2
}

/// Dampings (1/Q) of the two stages of a 24 dB/oct filter in `mode` whose
/// single stage would have damping `k`, and the gain applied to the second
/// stage's output.
///
/// The lowpass and highpass are a Butterworth pair whose second stage carries
/// the resonance, so the peak at the cutoff is as high as one stage's at the
/// same Q. The bandpass and notch repeat the stage; the second bandpass is
/// normalized (peak gain 1), so the peak stays the single stage's.
#[inline]
#[must_use]
pub fn stages(k: f64, mode: FilterMode) -> (f64, f64, f64) {
    match mode {
        FilterMode::Lowpass | FilterMode::Highpass => (1.0 / BUTTERWORTH_Q1, resonant_damping(k), 1.0),
        FilterMode::Bandpass => (k, k, k),
        FilterMode::Notch => (k, k, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slope_is_the_nearer_of_the_two() {
        let read =
            [0.0, 12.0, 17.9, 18.0, 24.0, f64::NAN].map(|db| FilterSlope::from_db_per_octave(db).db_per_octave());
        assert_eq!(read, [12.0, 12.0, 12.0, 24.0, 24.0, 12.0]);
    }
}
