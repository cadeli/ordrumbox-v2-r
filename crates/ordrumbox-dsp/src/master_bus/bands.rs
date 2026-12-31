//! The master's compressor in three bands: the mix is split into its lows,
//! its mids and its highs, each turned down by its own level, so that a kick
//! no longer pulls the rest of the mix down with it.

use std::f64::consts::SQRT_2;

use super::MasterSettings;
use crate::compressor::Compressor;
use crate::db_to_gain;
use crate::svf::{Svf, SvfCoeffs, coefficient};

/// Where the lows end and where the highs start, Hz.
const LOW_SPLIT_HZ: f64 = 140.0;
const HIGH_SPLIT_HZ: f64 = 2_500.0;
/// The bands, from the lowest.
const BAND_COUNT: usize = 3;
/// Each band's threshold over the compressor's, dB: a band is softer than the
/// mix it is taken from. These keep the balance of the median demo song.
const THRESHOLD_OFFSETS_DB: [f64; BAND_COUNT] = [-4.5, -5.6, -15.7];
/// Each band's attack and release, as shares of the compressor's: quicker the higher it is.
const ATTACK_SHARES: [f64; BAND_COUNT] = [1.5, 1.0, 0.5];
const RELEASE_SHARES: [f64; BAND_COUNT] = [1.0, 1.0, 0.6];
/// How long the bands take to come in or to go: splitting turns the phase of the mix, which would click.
const FADE_SECONDS: f64 = 0.02;

/// The compressor of each band for one block, and the splits between them.
#[derive(Debug, Clone, Copy)]
pub(super) struct BandsBlock {
    /// From one gain for the whole mix (0) to a gain for each band (1).
    amount: f64,
    compressors: [Compressor; BAND_COUNT],
    low_split: SvfCoeffs,
    high_split: SvfCoeffs,
    fade_step: f64,
}

impl BandsBlock {
    /// The bands of `s`, already clamped, at `sample_rate`.
    pub(super) fn new(s: &MasterSettings, sample_rate: f64) -> Self {
        let split = |hz: f64| SvfCoeffs::new(coefficient(hz, sample_rate), SQRT_2);
        Self {
            amount: f64::from(s.multiband),
            compressors: std::array::from_fn(|band| {
                Compressor::new(
                    (f64::from(s.threshold) + THRESHOLD_OFFSETS_DB[band], f64::from(s.ratio), f64::from(s.knee)),
                    (f64::from(s.attack) * ATTACK_SHARES[band], f64::from(s.release) * RELEASE_SHARES[band]),
                    sample_rate,
                )
            }),
            low_split: split(LOW_SPLIT_HZ),
            high_split: split(HIGH_SPLIT_HZ),
            fade_step: 1.0 / (FADE_SECONDS * sample_rate).max(1.0),
        }
    }
}

/// A split in two, 24 dB an octave each way: the lows and the highs add up to
/// the sound, its phase turned.
#[derive(Debug, Clone, Copy, Default)]
struct Split {
    first: Svf,
    low: Svf,
    high: Svf,
}

impl Split {
    /// `x`, under and over the split.
    #[inline]
    fn step(&mut self, x: f64, c: &SvfCoeffs) -> [f64; 2] {
        let [low, high, _] = self.first.step(x, c);
        [self.low.step(low, c)[0], self.high.step(high, c)[1]]
    }
}

/// The filters that split one side of the mix.
#[derive(Debug, Clone, Copy, Default)]
struct SideSplit {
    low: Split,
    high: Split,
    /// Turns the phase of the lows as the split of the highs turns the rest's.
    align: Svf,
}

impl SideSplit {
    /// `x` in its bands.
    #[inline]
    fn step(&mut self, x: f64, block: &BandsBlock) -> [f64; BAND_COUNT] {
        let [low, rest] = self.low.step(x, &block.low_split);
        let [lowpass, highpass, bandpass] = self.align.step(low, &block.high_split);
        let [mid, high] = self.high.step(rest, &block.high_split);
        [lowpass + highpass - SQRT_2 * bandpass, mid, high]
    }
}

/// The state of the bands. A pair is `[left, right]`.
#[derive(Debug, Clone, Default)]
pub(super) struct Bands {
    sides: [SideSplit; 2],
    /// Each band's gain, dB (0 or less).
    reductions_db: [f64; BAND_COUNT],
    /// How much of the bands is heard in place of the whole mix, 0 to 1; none before the first block.
    share: Option<f64>,
}

impl Bands {
    /// Ready for a block of `block`: whether the bands play in it, or are
    /// still fading out. The first block starts where it is to go.
    pub(super) fn prepare(&mut self, block: &BandsBlock) -> bool {
        let target = Self::target(block);
        let is_playing = target > 0.0 || self.share.is_some_and(|share| share > 0.0);
        if !is_playing {
            *self = Self::default();
        }
        self.share.get_or_insert(target);
        is_playing
    }

    fn target(block: &BandsBlock) -> f64 {
        if block.amount > 0.0 { 1.0 } else { 0.0 }
    }

    /// Whether no level that is not a finite number got into the state (the filters forget them).
    pub(super) fn is_finite(&self) -> bool {
        self.reductions_db.iter().all(|db| db.is_finite())
    }

    /// The frame `x` with each band turned down, `whole_db` being the gain
    /// the compressor has for the whole mix, dB; and how much of it is heard.
    #[inline]
    pub(super) fn process(&mut self, block: &BandsBlock, x: [f64; 2], whole_db: f64) -> ([f64; 2], f64) {
        let [left_side, right_side] = &mut self.sides;
        let (left, right) = (left_side.step(x[0], block), right_side.step(x[1], block));
        let mut out = [0.0; 2];
        for (((l, r), reduction_db), compressor) in
            left.iter().zip(&right).zip(&mut self.reductions_db).zip(&block.compressors)
        {
            let band_db = compressor.follow(reduction_db, l.abs().max(r.abs()));
            let gain = db_to_gain(whole_db + block.amount * (band_db - whole_db));
            out[0] += l * gain;
            out[1] += r * gain;
        }
        let target = Self::target(block);
        let share = self.share.unwrap_or(target);
        self.share = Some(share + (target - share).clamp(-block.fade_step, block.fade_step));
        (out, share)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gain_to_db;

    const RATE: f64 = 48_000.0;

    /// The loudest of the second half of `heard`, a side.
    fn peak(heard: &[f64]) -> f64 {
        heard[heard.len() / 2..].iter().fold(0.0, |peak, x| peak.max(x.abs()))
    }

    #[test]
    fn the_bands_add_up_to_the_sound_when_nothing_is_turned_down() {
        let settings = MasterSettings { multiband: 1.0, ratio: 1.0, ..MasterSettings::default() };
        let block = BandsBlock::new(&settings, RATE);
        for hz in [40.0, LOW_SPLIT_HZ, 600.0, HIGH_SPLIT_HZ, 9_000.0] {
            let mut bands = Bands::default();
            assert!(bands.prepare(&block));
            let sine = (0..24_000).map(|i| (std::f64::consts::TAU * hz * f64::from(i) / RATE).sin());
            let heard: Vec<f64> = sine.map(|x| bands.process(&block, [x; 2], 0.0).0[0]).collect();
            assert!(gain_to_db(peak(&heard)).abs() < 0.1, "{hz} Hz: {} dB", gain_to_db(peak(&heard)));
        }
    }

    #[test]
    fn they_fade_in_and_out_but_start_where_they_are_to_go() {
        let block = |multiband: f32| BandsBlock::new(&MasterSettings { multiband, ..MasterSettings::default() }, RATE);
        let mut bands = Bands::default();
        assert!(bands.prepare(&block(1.0)));
        assert_eq!(bands.share, Some(1.0), "at once from a cold start");
        assert!(bands.prepare(&block(0.0)), "still heard");
        let shares: Vec<f64> = (0..1_000).map(|_| bands.process(&block(0.0), [0.1; 2], 0.0).1).collect();
        assert!(shares.windows(2).all(|w| w[0] >= w[1] && w[0] - w[1] < 0.01), "no jump");
        assert!(!bands.prepare(&block(0.0)), "gone");
        assert!(bands.prepare(&block(0.5)));
        assert_eq!(bands.share, Some(0.0), "in slowly");
    }
}
