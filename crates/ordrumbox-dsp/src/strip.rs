//! A track's channel strip: a stereo TPT state-variable filter (12 dB/oct,
//! or two in series for 24 dB/oct), a three-band equalizer, a compressor, saturation, a bitcrusher,
//! a hard clipper, a Freeverb reverb (with a pre-delay, a spring's
//! dispersion and a gate), a delay (tape wow, ping-pong), then volume and
//! compensated equal-power pan.
//!
//! The settings added since the first version default to what it did, so
//! the fixtures play them unset. The reverb's tunings follow the sample rate
//! (Freeverb's lengths are given at 44.1 kHz), and the `tape` saturation is
//! asymmetric.
//!
//! The reverb and delay memories are allocated by [`Strip::new`];
//! [`Strip::process`] never allocates.

use crate::denormal::flush;
use crate::svf::Svf;

use blocks::{ClipBlock, CompressorBlock, CrushBlock, DelayBlock, Ducker, FilterBlock, PanBlock, ReverbBlock};
use eq::{Eq, EqBlock};
use lines::{Allpass, Comb, DelayLine, Dispersion};
use saturation::{SaturationBlock, SaturationState};
use stages::mix_out;

mod blocks;
mod curves;
pub(crate) mod eq;
mod lines;
mod rest;
pub(crate) mod saturation;
mod stages;

pub use blocks::DelayMode;
pub use curves::Saturation;

/// The lengths of Freeverb's eight comb filters, frames at
/// [`TUNING_RATE`], left then right (the right a little longer, for width).
const COMB_TUNINGS: [[usize; 8]; 2] =
    [[1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617], [1139, 1211, 1300, 1379, 1445, 1514, 1580, 1640]];
/// The lengths of Freeverb's four allpass filters, frames at
/// [`TUNING_RATE`], left then right.
const ALLPASS_TUNINGS: [[usize; 4]; 2] = [[556, 441, 341, 225], [579, 464, 364, 248]];
/// Rate the Freeverb tunings are given at.
const TUNING_RATE: f64 = 44_100.0;
/// Longest reverb pre-delay, seconds.
const PREDELAY_SECONDS: f64 = 0.1;
/// First-order allpasses in series that spread a spring's input in time.
const DISPERSION_STAGES: usize = 8;
/// Input level (|left| + |right|) that opens the reverb gate.
const GATE_KEY: f64 = 0.05;
/// Time constants of the reverb gate, seconds: opening, closing.
const GATE_OPEN_SECONDS: f64 = 0.001;
const GATE_CLOSE_SECONDS: f64 = 0.01;
/// Rate of the tape delay's wow, Hz.
const WOW_HZ: f64 = 0.6;
/// Bit depth of the bitcrusher at the smallest amount, and at full amount.
const CRUSH_BITS_MAX: f64 = 16.0;
const CRUSH_BITS_MIN: f64 = 4.0;
/// Rate the bitcrusher holds samples at, at the smallest amount, Hz; full
/// amount lowers it by [`CRUSH_OCTAVES`] (to about 1.4 kHz).
const CRUSH_RATE_HZ: f64 = 44_100.0;
const CRUSH_OCTAVES: f64 = 5.0;
/// Gain the hard clipper drives into its ceiling at full amount, dB.
const CLIP_DRIVE_DB: f64 = 18.0;
/// The hard clipper's ceiling: −3 dBFS, the peak of a kit sample, so the
/// clipper adds density, not peak level.
const CLIP_CEILING: f64 = crate::PEAK_GAIN;
/// Longest delay the line holds, seconds: the `delay_*_seconds` range and a
/// tenth of a second more (`as` widens an `f32`: exact).
const DELAY_SECONDS: f64 = StripSettings::MAX.delay_left_seconds as f64 + 0.1;
/// The delay line is sized for 2.1 s at 48 kHz at least, whatever the rate.
const DELAY_MIN_RATE: f64 = 48_000.0;

audio_params! {
    /// The strip processor's parameters.
    pub struct StripSettings {
        /// 0 skips the filter (the `allpass` filter type), 1 filters.
        filter_on = 1.0, 0.0, 1.0;
        /// Filter cutoff, Hz.
        cutoff = crate::MAX_FILTER_FREQ as f32, crate::MIN_FILTER_FREQ as f32, crate::MAX_FILTER_FREQ as f32;
        q = crate::MIN_FILTER_Q as f32, crate::MIN_FILTER_Q as f32, crate::MAX_FILTER_Q as f32;
        /// The code of a [`crate::slope::FilterMode`].
        filter_mode = 0.0, 0.0, 3.0;
        /// dB per octave: 12 (one stage) or 24 (two stages).
        filter_slope = 12.0, 12.0, 24.0;
        /// Equalizer, after the filter: the gains of its low shelf, of its
        /// bell (at `eq_mid_hz`) and of its high shelf, dB; 0 skips a band.
        eq_low_db = 0.0, -12.0, 12.0;
        eq_mid_db = 0.0, -12.0, 12.0;
        eq_mid_hz = 1_000.0, 200.0, 5_000.0;
        eq_high_db = 0.0, -12.0, 12.0;
        /// Compressor, after the equalizer: its dry/wet (parallel compression),
        /// 0 skips it.
        comp_mix = 0.0, 0.0, 1.0;
        /// Level, dBFS, above which the compressor lowers the gain.
        comp_threshold_db = 0.0, -60.0, 0.0;
        /// dB in for one dB out above the threshold.
        comp_ratio = 4.0, 1.0, 20.0;
        /// Seconds the gain reduction takes to set in, and to let go.
        comp_attack_seconds = 0.01, 0.0001, 0.2;
        comp_release_seconds = 0.1, 0.01, 2.0;
        /// The code of a [`Saturation`].
        saturation_type = 0.0, 0.0, 4.0;
        saturation_drive = 1.0, 1.0, 7.0;
        /// Linear gain that makes up for the drive; the user's gain is `saturation_output_db`.
        saturation_makeup = 1.0, 0.0, 1.0;
        /// 1 turns the saturation on, 0 skips it.
        saturation_on = 0.0, 0.0, 1.0;
        /// How far off centre the curve is driven: its even harmonics.
        saturation_bias = 0.0, 0.0, 1.0;
        /// Tilt of the driven sound: darker under 0, brighter over.
        saturation_tone = 0.0, -1.0, 1.0;
        /// Hz under which the sound stays clean; at its lowest, all is driven.
        saturation_split_hz = 20.0, 20.0, 1_000.0;
        /// Dry/wet of the saturation, over `saturation_on`.
        saturation_blend = 1.0, 0.0, 1.0;
        /// Gain after the blend, over `saturation_makeup`, dB.
        saturation_output_db = 0.0, -12.0, 12.0;
        /// Bitcrusher amount: 0 off; up to 1, fewer bits (16 to 4) and a
        /// lower rate (44.1 kHz to about 1.4 kHz).
        crush = 0.0, 0.0, 1.0;
        /// Hard clipper amount: 0 off; up to 1, a drive of up to
        /// [`CLIP_DRIVE_DB`] into a ceiling of −3 dBFS, anti-aliased.
        clip = 0.0, 0.0, 1.0;
        reverb_room = 0.5, 0.0, 1.0;
        reverb_damping = 0.5, 0.0, 1.0;
        reverb_width = 1.0, 0.0, 1.0;
        /// 0 skips the reverb (the `none` reverb type), 1 lets `reverb_mix` through.
        reverb_on = 1.0, 0.0, 1.0;
        reverb_mix = 0.0, 0.0, 1.0;
        /// Seconds before the reverb's input enters it.
        reverb_predelay_seconds = 0.0, 0.0, 0.1;
        /// Spread of a spring (allpass coefficient), 0 none.
        reverb_dispersion = 0.0, 0.0, 0.9;
        /// Seconds the reverb stays open after its input falls under the
        /// gate's key, then it closes (gated reverb); 0 no gate.
        reverb_gate_seconds = 0.0, 0.0, 1.0;
        /// Delay times, seconds.
        delay_left_seconds = 0.25, 0.0, 2.0;
        delay_right_seconds = 0.25, 0.0, 2.0;
        delay_feedback = 0.4, 0.0, 0.99;
        /// 0 skips the delay (the `none` delay type), 1 lets `delay_mix` through.
        delay_on = 1.0, 0.0, 1.0;
        delay_mix = 0.0, 0.0, 1.0;
        /// The code of a [`DelayMode`].
        delay_mode = 1.0, 0.0, 2.0;
        /// Coefficient of the one-pole lowpass in the feedback: lower is darker.
        delay_tone = 0.5, 0.05, 1.0;
        /// Depth of the tape wow, seconds of delay time.
        delay_wow_seconds = 0.0, 0.0, 0.005;
        /// 1 feeds the mono sum into the left line only (a ping-pong starts
        /// on the left), 0 each side into its line.
        delay_mono_in = 0.0, 0.0, 1.0;
        /// Sidechain ducking: the share of the gain a key at full level
        /// takes off, 0 none (it needs a key, see [`Strip::process`]).
        duck_amount = 0.0, 0.0, 1.0;
        /// Seconds the gain takes to come back once the key falls.
        duck_release_seconds = 0.15, 0.01, 2.0;
        /// Level of the strip's own signal in its output: 0 for a return,
        /// which plays only its reverb and delay.
        dry = 1.0, 0.0, 1.0;
        volume = 1.0, 0.0, 2.0;
        pan = 0.0, -1.0, 1.0;
        /// Sends of the strip's output (after volume and pan) to the shared
        /// echo and reverb returns. The strip does not read them: the engine
        /// feeds the returns with them ([`crate::returns`]).
        echo_send = 0.0, 0.0, 1.0;
        reverb_send = 0.0, 0.0, 1.0;
    }
}

/// State of one strip. A pair is `[left, right]`.
#[derive(Debug, Clone)]
pub struct Strip {
    sample_rate: f64,
    /// Filter stages, [left, right]: the first, then the second
    /// (24 dB/oct only).
    filter: [Svf; 2],
    filter_steep: [Svf; 2],
    eq: Eq,
    saturation: SaturationState,
    combs: [[Comb; COMB_TUNINGS[0].len()]; 2],
    allpasses: [[Allpass; ALLPASS_TUNINGS[0].len()]; 2],
    predelay: DelayLine,
    /// Whether the reverb holds a sound: it ran since it was last cleared.
    has_reverb_tail: bool,
    dispersion: [Dispersion; DISPERSION_STAGES],
    /// Frames the gate stays open, and its gain.
    gate_hold_frames: f64,
    gate_gain: f64,
    delay: [DelayLine; 2],
    /// The one-pole lowpass of each delay line's feedback.
    delay_filter: [f64; 2],
    /// Phase of the wow, cycles.
    wow_phase: f64,
    /// Phase of the bitcrusher's sample and hold, samples (a new one at 1),
    /// and the samples held, left and right.
    crush_phase: f64,
    crush_hold: [f64; 2],
    /// The hard clipper's previous input, left and right, over its ceiling.
    clip_prev: [f64; 2],
    /// The compressor's gain reduction, dB (0 or less).
    comp_reduction_db: f64,
    /// The sidechain ducking's envelope of the key, linear.
    duck_envelope: f64,
}

impl Strip {
    /// A silent strip at `sample_rate` (allocates its reverb and delay memories).
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = f64::from(sample_rate);
        let delay_len = whole_frames((DELAY_SECONDS * sample_rate.max(DELAY_MIN_RATE)).ceil());
        // The same reverb times at any rate.
        let tuned = |len: usize| whole_frames((len as f64 * sample_rate / TUNING_RATE).round()).max(1);
        Self {
            sample_rate,
            filter: [Svf::default(); 2],
            filter_steep: [Svf::default(); 2],
            eq: Eq::default(),
            saturation: SaturationState::default(),
            combs: COMB_TUNINGS.map(|side| side.map(|len| Comb::new(tuned(len)))),
            allpasses: ALLPASS_TUNINGS.map(|side| side.map(|len| Allpass::new(tuned(len)))),
            predelay: DelayLine::new(whole_frames((PREDELAY_SECONDS * sample_rate).ceil()) + 2),
            has_reverb_tail: false,
            dispersion: [Dispersion::default(); DISPERSION_STAGES],
            gate_hold_frames: 0.0,
            gate_gain: 0.0,
            delay: [DelayLine::new(delay_len), DelayLine::new(delay_len)],
            delay_filter: [0.0; 2],
            wow_phase: 0.0,
            crush_phase: 1.0,
            crush_hold: [0.0; 2],
            clip_prev: [0.0; 2],
            comp_reduction_db: 0.0,
            duck_envelope: 0.0,
        }
    }

    /// Process `in_l`/`in_r` with `settings` and ADD the result to
    /// `out_l`/`out_r` (all four the same length).
    ///
    /// `key` is a sidechain: the level, per frame, of another track. When it
    /// is given (and as long as the input), the compressor reads it instead of
    /// the strip's own signal, and `duck_amount` lowers the gain by it.
    pub fn process(
        &mut self,
        settings: &StripSettings,
        key: Option<&[f32]>,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        match key.and_then(|key| key.get(..in_l.len())) {
            Some(key) => self.run::<true>(settings, key, in_l, in_r, out_l, out_r),
            None => self.run::<false>(settings, &[], in_l, in_r, out_l, out_r),
        }
    }

    /// [`Self::process`], with the key's case chosen once for the block.
    fn run<const KEYED: bool>(
        &mut self,
        settings: &StripSettings,
        key: &[f32],
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        self.recover();
        let s = settings.clamped();
        let sr = self.sample_rate;
        let filter = FilterBlock::new(&s, sr);
        let eq = EqBlock::new(&s, sr);
        let saturation = SaturationBlock::new(&s, sr);
        let crush = CrushBlock::new(&s, sr);
        let clip = ClipBlock::new(&s);
        let reverb = ReverbBlock::new(&s, sr);
        let delay = DelayBlock::new(&s, sr);
        let pan = PanBlock::new(f64::from(s.pan));
        let volume = f64::from(s.volume);
        let dry_level = f64::from(s.dry);
        let comp = CompressorBlock::new(&s, sr);
        let duck = if KEYED { Ducker::new(&s, sr) } else { None };

        self.rest_filter(&filter);
        self.rest_shaping(comp.is_some(), crush.is_some(), clip.is_some());
        self.rest_reverb(reverb.is_some());
        if duck.is_none() {
            self.duck_envelope = 0.0;
        }
        self.eq.prepare(eq.as_ref());
        self.saturation.prepare(saturation.as_ref());

        let inputs = in_l.iter().zip(in_r);
        let outputs = out_l.iter_mut().zip(out_r.iter_mut());
        for (frame, ((&x_l, &x_r), (o_l, o_r))) in inputs.zip(outputs).enumerate() {
            let (mut dry_l, mut dry_r) = self.filter_stage(&filter, f64::from(x_l), f64::from(x_r));
            if let Some(eq) = &eq {
                (dry_l, dry_r) = self.eq.process(eq, dry_l, dry_r);
            }

            if let Some(comp) = &comp {
                let peak = if KEYED { f64::from(key[frame]) } else { dry_l.abs().max(dry_r.abs()) };
                (dry_l, dry_r) = comp.process(&mut self.comp_reduction_db, peak, dry_l, dry_r);
            }

            let (mut sat_l, mut sat_r) =
                saturation.as_ref().map_or((dry_l, dry_r), |block| self.saturation.process(block, dry_l, dry_r));
            if let Some(crush) = &crush {
                (sat_l, sat_r) = self.crush_stage(crush, sat_l, sat_r);
            }
            if let Some(clip) = &clip {
                (sat_l, sat_r) = self.clip_stage(clip, sat_l, sat_r);
            }

            let rev = reverb.as_ref().map_or((0.0, 0.0), |reverb| self.reverb_stage(reverb, sat_l, sat_r));
            let wet = self.delay_stage(&delay, sat_l, sat_r);

            let duck_gain = duck.map_or(1.0, |duck| duck.gain(&mut self.duck_envelope, f64::from(key[frame])));
            let (left, right) = mix_out(&pan, volume * duck_gain, (sat_l * dry_level, sat_r * dry_level), rev, wet);
            *o_l += left;
            *o_r += right;
        }
    }
}

/// A number of frames, already rounded, as a length: `as` saturates a
/// negative or NaN value to 0, which `new` never gives (a rate and the
/// tunings are positive).
fn whole_frames(frames: f64) -> usize {
    frames as usize
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::blocks::COMP_MAKEUP_SHARE;
    use super::*;

    /// The sample rate of the tests.
    const RATE: f32 = 48_000.0;

    #[test]
    fn a_sample_not_finite_leaves_the_echo_the_reverb_and_the_dynamics() {
        let on = StripSettings {
            comp_mix: 1.0,
            comp_threshold_db: -30.0,
            duck_amount: 0.5,
            reverb_mix: 0.5,
            reverb_dispersion: 0.5,
            delay_left_seconds: 0.01,
            delay_right_seconds: 0.01,
            delay_mix: 0.5,
            delay_feedback: 0.9,
            filter_on: 0.0,
            ..StripSettings::default()
        };
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut strip = Strip::new(RATE);
            let mut play = |first: f32| {
                let mut input = vec![0.2; 256];
                input[0] = first;
                let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
                strip.process(&on, Some(&input), &input, &input, &mut l, &mut r);
                l
            };
            play(bad);
            // Long enough for the sample to come out of every line.
            for _ in 0..40 {
                play(0.2);
            }
            let after = play(0.2);
            assert!(after.iter().all(|s| s.is_finite()) && after.iter().any(|s| s.abs() > 0.01), "{bad}");
        }
    }

    /// The energy of `s`, the sum of its squares.
    fn energy(s: &[f32]) -> f64 {
        s.iter().map(|x| f64::from(*x).powi(2)).sum()
    }

    fn run(settings: &StripSettings, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let mut strip = Strip::new(RATE);
        let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
        strip.process(settings, None, input, input, &mut l, &mut r);
        (l, r)
    }

    #[test]
    fn defaults_pass_the_signal_through() {
        let input: Vec<f32> = (0..256).map(|i| if i % 50 == 0 { 0.5 } else { 0.0 }).collect();
        let (l, r) = run(&StripSettings::default(), &input);
        assert_eq!(l, r);
        // 20 kHz lowpass at 48 kHz: the energy stays.
        assert!((energy(&l) / energy(&input) - 1.0).abs() < 0.2);
    }

    /// Gain in dB of the strip on a sine of `freq` Hz, measured once settled.
    fn gain_db(settings: &StripSettings, freq: f64) -> f64 {
        let input: Vec<f32> = (0..24_000).map(|i| (TAU * freq * f64::from(i) / f64::from(RATE)).sin() as f32).collect();
        let (l, _) = run(settings, &input);
        crate::gain_to_db((energy(&l[12_000..]) / energy(&input[12_000..])).sqrt())
    }

    #[test]
    fn slopes_of_12_and_24_db() {
        for (mode, (near, far)) in [(0.0, (2_000.0, 4_000.0)), (1.0, (500.0, 250.0))] {
            let one = StripSettings { cutoff: 1_000.0, filter_mode: mode, ..StripSettings::default() };
            let two = StripSettings { filter_slope: 24.0, ..one };
            for (settings, slope) in [(one, 12.0), (two, 24.0)] {
                assert!((gain_db(&settings, 1_000.0) + 3.0).abs() < 0.3, "mode {mode}: -3 dB at the cutoff");
                let octave = gain_db(&settings, near) - gain_db(&settings, far);
                assert!((octave - slope).abs() < 1.5, "mode {mode}, {slope} dB/oct: {octave}");
            }
        }
    }

    #[test]
    fn resonance_peaks_as_high_at_24_db() {
        let one = StripSettings { cutoff: 1_000.0, q: 4.0, ..StripSettings::default() };
        let two = StripSettings { filter_slope: 24.0, ..one };
        assert!((gain_db(&one, 1_000.0) - gain_db(&two, 1_000.0)).abs() < 0.5);
        let bandpass = StripSettings { filter_mode: 2.0, ..two };
        assert!((gain_db(&bandpass, 1_000.0) - gain_db(&one, 1_000.0)).abs() < 0.5);
    }

    #[test]
    fn hard_pan_and_volume() {
        let input = vec![0.25; 64];
        let settings = StripSettings { pan: 1.0, volume: 2.0, ..StripSettings::default() };
        let (l, r) = run(&settings, &input);
        assert!(l[63].abs() < 1e-6);
        assert!((r[63] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn reverb_tail_outlasts_the_input() {
        let mut input = vec![0.0; 6000];
        input[0] = 1.0;
        let settings = StripSettings { reverb_mix: 0.5, ..StripSettings::default() };
        let (l, _) = run(&settings, &input);
        assert!(l[3000..].iter().any(|s| s.abs() > 1e-4));
    }

    /// Frame of the loudest sample of `s` from `from` on.
    fn loudest(s: &[f32], from: usize) -> usize {
        s[from..].iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0 + from
    }

    #[test]
    fn a_bypassed_filter_leaves_the_signal_as_it_is() {
        let input: Vec<f32> = (0..512).map(|i| ((i * 7919) % 200) as f32 / 100.0 - 1.0).collect();
        let settings = StripSettings { filter_on: 0.0, cutoff: 200.0, ..StripSettings::default() };
        let (l, _) = run(&settings, &input);
        assert_eq!(l, input);
    }

    #[test]
    fn full_crush_holds_samples_on_4_bit_levels() {
        let input: Vec<f32> = (0..480).map(|i| (f64::from(i) / 480.0 - 0.5) as f32).collect();
        let crushed = StripSettings { filter_on: 0.0, crush: 1.0, ..StripSettings::default() };
        let (l, r) = run(&crushed, &input);
        assert_eq!(l, r);
        // 4 bits: 8 levels on each side of 0.
        for x in &l {
            let level = f64::from(*x) * 8.0;
            assert!((level - level.round()).abs() < 1e-4, "{x} is not on a level");
        }
        // Held at about 1.4 kHz: a new value every 35 frames at 48 kHz.
        let changes = l.windows(2).filter(|w| w[0] != w[1]).count();
        assert!((5..=14).contains(&changes), "{changes} changes");
        let (plain, _) = run(&StripSettings { filter_on: 0.0, ..StripSettings::default() }, &input);
        assert!(plain.windows(2).filter(|w| w[0] != w[1]).count() > 400, "off: untouched");
    }

    #[test]
    fn the_clipper_holds_its_ceiling_and_aliases_less_than_a_plain_clip() {
        // A loud 5 kHz sine, driven 18 dB into the ceiling.
        let rate = f64::from(RATE);
        let frames = 4_800;
        let freq = 5_000.0;
        let input: Vec<f32> = (0..frames).map(|i| (0.7 * (TAU * freq * f64::from(i) / rate).sin()) as f32).collect();
        let clipped = StripSettings { filter_on: 0.0, clip: 1.0, ..StripSettings::default() };
        let (l, r) = run(&clipped, &input);
        assert_eq!(l, r);
        let peak = l.iter().fold(0.0_f64, |m, x| m.max(f64::from(x.abs())));
        assert!(peak <= CLIP_CEILING + 1e-6 && peak > CLIP_CEILING - 0.01, "peak {peak}");

        // Energy away from the harmonics of 5 kHz (odd ones fold back
        // between them), against a plain clip of the same drive.
        let gain = crate::db_to_gain(CLIP_DRIVE_DB) / CLIP_CEILING;
        let plain: Vec<f64> = input.iter().map(|&x| (f64::from(x) * gain).clamp(-1.0, 1.0) * CLIP_CEILING).collect();
        let ours: Vec<f64> = l.iter().map(|&x| f64::from(x)).collect();
        let alias = |signal: &[f64]| -> f64 {
            // 1 kHz bins up to 23 kHz, skipping the multiples of 5 kHz.
            (1..24)
                .filter(|k| k % 5 != 0)
                .map(|k| {
                    let w = TAU * f64::from(k) * 1_000.0 / rate;
                    let (re, im) = signal.iter().enumerate().fold((0.0, 0.0), |(re, im), (n, x)| {
                        (re + x * (w * n as f64).cos(), im - x * (w * n as f64).sin())
                    });
                    re * re + im * im
                })
                .sum()
        };
        let (ours, plain) = (alias(&ours[480..]), alias(&plain[480..]));
        assert!(ours < plain * 0.5, "aliasing {ours} against {plain}");
    }

    #[test]
    fn reverb_times_follow_the_sample_rate() {
        let at = |rate: f32| Strip::new(rate).combs[0][0].len();
        assert_eq!(at(44_100.0), COMB_TUNINGS[0][0]);
        assert_eq!(at(88_200.0), 2 * COMB_TUNINGS[0][0]);
    }

    #[test]
    fn predelay_holds_the_reverb_back() {
        let mut input = vec![0.0; 4000];
        input[0] = 1.0;
        let reverb = StripSettings { filter_on: 0.0, reverb_mix: 1.0, ..StripSettings::default() };
        let first =
            |settings: &StripSettings| run(settings, &input).0[1..].iter().position(|s| s.abs() > 1e-6).unwrap();
        let late = first(&StripSettings { reverb_predelay_seconds: 0.02, ..reverb });
        assert_eq!(late - first(&reverb), 960);
    }

    #[test]
    fn dispersion_spreads_a_click_and_keeps_its_energy() {
        let mut chain = [Dispersion::default(); DISPERSION_STAGES];
        let response: Vec<f64> = (0..4000)
            .map(|i| chain.iter_mut().fold(if i == 0 { 1.0 } else { 0.0 }, |x, stage| stage.process(x, 0.6)))
            .collect();
        let energy: f64 = response.iter().map(|x| x * x).sum();
        assert!((energy - 1.0).abs() < 1e-9, "{energy}");
        assert!(response[0].abs() < 0.1, "the click is spread, not passed");
    }

    #[test]
    fn a_gated_reverb_stops_after_its_hold() {
        let mut input = vec![0.0; 48_000];
        input[..200].fill(0.5);
        let reverb = StripSettings { reverb_room: 0.9, reverb_mix: 1.0, ..StripSettings::default() };
        let tail =
            |settings: &StripSettings| run(settings, &input).0[24_000..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let gated = StripSettings { reverb_gate_seconds: 0.25, ..reverb };
        assert!(tail(&reverb) > 1e-3);
        assert!(tail(&gated) < 1e-6, "{}", tail(&gated));
        let start = |settings: &StripSettings| run(settings, &input).0[2_000..8_000].to_vec();
        let apart = start(&reverb).iter().zip(start(&gated)).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(apart < 1e-4, "open, the gate leaves the reverb as it is: {apart}");
    }

    #[test]
    fn a_ping_pong_starts_left_then_alternates() {
        let mut input = vec![0.0; 3000];
        input[0] = 1.0;
        let settings = StripSettings {
            delay_left_seconds: 0.01,
            delay_right_seconds: 0.01,
            delay_mode: 2.0,
            delay_mono_in: 1.0,
            delay_feedback: 0.9,
            delay_mix: 1.0,
            ..StripSettings::default()
        };
        let (l, r) = run(&settings, &input);
        // The dry hit is on both sides; then 480 left, 960 right, 1440 left.
        let echo = |s: &[f32], at: usize| s[at - 5..at + 5].iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(echo(&l, 480) > 0.1 && echo(&r, 480) < 1e-6);
        assert!(echo(&r, 960) > 0.01 && echo(&l, 960) < 1e-6);
        assert!(echo(&l, 1440) > 0.001 && echo(&r, 1440) < 1e-6);
    }

    #[test]
    fn the_compressor_lowers_loud_parts_by_its_ratio() {
        // A 0 dBFS square, one second, through a -24 dB threshold at 4:1.
        let input: Vec<f32> = (0..48_000).map(|i| if (i / 50) % 2 == 0 { 1.0 } else { -1.0 }).collect();
        let off = StripSettings { filter_on: 0.0, ..StripSettings::default() };
        let comp = StripSettings { comp_mix: 1.0, comp_threshold_db: -24.0, comp_ratio: 4.0, ..off };
        let (l, r) = run(&comp, &input);
        assert_eq!(l, r);
        // 24 dB over: 18 dB taken off, half of it made up, settled.
        let settled = f64::from(l[47_999].abs());
        let expected = (-18.0_f64 + 9.0) / 20.0;
        assert!((settled.log10() - expected).abs() < 0.01, "{}", 20.0 * settled.log10());
        // The attack lets the first hit through louder than the settled level.
        assert!(f64::from(l[0].abs()) > settled * 2.0);
        // Off, the signal goes through untouched.
        assert_eq!(run(&off, &input).0, input);
    }

    /// `input` through a fresh strip with `key` as its sidechain.
    fn run_keyed(settings: &StripSettings, key: &[f32], input: &[f32]) -> Vec<f32> {
        let mut strip = Strip::new(RATE);
        let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
        strip.process(settings, Some(key), input, input, &mut l, &mut r);
        l
    }

    #[test]
    fn a_silent_key_ducks_nothing_and_a_loud_one_does_by_its_amount() {
        let input = vec![0.25_f32; 9_600];
        let ducked =
            StripSettings { filter_on: 0.0, duck_amount: 0.8, duck_release_seconds: 0.05, ..Default::default() };
        let silence = vec![0.0_f32; input.len()];
        assert_eq!(run_keyed(&ducked, &silence, &input), input);
        // A key past the full level, held: the gain settles at 1 - amount.
        let loud = vec![1.0_f32; input.len()];
        let out = run_keyed(&ducked, &loud, &input);
        assert!((out[9_599] - 0.25 * 0.2).abs() < 1e-4, "{}", out[9_599]);
        // Without a key (or with a key that is too short), the ducking is off.
        assert_eq!(run(&ducked, &input).0, input);
        assert_eq!(run_keyed(&ducked, &loud[..10], &input), input);
    }

    #[test]
    fn the_ducking_lets_go_after_the_key() {
        let input = vec![0.25_f32; 24_000];
        let ducked =
            StripSettings { filter_on: 0.0, duck_amount: 1.0, duck_release_seconds: 0.05, ..Default::default() };
        let key: Vec<f32> = (0..input.len()).map(|i| if i < 2_400 { 1.0 } else { 0.0 }).collect();
        let out = run_keyed(&ducked, &key, &input);
        assert!(out[2_000] < 0.01, "ducked while the key plays");
        assert!(out[2_400 + 4_800] > out[2_400 + 480], "it comes back");
        assert!((out[23_999] - 0.25).abs() < 1e-3, "and is back");
    }

    #[test]
    fn a_keyed_compressor_follows_the_key_not_its_own_signal() {
        let input = vec![0.01_f32; 24_000];
        let comp = StripSettings {
            filter_on: 0.0,
            comp_mix: 1.0,
            comp_threshold_db: -24.0,
            comp_ratio: 20.0,
            comp_attack_seconds: 0.0001,
            ..Default::default()
        };
        let own = run(&comp, &input).0[23_999];
        let loud = run_keyed(&comp, &vec![1.0; input.len()], &input)[23_999];
        let quiet = run_keyed(&comp, &vec![0.0; input.len()], &input)[23_999];
        assert!(loud < own * 0.3, "a loud key compresses a quiet signal: {loud} against {own}");
        assert!((quiet - own).abs() < 1e-6, "a silent key is as the signal's own level (under the knee)");
    }

    #[test]
    fn the_compressor_leaves_quiet_parts_and_mixes_in_parallel() {
        let quiet = vec![0.01_f32; 4_800];
        let comp =
            StripSettings { filter_on: 0.0, comp_mix: 1.0, comp_threshold_db: -12.0, ..StripSettings::default() };
        let (l, _) = run(&comp, &quiet);
        // -40 dBFS is far under the knee: only the make-up gain (4.5 dB).
        let makeup = crate::db_to_gain(12.0 * 0.75 * COMP_MAKEUP_SHARE);
        assert!((f64::from(l[4_799]) / 0.01 - makeup).abs() < 1e-4, "{}", l[4_799]);

        let loud = vec![1.0_f32; 48_000];
        let full = run(&StripSettings { comp_threshold_db: -30.0, ..comp }, &loud).0[47_999];
        let half = run(&StripSettings { comp_threshold_db: -30.0, comp_mix: 0.5, ..comp }, &loud).0[47_999];
        assert!((f64::from(half) - (0.5 + 0.5 * f64::from(full))).abs() < 1e-4, "{half} {full}");
    }

    #[test]
    fn delay_repeats_after_its_time() {
        let mut input = vec![0.0; 2000];
        input[0] = 1.0;
        let settings = StripSettings {
            delay_left_seconds: 0.01,
            delay_right_seconds: 0.01,
            delay_mix: 1.0,
            ..StripSettings::default()
        };
        let (l, _) = run(&settings, &input);
        let echo = loudest(&l[..600], 400);
        assert!((479..=482).contains(&echo), "echo at {echo}");
    }

    #[test]
    fn a_delay_of_zero_repeats_at_once_not_after_the_whole_line() {
        let mut input = vec![0.0; 2000];
        input[0] = 1.0;
        let dry = StripSettings { delay_left_seconds: 0.0, delay_right_seconds: 0.0, ..StripSettings::default() };
        let wet = StripSettings { delay_mix: 1.0, ..dry };
        let (dry, wet) = (run(&dry, &input).0, run(&wet, &input).0);
        let echo: Vec<f32> = wet.iter().zip(&dry).map(|(w, d)| w - d).collect();
        assert!(echo[1..4].iter().any(|x| x.abs() > 0.1), "the echo follows the hit by one frame");
        assert!(echo[100..].iter().all(|x| x.abs() < 1e-6), "and nothing comes back later");
    }

    /// A sine of 5 kHz at 0.9, `frames` long.
    fn loud_sine(frames: usize) -> Vec<f32> {
        (0..frames).map(|i| 0.9 * (TAU * 5_000.0 * i as f64 / f64::from(RATE)).sin() as f32).collect()
    }

    /// `input` through `strip`, its settings gliding from `settings` to
    /// `target` as the engine's do, quantum by quantum.
    fn glide(strip: &mut Strip, settings: &mut StripSettings, target: &StripSettings, input: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0; input.len()];
        let mut right = vec![0.0; input.len()];
        for ((x, l), r) in input.chunks(128).zip(out.chunks_mut(128)).zip(right.chunks_mut(128)) {
            settings.approach(target, 0.875);
            strip.process(settings, None, x, x, l, r);
        }
        out
    }

    #[test]
    fn a_stage_turned_off_while_it_plays_goes_off() {
        let off = StripSettings { filter_on: 0.0, ..StripSettings::default() };
        let input = loud_sine(48_000);
        for on in [
            StripSettings { clip: 1.0, ..off },
            StripSettings { crush: 1.0, ..off },
            StripSettings { comp_mix: 1.0, comp_threshold_db: -30.0, ..off },
            StripSettings { saturation_on: 1.0, saturation_drive: 5.0, ..off },
            StripSettings { eq_low_db: 6.0, eq_high_db: -6.0, ..off },
        ] {
            let (mut strip, mut settings) = (Strip::new(RATE), on);
            glide(&mut strip, &mut settings, &off, &input);
            assert_eq!(settings, off, "on its target");
            let out = glide(&mut strip, &mut settings, &off, &input);
            assert!(out.iter().zip(&input).all(|(o, i)| (o - i).abs() < 1e-6), "the sound as it came: {on:?}");
        }
    }

    #[test]
    fn a_stage_turned_back_on_starts_from_silence() {
        let off = StripSettings { filter_on: 0.0, ..StripSettings::default() };
        for on in [
            StripSettings { filter_on: 1.0, cutoff: 1_000.0, q: 8.0, filter_slope: 24.0, ..off },
            StripSettings { crush: 1.0, ..off },
            StripSettings {
                reverb_mix: 1.0,
                reverb_predelay_seconds: 0.05,
                reverb_dispersion: 0.6,
                reverb_gate_seconds: 0.5,
                ..off
            },
        ] {
            let mut strip = Strip::new(RATE);
            // Settings applied at once, as a note's locks are.
            let mut play =
                |settings: &StripSettings, input: &[f32]| glide(&mut strip, &mut { *settings }, settings, input);
            play(&on, &loud_sine(4_810));
            play(&off, &[0.0; 1_024]);
            let out = play(&on, &[0.0; 9_600]);
            assert!(out.iter().all(|&s| s == 0.0), "nothing of the sound before: {on:?}");
        }
    }
}
