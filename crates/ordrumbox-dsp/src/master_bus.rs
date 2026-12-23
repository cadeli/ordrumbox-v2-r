//! The master bus: pre-gain, a peak compressor with soft knee and make-up
//! gain, a one-pole low cut and high cut, the master gain, then a soft limit
//! to ±1: untouched under 0.9, rounded above.

use std::f64::consts::PI;

use crate::denormal::FLUSH;
use crate::{db_to_gain, gain_to_db};

/// Level from which the output limit bends toward ±1.
const LIMIT_KNEE: f64 = 0.9;
/// A peak under this is silence to the compressor, which reads it as
/// [`SILENCE_DB`] (the logarithm of 0 is minus infinity).
const SILENCE_PEAK: f64 = 1e-10;
/// The level the compressor gives silence, dB.
const SILENCE_DB: f64 = -100.0;
/// The highest cutoff of the low cut and the high cut, as a share of the
/// sample rate (under Nyquist), and their lowest, Hz.
const CUTOFF_SHARE_MAX: f64 = 0.45;
const CUTOFF_MIN_HZ: f64 = 0.1;

/// `x` unchanged within ±[`LIMIT_KNEE`], then bent smoothly (same slope at
/// the knee) toward ±1, never reached.
#[inline]
fn soft_limit(x: f64) -> f64 {
    let level = x.abs();
    if level <= LIMIT_KNEE {
        return x;
    }
    let room = 1.0 - LIMIT_KNEE;
    (LIMIT_KNEE + room * ((level - LIMIT_KNEE) / room).tanh()).copysign(x)
}

audio_params! {
    /// The master bus parameters, each with its default, which the app applies at start.
    pub struct MasterSettings {
        /// dB.
        threshold = -18.0, -60.0, 0.0;
        ratio = 8.0, 1.0, 20.0;
        /// dB.
        knee = 3.0, 0.0, 40.0;
        /// Seconds.
        attack = 0.002, 0.001, 1.0;
        /// Seconds.
        release = 0.08, 0.01, 1.0;
        /// dB.
        makeup = 8.0, 0.0, 24.0;
        /// Hz.
        lowcut = 35.0, 10.0, 500.0;
        /// Hz.
        hicut = 18_500.0, 1_000.0, 22_000.0;
        /// Linear.
        master = 1.0, 0.0, 2.0;
        /// 1 skips pre-gain, compressor and filters (not the master gain).
        bypass = 0.0, 0.0, 1.0;
        /// dB.
        pre_gain = 0.0, -20.0, 20.0;
    }
}

impl MasterSettings {
    /// Whether the bus skips pre-gain, compressor and filters.
    #[inline]
    #[must_use]
    pub fn is_bypassed(&self) -> bool {
        crate::is_on(self.bypass)
    }
}

/// The state of the master bus. A pair is `[left, right]`.
#[derive(Debug, Clone, Default)]
pub struct MasterBus {
    sample_rate: f64,
    /// The compressor's gain, dB (0 or less).
    envelope_db: f64,
    /// The low cut's last output and last input.
    low_cut_y: [f64; 2],
    low_cut_x: [f64; 2],
    /// The high cut's last output.
    high_cut_y: [f64; 2],
}

/// The compressor's gain reduction in dB (positive) for a level `input_db`:
/// the curve the bus applies and the output panel draws.
#[must_use]
#[inline]
pub fn gain_reduction(input_db: f64, threshold: f64, ratio: f64, knee: f64) -> f64 {
    let over = input_db - threshold;
    if over <= -knee / 2.0 {
        return 0.0;
    }
    if knee > 0.0 && over < knee / 2.0 {
        let d = over + knee / 2.0;
        return (1.0 - 1.0 / ratio) * d * d / (2.0 * knee);
    }
    over * (1.0 - 1.0 / ratio)
}

impl MasterBus {
    /// A silent bus at `sample_rate`.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self { sample_rate: f64::from(sample_rate), ..Self::default() }
    }

    /// Forget the low cut's and the high cut's state, so that a sound cut
    /// dead (a PANIC) leaves no thump behind.
    pub fn clear(&mut self) {
        self.low_cut_x = [0.0; 2];
        self.low_cut_y = [0.0; 2];
        self.high_cut_y = [0.0; 2];
    }

    /// Start again from silence when a sample that is not a finite number got
    /// into the state: it would never leave it. Once per block.
    fn recover(&mut self) {
        let filters = self.low_cut_x.iter().chain(&self.low_cut_y).chain(&self.high_cut_y);
        if !filters.chain([&self.envelope_db]).all(|state| state.is_finite()) {
            self.clear();
            self.envelope_db = 0.0;
        }
    }

    /// Process the stereo bus in place.
    pub fn process(&mut self, settings: &MasterSettings, left: &mut [f32], right: &mut [f32]) {
        self.recover();
        let s = settings.clamped();
        let master = f64::from(s.master);
        let frames = left.iter_mut().zip(right.iter_mut());
        // Bypassed or not, decided once for the block: one loop per case.
        if !s.is_bypassed() {
            let chain = Chain::new(&s, self.sample_rate);
            for (l, r) in frames {
                let (x_l, x_r) = self.chain(&chain, f64::from(*l), f64::from(*r));
                self.output(x_l, x_r, master, l, r);
            }
        } else {
            for (l, r) in frames {
                self.output(f64::from(*l), f64::from(*r), master, l, r);
            }
        }
    }

    /// Pre-gain, compressor, low cut and high cut on one frame.
    #[inline]
    fn chain(&mut self, c: &Chain, x_l: f64, x_r: f64) -> (f64, f64) {
        let mut x = [x_l * c.pre_gain, x_r * c.pre_gain];

        let peak = x[0].abs().max(x[1].abs());
        let peak_db = if peak > SILENCE_PEAK { gain_to_db(peak) } else { SILENCE_DB };
        let target = -gain_reduction(peak_db, c.threshold, c.ratio, c.knee);
        let keep = if target < self.envelope_db { c.attack_keep } else { c.release_keep };
        self.envelope_db = keep * self.envelope_db + (1.0 - keep) * target;
        let gain = db_to_gain(self.envelope_db) * c.makeup;

        for (((x, low_y), low_x), high_y) in
            x.iter_mut().zip(&mut self.low_cut_y).zip(&mut self.low_cut_x).zip(&mut self.high_cut_y)
        {
            *x *= gain;
            *low_y = c.low_cut_a * (*low_y + *x - *low_x);
            *low_x = *x;
            *high_y = c.high_cut_a * *low_y + (1.0 - c.high_cut_a) * *high_y;
        }
        (self.high_cut_y[0], self.high_cut_y[1])
    }

    /// The end of every frame, bypassed or not: denormals flushed, the
    /// master gain, the soft limit.
    #[inline]
    fn output(&mut self, mut x_l: f64, mut x_r: f64, master: f64, l: &mut f32, r: &mut f32) {
        if x_l.abs() < FLUSH {
            x_l = 0.0;
            self.low_cut_y[0] = 0.0;
            self.high_cut_y[0] = 0.0;
        }
        if x_r.abs() < FLUSH {
            x_r = 0.0;
            self.low_cut_y[1] = 0.0;
            self.high_cut_y[1] = 0.0;
        }
        *l = soft_limit(x_l * master) as f32;
        *r = soft_limit(x_r * master) as f32;
    }
}

/// What the bus works out once per block for its chain (all but the master
/// gain and the limit), so that the sample loop only reads it.
#[derive(Debug, Clone, Copy)]
struct Chain {
    threshold: f64,
    ratio: f64,
    knee: f64,
    makeup: f64,
    pre_gain: f64,
    /// The one-pole coefficients of the low cut and the high cut.
    low_cut_a: f64,
    high_cut_a: f64,
    /// The share of the compressor's gain kept each sample, falling
    /// (attack) and rising (release).
    attack_keep: f64,
    release_keep: f64,
}

impl Chain {
    /// The chain of `s`, already [`MasterSettings::clamped`], at
    /// `sample_rate`.
    fn new(s: &MasterSettings, sample_rate: f64) -> Self {
        let period = 1.0 / sample_rate;
        let time_constant =
            |hz: f32| 1.0 / (2.0 * PI * f64::from(hz).clamp(CUTOFF_MIN_HZ, sample_rate * CUTOFF_SHARE_MAX));
        let (low_cut_rc, high_cut_rc) = (time_constant(s.lowcut), time_constant(s.hicut));
        Self {
            threshold: f64::from(s.threshold),
            ratio: f64::from(s.ratio),
            knee: f64::from(s.knee),
            makeup: db_to_gain(f64::from(s.makeup)),
            pre_gain: db_to_gain(f64::from(s.pre_gain)),
            low_cut_a: low_cut_rc / (low_cut_rc + period),
            high_cut_a: period / (high_cut_rc + period),
            attack_keep: crate::pole_keep(f64::from(s.attack), sample_rate),
            release_keep: crate::pole_keep(f64::from(s.release), sample_rate),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knee_curve() {
        assert_eq!(gain_reduction(-30.0, -18.0, 8.0, 3.0), 0.0);
        assert!((gain_reduction(-6.0, -18.0, 8.0, 3.0) - 12.0 * 7.0 / 8.0).abs() < 1e-12);
        // Middle of the knee: (1 - 1/R) * (W/2)^2 / (2W).
        assert!((gain_reduction(-18.0, -18.0, 2.0, 4.0) - 0.5 * 4.0 / 8.0).abs() < 1e-12);
    }

    #[test]
    fn loud_input_is_held_under_one() {
        let mut bus = MasterBus::new(48_000.0);
        let mut l: Vec<f32> = (0..4800).map(|i| if i % 2 == 0 { 3.0 } else { -3.0 }).collect();
        let mut r = l.clone();
        bus.process(&MasterSettings::default(), &mut l, &mut r);
        assert!(l.iter().all(|s| s.abs() <= 1.0));
    }

    #[test]
    fn the_limit_bends_only_above_its_knee() {
        assert_eq!(soft_limit(0.5), 0.5);
        assert_eq!(soft_limit(-0.9), -0.9);
        assert!((0.99..1.0).contains(&soft_limit(1.5)));
        assert!((-1.0..-0.99).contains(&soft_limit(-3.0)));
        // Continuous slope at the knee: no edge.
        let slope = (soft_limit(0.9 + 1e-6) - 0.9) / 1e-6;
        assert!((slope - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_sample_not_finite_is_forgotten_by_the_next_block() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut bus = MasterBus::new(48_000.0);
            let mut play = |first: f32| {
                let mut l: Vec<f32> = (0..4800).map(|i| if i % 48 < 24 { 0.2 } else { -0.2 }).collect();
                l[0] = first;
                let mut r = l.clone();
                bus.process(&MasterSettings::default(), &mut l, &mut r);
                l
            };
            play(bad);
            let after = play(0.2);
            assert!(after.iter().all(|s| s.is_finite()) && after[4000..].iter().any(|s| s.abs() > 0.1), "{bad}");
        }
    }

    #[test]
    fn bypass_keeps_only_master_gain() {
        let mut bus = MasterBus::new(48_000.0);
        let (mut l, mut r) = (vec![0.4; 8], vec![-0.4; 8]);
        bus.process(&MasterSettings { bypass: 1.0, master: 0.5, ..MasterSettings::default() }, &mut l, &mut r);
        assert_eq!((l[7], r[7]), (0.2, -0.2));
    }
}
