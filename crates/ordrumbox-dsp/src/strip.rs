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
mod tests;
