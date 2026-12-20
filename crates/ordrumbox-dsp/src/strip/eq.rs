//! A strip's three-band equalizer: a low shelf, a bell and a high shelf in
//! series, each the state-variable filter of [`crate::svf`] with its outputs
//! mixed back into the signal. A band at 0 dB is skipped.

use std::f64::consts::FRAC_1_SQRT_2;

use super::StripSettings;
use crate::db_to_gain;
use crate::svf::{self, Svf, SvfCoeffs};

/// Corner of the low shelf and of the high shelf, Hz (half their gain, in dB).
const LOW_HZ: f64 = 100.0;
const HIGH_HZ: f64 = 8_000.0;
/// Q of the shelves: the steepest without a bump.
const SHELF_Q: f64 = FRAC_1_SQRT_2;
/// Q of the bell: about an octave and a half wide.
const BELL_Q: f64 = 0.9;
/// The gain, dB either side of 0, under which a band does nothing: a glide
/// to 0 dB ends there.
const FLAT_DB: f64 = 0.001;

/// The bands of the equalizer.
const BAND_COUNT: usize = 3;

/// The state of the equalizer: each band's filters, [left, right].
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Eq {
    bands: [[Svf; 2]; BAND_COUNT],
}

impl Eq {
    /// Ready for a block of `block`: a band turned back on starts from silence.
    pub(super) fn prepare(&mut self, block: Option<&EqBlock>) {
        for (i, state) in self.bands.iter_mut().enumerate() {
            if block.is_none_or(|block| block.bands[i].is_none()) {
                *state = [Svf::default(); 2];
            }
        }
    }

    /// One frame through the bands.
    #[inline]
    pub(super) fn process(&mut self, block: &EqBlock, mut l: f64, mut r: f64) -> (f64, f64) {
        for (band, [left, right]) in block.bands.iter().zip(&mut self.bands) {
            if let Some(band) = band {
                l = band.process(left, l);
                r = band.process(right, r);
            }
        }
        (l, r)
    }
}

/// The equalizer of a block, when a band is on.
#[derive(Debug, Clone, Copy)]
pub(super) struct EqBlock {
    /// The low shelf, the bell, the high shelf; `None`: at 0 dB.
    bands: [Option<Band>; BAND_COUNT],
}

impl EqBlock {
    pub(super) fn new(s: &StripSettings, sample_rate: f64) -> Option<Self> {
        let band = |db: f32, hz: f64, shape: fn(f64, f64) -> Band| {
            let db = f64::from(db);
            // The square root of the band's gain, as the shapes below take it.
            (db.abs() > FLAT_DB).then(|| shape(db_to_gain(db / 2.0), svf::coefficient(hz, sample_rate)))
        };
        let bands = [
            band(s.eq_low_db, LOW_HZ, Band::low_shelf),
            band(s.eq_mid_db, f64::from(s.eq_mid_hz), Band::bell),
            band(s.eq_high_db, HIGH_HZ, Band::high_shelf),
        ];
        bands.iter().any(Option::is_some).then_some(Self { bands })
    }
}

/// One band: its filter, and how much of the input, of the bandpass and of
/// the lowpass make its output. In the shapes, `a` is the square root of the
/// band's gain and `g` the tangent of its frequency ([`SvfCoeffs::new`]).
#[derive(Debug, Clone, Copy)]
struct Band {
    coeffs: SvfCoeffs,
    dry: f64,
    bandpass: f64,
    lowpass: f64,
}

impl Band {
    fn low_shelf(a: f64, g: f64) -> Self {
        let k = 1.0 / SHELF_Q;
        Self { coeffs: SvfCoeffs::new(g / a.sqrt(), k), dry: 1.0, bandpass: k * (a - 1.0), lowpass: a * a - 1.0 }
    }

    /// A cut is the mirror of the boost of the same gain.
    fn bell(a: f64, g: f64) -> Self {
        let k = 1.0 / (BELL_Q * a);
        Self { coeffs: SvfCoeffs::new(g, k), dry: 1.0, bandpass: k * (a * a - 1.0), lowpass: 0.0 }
    }

    fn high_shelf(a: f64, g: f64) -> Self {
        let k = 1.0 / SHELF_Q;
        Self { coeffs: SvfCoeffs::new(g * a.sqrt(), k), dry: a * a, bandpass: k * (1.0 - a) * a, lowpass: 1.0 - a * a }
    }

    #[inline]
    fn process(&self, state: &mut Svf, x: f64) -> f64 {
        let [lowpass, _, bandpass] = state.step(x, &self.coeffs);
        self.dry * x + self.bandpass * bandpass + self.lowpass * lowpass
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    const RATE: f64 = 48_000.0;

    /// The gain, dB, the equalizer of `s` gives a sine at `hz`.
    fn gain_db(s: &StripSettings, hz: f64) -> f64 {
        let block = EqBlock::new(s, RATE).expect("a band is on");
        let mut eq = Eq::default();
        let (mut input, mut output) = (0.0, 0.0);
        for i in 0..48_000 {
            let x = (2.0 * PI * hz * f64::from(i) / RATE).sin();
            let (l, r) = eq.process(&block, x, x);
            assert_eq!(l, r, "both sides alike");
            if i >= 24_000 {
                input += x * x;
                output += l * l;
            }
        }
        10.0 * f64::log10(output / input)
    }

    fn assert_near(actual: f64, expected: f64, tolerance: f64, what: &str) {
        assert!((actual - expected).abs() < tolerance, "{what}: {actual} dB for {expected}");
    }

    #[test]
    fn each_band_gives_its_gain_at_its_place_and_leaves_the_rest() {
        for db in [-12.0_f32, -3.0, 6.0, 12.0] {
            let gain = f64::from(db);
            let low = StripSettings { eq_low_db: db, ..StripSettings::default() };
            assert_near(gain_db(&low, 20.0), gain, 0.3, "under the low shelf");
            assert_near(gain_db(&low, LOW_HZ), gain / 2.0, 0.1, "at its corner");
            assert_near(gain_db(&low, 2_000.0), 0.0, 0.1, "over it");
            let mid = StripSettings { eq_mid_db: db, eq_mid_hz: 800.0, ..StripSettings::default() };
            assert_near(gain_db(&mid, 800.0), gain, 0.05, "the bell's top");
            assert_near(gain_db(&mid, 30.0), 0.0, 0.2, "under the bell");
            assert_near(gain_db(&mid, 16_000.0), 0.0, 0.2, "over the bell");
            let high = StripSettings { eq_high_db: db, ..StripSettings::default() };
            assert_near(gain_db(&high, 20_000.0), gain, 0.3, "over the high shelf");
            assert_near(gain_db(&high, HIGH_HZ), gain / 2.0, 0.1, "at its corner");
            assert_near(gain_db(&high, 500.0), 0.0, 0.1, "under it");
        }
    }

    #[test]
    fn the_bands_add_up() {
        let all = StripSettings { eq_low_db: 6.0, eq_mid_db: -6.0, eq_high_db: 4.0, ..StripSettings::default() };
        assert_near(gain_db(&all, 20.0), 6.0, 0.4, "low");
        assert_near(gain_db(&all, 1_000.0), -6.0, 0.4, "mid");
        assert_near(gain_db(&all, 20_000.0), 4.0, 0.4, "high");
    }

    #[test]
    fn a_flat_equalizer_is_skipped_and_a_band_switched_off_forgets_its_sound() {
        assert!(EqBlock::new(&StripSettings::default(), RATE).is_none());
        let block = EqBlock::new(&StripSettings { eq_low_db: 6.0, ..StripSettings::default() }, RATE).unwrap();
        let mut eq = Eq::default();
        eq.process(&block, 1.0, 1.0);
        eq.prepare(Some(&block));
        assert_ne!(eq.process(&block, 0.0, 0.0), (0.0, 0.0), "a band still on keeps ringing");
        eq.prepare(None);
        assert_eq!(eq.process(&block, 0.0, 0.0), (0.0, 0.0));
    }
}
