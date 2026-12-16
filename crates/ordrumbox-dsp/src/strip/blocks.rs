//! What a strip works out once per block from its settings (coefficients,
//! which stages are on), so that the sample loop only reads it. The
//! compressor and the ducker carry their own step for one frame.

use std::f64::consts::PI;

use super::curves::Saturation;
use super::{
    CLIP_CEILING, CLIP_DRIVE_DB, CRUSH_BITS_MAX, CRUSH_BITS_MIN, CRUSH_OCTAVES, CRUSH_RATE_HZ, GATE_CLOSE_SECONDS,
    GATE_OPEN_SECONDS, StripSettings,
};
use crate::denormal::flush;
use crate::slope::{self, FilterMode};
use crate::svf::SvfCoeffs;
use crate::{db_to_gain, equal_power_pan, gain_to_db, is_on, pole_step};

/// The filter's stages: one, or two in series for 24 dB/oct.
#[derive(Debug, Clone, Copy)]
pub(super) struct FilterBlock {
    pub on: bool,
    pub mode: FilterMode,
    pub stage_1: SvfCoeffs,
    pub stage_2: Option<SvfCoeffs>,
    pub gain_2: f64,
}

impl FilterBlock {
    pub fn new(s: &StripSettings, sample_rate: f64) -> Self {
        let (cutoff, q) = (f64::from(s.cutoff), f64::from(s.q));
        let mode = FilterMode::from_setting(f64::from(s.filter_mode));
        let g = (PI * cutoff / sample_rate).tan();
        let (stage_1, stage_2, gain_2) = if slope::FilterSlope::from_db_per_octave(f64::from(s.filter_slope)).is_steep()
        {
            let (k1, k2, gain_2) = slope::stages(1.0 / q, mode);
            (SvfCoeffs::new(g, k1), Some(SvfCoeffs::new(g, k2)), gain_2)
        } else {
            (SvfCoeffs::new(g, 1.0 / q), None, 1.0)
        };
        Self { on: is_on(s.filter_on), mode, stage_1, stage_2, gain_2 }
    }
}

/// The saturation, when it is mixed in.
#[derive(Debug, Clone, Copy)]
pub(super) struct SaturationBlock {
    pub curve: Saturation,
    pub drive: f64,
    pub mix: f64,
    pub output: f64,
}

impl SaturationBlock {
    pub fn new(s: &StripSettings) -> Option<Self> {
        let mix = f64::from(s.saturation_mix);
        (mix > 0.0).then(|| Self {
            curve: Saturation::from_setting(f64::from(s.saturation_type)),
            drive: f64::from(s.saturation_drive),
            mix,
            output: f64::from(s.saturation_output),
        })
    }
}

/// The bitcrusher, when it is on.
#[derive(Debug, Clone, Copy)]
pub(super) struct CrushBlock {
    /// Quantization levels on each side of 0.
    pub levels: f64,
    /// The hold's phase step.
    pub step: f64,
}

impl CrushBlock {
    pub fn new(s: &StripSettings, sample_rate: f64) -> Option<Self> {
        let crush = f64::from(s.crush);
        (crush > 0.0).then(|| Self {
            levels: (CRUSH_BITS_MAX - crush * (CRUSH_BITS_MAX - CRUSH_BITS_MIN) - 1.0).exp2(),
            step: (CRUSH_RATE_HZ * (-CRUSH_OCTAVES * crush).exp2() / sample_rate).min(1.0),
        })
    }
}

/// The hard clipper, when it is on.
#[derive(Debug, Clone, Copy)]
pub(super) struct ClipBlock {
    /// Drive into the ceiling, as a gain over the ceiling (the clip is at ±1).
    pub gain: f64,
}

impl ClipBlock {
    pub fn new(s: &StripSettings) -> Option<Self> {
        (s.clip > 0.0).then(|| Self { gain: db_to_gain(f64::from(s.clip) * CLIP_DRIVE_DB) / CLIP_CEILING })
    }
}

/// The mix of a reverb or a delay at or under which it is off.
const MIN_WET_MIX: f64 = 0.001;

/// The reverb, when it is on and mixed in.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReverbBlock {
    pub predelay_frames: f64,
    pub dispersion: f64,
    pub room: f64,
    pub damping: f64,
    pub undamped: f64,
    pub width1: f64,
    pub width2: f64,
    pub mix: f64,
    pub gate_frames: f64,
    pub gate_open: f64,
    pub gate_close: f64,
}

/// How much of the damping setting (0–1) the reverb's comb filters take.
const REVERB_DAMPING_SCALE: f64 = 0.4;
/// The comb filters' feedback from the room setting (0–1): `room * scale + offset`.
const REVERB_ROOM_SCALE: f64 = 0.28;
const REVERB_ROOM_OFFSET: f64 = 0.7;

impl ReverbBlock {
    pub fn new(s: &StripSettings, sample_rate: f64) -> Option<Self> {
        let mix = f64::from(s.reverb_mix);
        if !is_on(s.reverb_on) || mix <= MIN_WET_MIX {
            return None;
        }
        let damping = f64::from(s.reverb_damping) * REVERB_DAMPING_SCALE;
        let width = f64::from(s.reverb_width);
        Some(Self {
            predelay_frames: f64::from(s.reverb_predelay_seconds) * sample_rate,
            dispersion: f64::from(s.reverb_dispersion),
            room: f64::from(s.reverb_room) * REVERB_ROOM_SCALE + REVERB_ROOM_OFFSET,
            damping,
            undamped: 1.0 - damping,
            width1: width * 0.5 + 0.5,
            width2: (1.0 - width) * 0.5,
            mix,
            gate_frames: f64::from(s.reverb_gate_seconds) * sample_rate,
            gate_open: pole_step(GATE_OPEN_SECONDS, sample_rate),
            gate_close: pole_step(GATE_CLOSE_SECONDS, sample_rate),
        })
    }
}

/// What a strip's delay repeats, which its `delay_mode` codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayMode {
    /// One echo (the engine sets no feedback).
    Slap,
    /// Each side repeats itself.
    Tape,
    /// The sides feed each other.
    PingPong,
}

impl DelayMode {
    /// Its code: 0, 1, 2 in the order of the variants.
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The mode a `delay_mode` setting stands for: the nearest code, the
    /// ping-pong above the last (NaN is the ping-pong).
    #[must_use]
    pub fn from_setting(setting: f64) -> Self {
        if setting < 0.5 {
            Self::Slap
        } else if setting < 1.5 {
            Self::Tape
        } else {
            Self::PingPong
        }
    }
}

/// The delay. Off, it still takes the input in, so that it starts from what
/// was played when it is turned on.
#[derive(Debug, Clone, Copy)]
pub(super) struct DelayBlock {
    pub on: bool,
    pub mono_in: bool,
    pub ping_pong: bool,
    pub sample_rate: f64,
    pub mix: f64,
    pub feedback: f64,
    pub tone: f64,
    pub time_l_frames: f64,
    pub time_r_frames: f64,
    /// Depth of the tape wow, frames.
    pub wow_frames: f64,
}

impl DelayBlock {
    pub fn new(s: &StripSettings, sample_rate: f64) -> Self {
        let mix = f64::from(s.delay_mix);
        Self {
            on: is_on(s.delay_on) && mix > MIN_WET_MIX,
            mono_in: is_on(s.delay_mono_in),
            ping_pong: DelayMode::from_setting(f64::from(s.delay_mode)) == DelayMode::PingPong,
            sample_rate,
            mix,
            feedback: f64::from(s.delay_feedback),
            tone: f64::from(s.delay_tone),
            time_l_frames: f64::from(s.delay_left_seconds) * sample_rate,
            time_r_frames: f64::from(s.delay_right_seconds) * sample_rate,
            wow_frames: f64::from(s.delay_wow_seconds) * sample_rate,
        }
    }
}

/// The louder side's gain under which the pan is not compensated.
const MIN_PAN_GAIN: f64 = 0.001;

/// Compensated equal-power pan.
#[derive(Debug, Clone, Copy)]
pub(super) struct PanBlock {
    pub left: f64,
    pub right: f64,
    pub compensation: f64,
}

impl PanBlock {
    pub fn new(pan: f64) -> Self {
        let (left, right) = equal_power_pan(pan);
        let max = left.max(right);
        Self { left, right, compensation: if max > MIN_PAN_GAIN { 1.0 / max } else { 1.0 } }
    }
}

/// Width of the compressor's soft knee, dB around the threshold.
const COMP_KNEE_DB: f64 = 6.0;
/// Share of the gain reduction at 0 dBFS the compressor makes up.
pub(super) const COMP_MAKEUP_SHARE: f64 = 0.5;
/// Level the compressor's detector reads as silence, dB.
const COMP_FLOOR_DB: f64 = -120.0;
/// Seconds the sidechain's ducking takes to close on a key.
const DUCK_ATTACK_SECONDS: f64 = 0.002;
/// Level of the key, linear, at which the ducking is at its full amount.
const DUCK_FULL_LEVEL: f64 = 0.5;

/// The compressor's settings for one block: a feed-forward, stereo-linked
/// peak compressor with a soft knee, an automatic make-up gain and a dry/wet
/// mix.
#[derive(Debug, Clone, Copy)]
pub(super) struct Compressor {
    threshold_db: f64,
    /// `1 - 1 / ratio`: the share of the excess over the threshold taken off.
    slope: f64,
    attack: f64,
    release: f64,
    makeup: f64,
    mix: f64,
}

impl Compressor {
    /// The compressor of `s` at `sample_rate`, `None` when it is off.
    pub(super) fn new(s: &StripSettings, sample_rate: f64) -> Option<Self> {
        let mix = f64::from(s.comp_mix);
        if mix <= 0.0 {
            return None;
        }
        let threshold_db = f64::from(s.comp_threshold_db);
        let slope = 1.0 - 1.0 / f64::from(s.comp_ratio);
        let makeup_db = -threshold_db * slope * COMP_MAKEUP_SHARE;
        Some(Self {
            threshold_db,
            slope,
            attack: pole_step(f64::from(s.comp_attack_seconds), sample_rate),
            release: pole_step(f64::from(s.comp_release_seconds), sample_rate),
            makeup: db_to_gain(makeup_db),
            mix,
        })
    }

    /// The gain reduction, dB, the gain computer asks for at `level_db`.
    #[inline]
    pub(super) fn target_db(&self, level_db: f64) -> f64 {
        let over = level_db - self.threshold_db;
        if over <= -COMP_KNEE_DB / 2.0 {
            0.0
        } else if over >= COMP_KNEE_DB / 2.0 {
            -self.slope * over
        } else {
            let x = over + COMP_KNEE_DB / 2.0;
            -self.slope * x * x / (2.0 * COMP_KNEE_DB)
        }
    }

    /// Compress one frame, moving the gain reduction `reduction_db` toward
    /// what the level `peak` asks for: the frame's own, or a sidechain key's.
    #[inline]
    pub(super) fn process(&self, reduction_db: &mut f64, peak: f64, l: f64, r: f64) -> (f64, f64) {
        let level_db = if peak > 0.0 { gain_to_db(peak).max(COMP_FLOOR_DB) } else { COMP_FLOOR_DB };
        let target = self.target_db(level_db);
        // Deeper reduction is the attack, less is the release.
        let speed = if target < *reduction_db { self.attack } else { self.release };
        *reduction_db += speed * (target - *reduction_db);
        flush(reduction_db);
        let gain = db_to_gain(*reduction_db) * self.makeup;
        let wet = self.mix * gain + (1.0 - self.mix);
        (l * wet, r * wet)
    }
}

/// The sidechain ducking's settings for one block: an envelope follower on
/// the key, and the gain it takes off.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ducker {
    amount: f64,
    attack: f64,
    release: f64,
}

impl Ducker {
    /// The ducker of `s` at `sample_rate`, `None` when it is off.
    pub(super) fn new(s: &StripSettings, sample_rate: f64) -> Option<Self> {
        let amount = f64::from(s.duck_amount);
        if amount <= 0.0 {
            return None;
        }
        Some(Self {
            amount,
            attack: pole_step(DUCK_ATTACK_SECONDS, sample_rate),
            release: pole_step(f64::from(s.duck_release_seconds), sample_rate),
        })
    }

    /// The gain for one frame, `envelope` following the key's level `peak`.
    #[inline]
    pub(super) fn gain(&self, envelope: &mut f64, peak: f64) -> f64 {
        let speed = if peak > *envelope { self.attack } else { self.release };
        *envelope += speed * (peak - *envelope);
        flush(envelope);
        1.0 - self.amount * (*envelope / DUCK_FULL_LEVEL).min(1.0)
    }
}
