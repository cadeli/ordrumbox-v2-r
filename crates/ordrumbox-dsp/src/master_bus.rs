//! The master bus: pre-gain, a peak compressor with soft knee and make-up
//! gain, for the whole mix or band by band ([`bands`]), a one-pole low cut, the colour ([`color`]), the master
//! gain, then a limiter that holds the peaks under a ceiling ([`limiter`]),
//! which makes the bus late by [`MasterBus::latency_frames`]. Each stage but
//! the master gain has a switch, a value from 0 (off) to 1 that says how much
//! of the stage is heard: gliding, it turns the stage on and off without a click.

use std::f64::consts::PI;

use crate::compressor::Compressor;
use crate::db_to_gain;
use crate::denormal::FLUSH;

use bands::{Bands, BandsBlock};
use color::{Color, ColorBlock};
use limiter::{Limiter, Limits};

mod bands;
mod color;
mod limiter;

audio_params! {
    /// The master bus parameters, each with its default, which the app applies at start.
    pub struct MasterSettings {
        /// dB.
        threshold = -24.0, -60.0, 0.0;
        ratio = 3.0, 1.0, 20.0;
        /// dB.
        knee = 12.0, 0.0, 40.0;
        /// Seconds.
        attack = 0.02, 0.001, 1.0;
        /// Seconds.
        release = 0.2, 0.01, 1.0;
        /// dB.
        makeup = 12.0, 0.0, 24.0;
        /// From one gain for the whole mix (0) to a gain for each of three bands (1).
        multiband = 0.0, 0.0, 1.0;
        /// Hz.
        lowcut = 20.0, 10.0, 500.0;
        /// 1 plays the low cut, 0 leaves it out.
        lowcut_on = 1.0, 0.0, 1.0;
        /// Amount of the tape saturation; 0 skips it.
        saturation = 0.5, 0.0, 1.0;
        /// 1 plays the tape saturation, 0 leaves it out.
        saturation_on = 1.0, 0.0, 1.0;
        /// Amount of the lift of the mids and the highs; 0 skips it.
        presence = 0.4, 0.0, 1.0;
        /// 1 plays the presence, 0 leaves it out.
        presence_on = 1.0, 0.0, 1.0;
        /// Level the limiter holds the peaks under, dBFS.
        ceiling = -1.0, -12.0, 0.0;
        /// 1 holds the peaks under the ceiling; 0 clips them at full scale.
        limiter_on = 1.0, 0.0, 1.0;
        /// Linear.
        master = 1.0, 0.0, 2.0;
        /// 1 leaves out the compressor, its pre-gain and its make-up gain.
        bypass = 0.0, 0.0, 1.0;
        /// dB.
        pre_gain = 0.0, -20.0, 20.0;
    }
}

/// The state of the master bus. A pair is `[left, right]`.
#[derive(Debug, Clone)]
pub struct MasterBus {
    sample_rate: f64,
    /// The compressor's gain, dB (0 or less).
    envelope_db: f64,
    bands: Bands,
    /// The low cut's last output and last input.
    low_cut_y: [f64; 2],
    low_cut_x: [f64; 2],
    color: Color,
    limiter: Limiter,
}

impl MasterBus {
    /// A silent bus at `sample_rate` (allocates what the limiter holds).
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = f64::from(sample_rate);
        Self {
            sample_rate,
            envelope_db: 0.0,
            bands: Bands::default(),
            low_cut_y: [0.0; 2],
            low_cut_x: [0.0; 2],
            color: Color::default(),
            limiter: Limiter::new(sample_rate),
        }
    }

    /// Frames the sound leaves the bus late by, whatever its settings.
    #[must_use]
    pub fn latency_frames(&self) -> usize {
        self.limiter.latency_frames()
    }

    /// Forget the sound its filters, its colour and its limiter hold, so
    /// that a sound cut dead (a PANIC) leaves no thump behind.
    pub fn clear(&mut self) {
        self.bands = Bands::default();
        self.color = Color::default();
        self.limiter.clear();
        self.low_cut_x = [0.0; 2];
        self.low_cut_y = [0.0; 2];
    }

    /// Start again from silence when a sample that is not a finite number got
    /// into the state: it would never leave it. Once per block.
    fn recover(&mut self) {
        let filters = self.low_cut_x.iter().chain(&self.low_cut_y);
        if !self.bands.is_finite() || !filters.chain([&self.envelope_db]).all(|state| state.is_finite()) {
            self.clear();
            self.envelope_db = 0.0;
        }
    }

    /// Process the stereo bus in place.
    pub fn process(&mut self, settings: &MasterSettings, left: &mut [f32], right: &mut [f32]) {
        self.recover();
        let s = settings.clamped();
        let (chain, limits) = (Chain::new(&s, self.sample_rate), Limits::new(&s));
        self.color.prepare(&chain.color);
        let master = f64::from(s.master);
        // In bands or not, decided once for the block: one loop per case.
        if self.bands.prepare(&chain.bands) {
            self.render::<true>(&chain, &limits, master, left, right);
        } else {
            self.render::<false>(&chain, &limits, master, left, right);
        }
    }

    /// Every frame of a block, `IN_BANDS` when the compressor's bands play.
    fn render<const IN_BANDS: bool>(
        &mut self,
        chain: &Chain,
        limits: &Limits,
        master: f64,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let x = self.compress::<IN_BANDS>(chain, [f64::from(*l), f64::from(*r)]);
            let x = self.cut_and_color(chain, x);
            [*l, *r] = self.output(x, master, limits);
        }
    }

    /// Pre-gain and compressor on one frame, as much as its switch says. Left
    /// out, it goes on following the sound, so that it is ready to be turned on.
    #[inline]
    fn compress<const IN_BANDS: bool>(&mut self, c: &Chain, x: [f64; 2]) -> [f64; 2] {
        let peak = x[0].abs().max(x[1].abs()) * c.pre_gain;
        let whole_db = c.compressor.follow(&mut self.envelope_db, peak);
        let compressed = db_to_gain(whole_db) * c.makeup * c.pre_gain;
        let gain = 1.0 + c.compressor_share * (compressed - 1.0);
        let whole = x.map(|side| side * gain);
        if !IN_BANDS {
            return whole;
        }
        let (banded, share) = self.bands.process(&c.bands, x.map(|side| side * c.pre_gain), whole_db);
        std::array::from_fn(|side| {
            let banded = x[side] + c.compressor_share * (banded[side] * c.makeup - x[side]);
            whole[side] + share * (banded - whole[side])
        })
    }

    /// Low cut and colour on one frame, each as much as its switch says.
    #[inline]
    fn cut_and_color(&mut self, c: &Chain, mut x: [f64; 2]) -> [f64; 2] {
        for ((x, low_y), low_x) in x.iter_mut().zip(&mut self.low_cut_y).zip(&mut self.low_cut_x) {
            *low_y = c.low_cut_a * (*low_y + *x - *low_x);
            *low_x = *x;
            *x += c.low_cut_share * (*low_y - *x);
        }
        self.color.process(&c.color, x)
    }

    /// The end of every frame: denormals flushed, the master gain, the limiter.
    #[inline]
    fn output(&mut self, mut x: [f64; 2], master: f64, limits: &Limits) -> [f32; 2] {
        for (x, low_y) in x.iter_mut().zip(&mut self.low_cut_y) {
            if x.abs() < FLUSH {
                *x = 0.0;
                *low_y = 0.0;
            } else if !x.is_finite() {
                // Held by the limiter, it would spread to the frames around.
                *x = 0.0;
            }
            *x *= master;
        }
        self.limiter.process(x, limits).map(|side| side as f32)
    }
}

/// What the bus works out once per block for its chain (all but the master
/// gain and the limiter), so that the sample loop only reads it.
#[derive(Debug, Clone, Copy)]
struct Chain {
    compressor: Compressor,
    bands: BandsBlock,
    makeup: f64,
    pre_gain: f64,
    /// How much of the compressor and of the low cut is heard, 0 to 1.
    compressor_share: f64,
    low_cut_share: f64,
    /// The one-pole coefficient of the low cut.
    low_cut_a: f64,
    color: ColorBlock,
}

impl Chain {
    /// The chain of `s`, already [`MasterSettings::clamped`], at
    /// `sample_rate`.
    fn new(s: &MasterSettings, sample_rate: f64) -> Self {
        let period = 1.0 / sample_rate;
        let low_cut_rc = 1.0 / (2.0 * PI * f64::from(s.lowcut));
        Self {
            compressor: Compressor::new(
                (f64::from(s.threshold), f64::from(s.ratio), f64::from(s.knee)),
                (f64::from(s.attack), f64::from(s.release)),
                sample_rate,
            ),
            bands: BandsBlock::new(s, sample_rate),
            makeup: db_to_gain(f64::from(s.makeup)),
            pre_gain: db_to_gain(f64::from(s.pre_gain)),
            compressor_share: 1.0 - f64::from(s.bypass),
            low_cut_share: f64::from(s.lowcut_on),
            low_cut_a: low_cut_rc / (low_cut_rc + period),
            color: ColorBlock::new(s, sample_rate),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every stage left out: the master gain and the limiter's way through alone.
    const STAGES_OFF: MasterSettings = MasterSettings {
        bypass: 1.0,
        lowcut_on: 0.0,
        saturation_on: 0.0,
        presence_on: 0.0,
        limiter_on: 0.0,
        master: 1.0,
        ..MasterSettings::MAX
    };

    #[test]
    fn loud_input_is_held_under_one() {
        let mut bus = MasterBus::new(48_000.0);
        let mut l: Vec<f32> = (0..4800).map(|i| if i % 2 == 0 { 3.0 } else { -3.0 }).collect();
        let mut r = l.clone();
        bus.process(&MasterSettings::default(), &mut l, &mut r);
        assert!(l.iter().all(|s| s.abs() <= 1.0));
    }

    #[test]
    fn a_loud_mix_stays_under_the_ceiling_and_clips_at_full_scale_without_the_limiter() {
        for (limiter_on, highest) in [(1.0, 0.501), (0.0, 1.0)] {
            let settings = MasterSettings { limiter_on, ceiling: -6.0, ..STAGES_OFF };
            let mut bus = MasterBus::new(48_000.0);
            let mut l: Vec<f32> = (0..9_600).map(|i| 4.0 * (i as f32 * 0.02).sin()).collect();
            let mut r = l.clone();
            bus.process(&settings, &mut l, &mut r);
            let peak = l.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            assert!((peak - highest).abs() < 0.01, "limiter {limiter_on}: {peak}");
        }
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

    /// The bus over a low, a mid and a high sine, `settings` set.
    fn played(settings: &MasterSettings) -> Vec<f32> {
        let mut bus = MasterBus::new(48_000.0);
        let mut l: Vec<f32> =
            (0..4_800).map(|i| [0.003, 0.2, 2.0].map(|step| 0.2 * (i as f32 * step).sin()).iter().sum()).collect();
        let mut r = l.clone();
        bus.process(settings, &mut l, &mut r);
        l
    }

    #[test]
    fn in_bands_a_kick_leaves_the_highs_alone() {
        // A soft high sine, a loud low one under its second half.
        let ducked_by = |multiband: f32| {
            let settings = MasterSettings { multiband, bypass: 0.0, makeup: 0.0, ..STAGES_OFF };
            let settings = MasterSettings { threshold: -24.0, ratio: 3.0, knee: 12.0, pre_gain: 0.0, ..settings };
            let settings = MasterSettings { attack: 0.02, release: 0.2, ..settings };
            let mut bus = MasterBus::new(48_000.0);
            let high = |i: usize| 0.02 * (i as f32 * 1.0).sin();
            let low = |i: usize| if i < 24_000 { 0.0 } else { 0.8 * (i as f32 * 0.0065).sin() };
            let mut l: Vec<f32> = (0..48_000).map(|i| high(i) + low(i)).collect();
            let mut r = l.clone();
            bus.process(&settings, &mut l, &mut r);
            // The differences of neighbours keep the highs and leave the lows out.
            let level = |part: &[f32]| part.windows(2).map(|w| f64::from(w[1] - w[0]).powi(2)).sum::<f64>();
            crate::gain_to_db(level(&l[12_000..24_000]) / level(&l[36_000..48_000])) / 2.0
        };
        let (whole, bands) = (ducked_by(0.0), ducked_by(1.0));
        assert!(whole > 8.0 && bands < 1.0, "the highs go down by {whole} dB, in bands by {bands}");
    }

    #[test]
    fn every_stage_off_leaves_the_sound_as_it_is_and_each_one_on_changes_it() {
        let mut bus = MasterBus::new(48_000.0);
        let (mut l, mut r) = (vec![0.4; 200], vec![-0.4; 200]);
        bus.process(&MasterSettings { master: 0.5, ..STAGES_OFF }, &mut l, &mut r);
        let late = bus.latency_frames();
        assert_eq!((l[late - 1], l[late], r[late]), (0.0, 0.2, -0.2), "late by the limiter's latency");

        type TurnOn = fn(&mut MasterSettings);
        let on: [(&str, TurnOn); 5] = [
            ("compressor", |s| s.bypass = 0.0),
            ("low cut", |s| s.lowcut_on = 1.0),
            ("saturation", |s| s.saturation_on = 1.0),
            ("presence", |s| s.presence_on = 1.0),
            ("limiter", |s| (s.limiter_on, s.ceiling) = (1.0, -12.0)),
        ];
        let off = played(&STAGES_OFF);
        for (name, turn_on) in on {
            let mut settings = STAGES_OFF;
            turn_on(&mut settings);
            assert_ne!(played(&settings), off, "{name}");
        }
    }
}
