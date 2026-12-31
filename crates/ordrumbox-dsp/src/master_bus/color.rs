//! The colour of the master bus: a lift of the mids and highs (its
//! presence), then a tape saturation mixed with the clean sound, the lows
//! left out of it. They are the equalizer and the saturation of a strip,
//! each set by one amount.

use super::MasterSettings;
use crate::StripSettings;
use crate::strip::Saturation;
use crate::strip::eq::{Eq, EqBlock};
use crate::strip::saturation::{SaturationBlock, SaturationState};
use crate::switch_value;

/// The gains of the presence at full amount, dB, and where its bell is, Hz.
const MID_DB: f32 = 3.0;
const HIGH_DB: f32 = 5.0;
const MID_HZ: f32 = 1_800.0;
/// The drive of the saturation, the same at every amount.
const DRIVE: f32 = 3.0;
/// The share of the driven sound at full amount.
const FULL_BLEND: f32 = 0.9;
/// Hz under which the sound stays clean: a kick and a bass keep their weight.
const SPLIT_HZ: f32 = 150.0;

/// The state of the colour.
#[derive(Debug, Clone, Default)]
pub(super) struct Color {
    eq: Eq,
    saturation: SaturationState,
}

/// The colour of a block: the parts that do something.
#[derive(Debug, Clone, Copy)]
pub(super) struct ColorBlock {
    eq: Option<EqBlock>,
    saturation: Option<SaturationBlock>,
}

impl ColorBlock {
    /// The colour of `s`, already clamped, at `sample_rate`.
    pub(super) fn new(s: &MasterSettings, sample_rate: f64) -> Self {
        let (saturation, presence) = (s.saturation * s.saturation_on, s.presence * s.presence_on);
        let blend = FULL_BLEND * saturation;
        let strip = StripSettings {
            eq_mid_db: MID_DB * presence,
            eq_mid_hz: MID_HZ,
            eq_high_db: HIGH_DB * presence,
            saturation_type: f32::from(Saturation::Tape.code()),
            saturation_on: switch_value(saturation > 0.0),
            saturation_drive: DRIVE,
            saturation_split_hz: SPLIT_HZ,
            saturation_blend: blend,
            // Halfway, in dB, between the lows, which stay clean, and a soft sound over the split,
            // which the drive lifts: the one goes down by what the other goes up.
            saturation_makeup: (1.0 + blend * (DRIVE - 1.0)).sqrt().recip(),
            ..StripSettings::default()
        };
        Self { eq: EqBlock::new(&strip, sample_rate), saturation: SaturationBlock::new(&strip, sample_rate) }
    }
}

impl Color {
    /// Ready for a block of `block`: a part turned back on starts from silence.
    pub(super) fn prepare(&mut self, block: &ColorBlock) {
        self.eq.prepare(block.eq.as_ref());
        self.saturation.prepare(block.saturation.as_ref());
    }

    /// One frame through the colour.
    #[inline]
    pub(super) fn process(&mut self, block: &ColorBlock, [mut l, mut r]: [f64; 2]) -> [f64; 2] {
        if let Some(eq) = &block.eq {
            (l, r) = self.eq.process(eq, l, r);
        }
        if let Some(saturation) = &block.saturation {
            (l, r) = self.saturation.process(saturation, l, r);
        }
        [l, r]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gain_to_db;
    use std::f64::consts::TAU;

    const RATE: f64 = 48_000.0;

    /// The level at `at` Hz, dB over the input's, of a sine of `peak` at `hz` through the colour of `s`.
    fn level(s: &MasterSettings, hz: f64, peak: f64, at: f64) -> f64 {
        let block = ColorBlock::new(s, RATE);
        let mut color = Color::default();
        color.prepare(&block);
        let (mut re, mut im) = (0.0, 0.0);
        for i in 0..48_000 {
            let time = f64::from(i) / RATE;
            let [l, _] = color.process(&block, [peak * (TAU * hz * time).sin(); 2]);
            if i >= 24_000 {
                re += l * (TAU * at * time).cos();
                im += l * (TAU * at * time).sin();
            }
        }
        gain_to_db(f64::hypot(re, im) / 12_000.0 / peak)
    }

    fn colored(saturation: f32, presence: f32) -> MasterSettings {
        MasterSettings { saturation, presence, ..MasterSettings::default() }
    }

    #[test]
    fn at_zero_it_leaves_the_sound_as_it_is() {
        let block = ColorBlock::new(&colored(0.0, 0.0), RATE);
        assert_eq!(Color::default().process(&block, [0.3, -0.7]), [0.3, -0.7]);
    }

    #[test]
    fn the_presence_lifts_the_mids_and_the_highs_only() {
        let full = colored(0.0, 1.0);
        assert!(level(&full, 60.0, 0.1, 60.0).abs() < 0.1);
        assert!(level(&full, 1_800.0, 0.1, 1_800.0) > 2.5);
        assert!(level(&full, 14_000.0, 0.1, 14_000.0) > 4.0);
    }

    #[test]
    fn the_saturation_adds_harmonics_over_the_split_and_keeps_a_kick_clean() {
        let full = colored(1.0, 0.0);
        let third = |hz: f64| level(&full, hz, 0.5, 3.0 * hz) - level(&full, hz, 0.5, hz);
        assert!(third(1_000.0) > -30.0, "{}", third(1_000.0));
        assert!(third(50.0) < third(1_000.0) - 10.0, "{}", third(50.0));
    }
}
