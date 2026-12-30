//! A strip's saturation. The signal above the split frequency is driven into
//! a curve, off centre by the bias, then tilted by the tone; what is under
//! the split is added back clean. Last, the dry/wet blend and the output
//! gain. A part left at its neutral setting is skipped.

use std::f64::consts::TAU;

use super::StripSettings;
use super::curves::{Saturation, fold_adaa};
use crate::dc_blocker::{DcBlocker, dc_pole};
use crate::denormal::flush_finite;
use crate::{db_to_gain, pole_step};

/// The split frequency, Hz, from which the lows are kept clean: a split at
/// its lowest setting (20 Hz) drives everything.
const SPLIT_FROM_HZ: f64 = 20.5;
/// Where the tone tilts the spectrum, Hz, and its tilt at full setting, dB
/// either side of it.
const TONE_HZ: f64 = 800.0;
const TONE_TILT_DB: f64 = 6.0;
/// A tone or a bias under this does nothing: a glide to 0 ends there.
const NEUTRAL: f64 = 0.001;

/// The state of the saturation, [left, right].
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SaturationState {
    sides: [Side; 2],
}

/// One side's memory.
#[derive(Debug, Clone, Copy, Default)]
struct Side {
    /// The lows under the split, and those of the tone (one-pole lowpasses).
    split_low: f64,
    tone_low: f64,
    dc_blocker: DcBlocker,
    /// The folder's previous input.
    fold_prev: f64,
}

impl SaturationState {
    /// Ready for a block of `block`: a part turned back on starts from silence.
    pub(super) fn prepare(&mut self, block: Option<&SaturationBlock>) {
        for side in &mut self.sides {
            if block.is_none_or(|b| b.split_step.is_none()) {
                side.split_low = 0.0;
            }
            if block.is_none_or(|b| b.tone.is_none()) {
                side.tone_low = 0.0;
            }
            if block.is_none_or(|b| b.dc_pole.is_none()) {
                side.dc_blocker = DcBlocker::default();
            }
            if block.is_none_or(|b| b.curve != Saturation::Fold) {
                side.fold_prev = 0.0;
            }
        }
    }

    /// One frame through the saturation.
    #[inline]
    pub(super) fn process(&mut self, block: &SaturationBlock, l: f64, r: f64) -> (f64, f64) {
        if block.is_plain {
            return (block.process_plain(l), block.process_plain(r));
        }
        let [left, right] = &mut self.sides;
        (block.process(left, l), block.process(right, r))
    }
}

/// The saturation of a block, when it is mixed in.
#[derive(Debug, Clone, Copy)]
pub(super) struct SaturationBlock {
    curve: Saturation,
    drive: f64,
    /// How far off centre the curve is driven, and its output there, taken off.
    bias: f64,
    offset: f64,
    mix: f64,
    output: f64,
    /// The step of the split's lowpass; `None`: everything is driven.
    split_step: Option<f64>,
    tone: Option<Tone>,
    /// The DC blocker's pole, when the curve is lopsided by a setting.
    dc_pole: Option<f64>,
    /// Every part but the curve is neutral, and the curve keeps no memory:
    /// [`Self::process_plain`] gives the same sound, a third faster.
    is_plain: bool,
}

/// The tone's tilt: the step of its lowpass, and the gains under and over it.
#[derive(Debug, Clone, Copy)]
struct Tone {
    step: f64,
    low_gain: f64,
    high_gain: f64,
}

impl SaturationBlock {
    pub(super) fn new(s: &StripSettings, sample_rate: f64) -> Option<Self> {
        // Off by its switch alone: at a blend of 0, its output gain still plays.
        if s.saturation_on <= 0.0 {
            return None;
        }
        let curve = Saturation::from_setting(f64::from(s.saturation_type));
        let bias = Some(f64::from(s.saturation_bias)).filter(|&bias| bias > NEUTRAL).unwrap_or(0.0);
        let step = |hz: f64| pole_step(1.0 / (TAU * hz), sample_rate);
        let split_hz = f64::from(s.saturation_split_hz);
        let tone = f64::from(s.saturation_tone);
        // The tape's own bias is as it always was: its DC is left to it.
        let is_lopsided = bias > 0.0 || curve == Saturation::Tube;
        let has_split = split_hz > SPLIT_FROM_HZ;
        let has_tone = tone.abs() > NEUTRAL;
        Some(Self {
            curve,
            drive: f64::from(s.saturation_drive),
            bias,
            offset: curve.apply(bias),
            mix: f64::from(s.saturation_on) * f64::from(s.saturation_blend),
            output: f64::from(s.saturation_makeup) * db_to_gain(f64::from(s.saturation_output_db)),
            split_step: has_split.then(|| step(split_hz)),
            tone: has_tone.then(|| Tone {
                step: step(TONE_HZ),
                low_gain: db_to_gain(-tone * TONE_TILT_DB),
                high_gain: db_to_gain(tone * TONE_TILT_DB),
            }),
            dc_pole: is_lopsided.then(|| dc_pole(sample_rate)),
            is_plain: !(has_split || has_tone || is_lopsided || curve == Saturation::Fold),
        })
    }

    /// One sample `x`, when the block [is plain](Self::is_plain).
    #[inline]
    fn process_plain(&self, x: f64) -> f64 {
        self.blend(x, self.curve.apply(x * self.drive))
    }

    /// The dry `x` and the `wet` sound at the blend, then the output gain.
    #[inline]
    fn blend(&self, x: f64, wet: f64) -> f64 {
        (x * (1.0 - self.mix) + wet * self.mix) * self.output
    }

    /// One sample `x` of a side.
    ///
    /// The curve's `match` runs for every sample: the curve of a block never
    /// changes, so the branch is always the same one, and a loop per curve
    /// would multiply the strip's loop.
    #[inline]
    fn process(&self, side: &mut Side, x: f64) -> f64 {
        let low = self.split_step.map_or(0.0, |step| lowpass(&mut side.split_low, x, step));
        let driven = (x - low) * self.drive + self.bias;
        let mut wet = match self.curve {
            Saturation::Fold => {
                let folded = fold_adaa(driven, side.fold_prev);
                side.fold_prev = driven;
                folded
            }
            curve => curve.apply(driven),
        } - self.offset;
        if let Some(pole) = self.dc_pole {
            wet = side.dc_blocker.apply(wet, pole);
        }
        if let Some(tone) = &self.tone {
            let lows = lowpass(&mut side.tone_low, wet, tone.step);
            wet = lows * tone.low_gain + (wet - lows) * tone.high_gain;
        }
        self.blend(x, low + wet)
    }
}

/// One sample `x` through the one-pole lowpass of `state`.
#[inline]
fn lowpass(state: &mut f64, x: f64, step: f64) -> f64 {
    *state += step * (x - *state);
    flush_finite(state);
    *state
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;
    /// Frames of a measure, and those skipped for the filters to settle.
    const FRAMES: i32 = 24_000;
    const SETTLE: i32 = 24_000;

    /// A saturation wholly mixed in, at `drive`, on `curve`.
    fn driven(curve: Saturation, drive: f32) -> StripSettings {
        StripSettings {
            saturation_type: f32::from(curve.code()),
            saturation_drive: drive,
            saturation_on: 1.0,
            ..StripSettings::default()
        }
    }

    /// A sine of `peak` at `hz` through the saturation of `s`, once settled.
    fn sine(s: &StripSettings, peak: f64, hz: f64) -> Vec<f64> {
        let block = SaturationBlock::new(s, RATE).expect("mixed in");
        let mut state = SaturationState::default();
        let frames = (0..SETTLE + FRAMES).map(|i| {
            let x = peak * (TAU * hz * f64::from(i) / RATE).sin();
            let (l, r) = state.process(&block, x, x);
            assert_eq!(l, r, "both sides alike");
            l
        });
        frames.skip(SETTLE as usize).collect()
    }

    /// The amplitude of `signal` at `hz` (a whole number of cycles in it); its mean at 0.
    fn amplitude(signal: &[f64], hz: f64) -> f64 {
        let (re, im) = signal.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, x)| {
            let angle = TAU * hz * i as f64 / RATE;
            (re + x * angle.cos(), im + x * angle.sin())
        });
        let scale = if hz == 0.0 { 1.0 } else { 2.0 };
        scale * f64::hypot(re, im) / signal.len() as f64
    }

    #[test]
    fn neutral_settings_are_the_curve_alone() {
        for curve in [Saturation::Tanh, Saturation::HardClip, Saturation::Tape] {
            let settings = StripSettings { saturation_makeup: 0.9, ..driven(curve, 4.0) };
            let block = SaturationBlock::new(&settings, RATE).unwrap();
            let mut state = SaturationState::default();
            for x in [-0.9, -0.1, 0.0, 0.3, 1.0] {
                let expected = curve.apply(x * 4.0) * f64::from(0.9_f32);
                assert!((state.process(&block, x, x).0 - expected).abs() < 1e-12, "{curve:?} {x}");
                // The whole chain, its parts skipped, gives the same.
                assert!((block.process(&mut Side::default(), x) - expected).abs() < 1e-12, "{curve:?} {x}");
            }
        }
        assert!(SaturationBlock::new(&StripSettings::default(), RATE).is_none());
    }

    #[test]
    fn the_bias_adds_even_harmonics_and_no_dc() {
        let second = |s: &StripSettings| {
            let out = sine(s, 0.5, 200.0);
            assert!(amplitude(&out, 0.0) < 1e-3, "no DC");
            amplitude(&out, 400.0) / amplitude(&out, 200.0)
        };
        let soft = driven(Saturation::Tanh, 3.0);
        let (none, half, full) = (
            second(&soft),
            second(&StripSettings { saturation_bias: 0.5, ..soft }),
            second(&StripSettings { saturation_bias: 1.0, ..soft }),
        );
        assert!(none < 1e-6 && half > 0.03 && full > half, "{none} {half} {full}");
        let tube = second(&driven(Saturation::Tube, 3.0));
        assert!(tube > 0.03, "the tube has some of its own: {tube}");
    }

    #[test]
    fn the_split_keeps_the_lows_clean_and_drives_the_rest() {
        let third = |s: &StripSettings, hz: f64| {
            let out = sine(s, 0.8, hz);
            amplitude(&out, 3.0 * hz) / amplitude(&out, hz)
        };
        let whole = driven(Saturation::HardClip, 4.0);
        let split = StripSettings { saturation_split_hz: 400.0, ..whole };
        assert!(third(&whole, 40.0) > 0.2);
        assert!(third(&split, 40.0) < 0.01, "{}", third(&split, 40.0));
        assert!(third(&split, 2_000.0) > 0.15, "{}", third(&split, 2_000.0));
    }

    #[test]
    fn the_tone_tilts_what_is_driven() {
        let level = |tone: f32, hz: f64| {
            let s = StripSettings { saturation_tone: tone, ..driven(Saturation::Tanh, 1.0) };
            crate::gain_to_db(amplitude(&sine(&s, 0.01, hz), hz) / 0.01)
        };
        // One pole: the highs still hold a little of the lows' gain.
        for (tone, low, high) in [(1.0, -TONE_TILT_DB, TONE_TILT_DB), (-1.0, TONE_TILT_DB, -TONE_TILT_DB)] {
            assert!((level(tone, 20.0) - low).abs() < 0.3, "lows at {tone}: {}", level(tone, 20.0));
            assert!((level(tone, 12_000.0) - high).abs() < 1.5, "highs at {tone}: {}", level(tone, 12_000.0));
        }
    }

    #[test]
    fn the_blend_and_the_output_set_the_levels() {
        let wet = driven(Saturation::HardClip, 7.0);
        let at = |s: &StripSettings| {
            let block = SaturationBlock::new(s, RATE).unwrap();
            SaturationState::default().process(&block, 0.5, 0.5).0
        };
        assert!((at(&wet) - 1.0).abs() < 1e-12);
        assert!((at(&StripSettings { saturation_blend: 0.5, ..wet }) - 0.75).abs() < 1e-12);
        assert!((at(&StripSettings { saturation_blend: 0.0, ..wet }) - 0.5).abs() < 1e-12, "dry");
        assert!((at(&StripSettings { saturation_output_db: -6.0, ..wet }) - db_to_gain(-6.0)).abs() < 1e-12);
    }

    #[test]
    fn the_fold_aliases_less_than_a_plain_one() {
        // 5 kHz folded: its harmonics over the Nyquist come back between the others.
        let (drive, peak, hz) = (7.0, 0.7, 5_000.0);
        let ours = sine(&driven(Saturation::Fold, drive), peak, hz);
        let plain: Vec<f64> = (0..FRAMES)
            .map(|i| Saturation::Fold.apply(f64::from(drive) * peak * (TAU * hz * f64::from(i) / RATE).sin()))
            .collect();
        let alias = |signal: &[f64]| -> f64 {
            let others = (1..24).filter(|k| k % 5 != 0);
            others.map(|k| amplitude(signal, 1_000.0 * f64::from(k)).powi(2)).sum()
        };
        assert!(alias(&ours) < alias(&plain) * 0.5, "{} against {}", alias(&ours), alias(&plain));
    }

    #[test]
    fn a_part_switched_off_forgets_its_sound_and_a_bad_sample_passes() {
        let all = StripSettings {
            saturation_bias: 0.5,
            saturation_tone: 0.5,
            saturation_split_hz: 200.0,
            ..driven(Saturation::Fold, 3.0)
        };
        let block = SaturationBlock::new(&all, RATE).unwrap();
        let mut state = SaturationState::default();
        state.process(&block, f64::NAN, 1.0);
        state.process(&block, 0.5, 0.5);
        assert!(state.process(&block, 0.5, 0.5).0.is_finite());
        state.prepare(Some(&block));
        assert_ne!(state.sides[1].split_low, 0.0, "kept while it is on");
        state.prepare(None);
        let side = state.sides[1];
        assert_eq!((side.split_low, side.tone_low, side.fold_prev), (0.0, 0.0, 0.0));
        assert_eq!(side.dc_blocker, DcBlocker::default());
    }

    #[test]
    fn a_bias_leaves_silence_silent() {
        let settings = StripSettings { saturation_bias: 1.0, ..driven(Saturation::Tanh, 3.0) };
        let block = SaturationBlock::new(&settings, RATE).unwrap();
        let mut state = SaturationState::default();
        assert!((0..100).all(|_| state.process(&block, 0.0, 0.0) == (0.0, 0.0)));
    }
}
