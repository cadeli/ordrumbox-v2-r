//! The cases the processors are rendered on (`processors.rs`): strip and
//! master bus settings over noise bursts, and synth patches. The snapshots of
//! `tests/fixtures/` hold their renders (`DEVELOPMENT.md`, "Snapshots").

use ordrumbox_dsp::lfo::Wave;
use ordrumbox_dsp::slope::{FilterMode, FilterSlope};
use ordrumbox_dsp::strip::{DelayMode, Saturation};
use ordrumbox_dsp::synth::patch::{Adsr, MATRIX_SIZE, MatrixRoute, MatrixSource, MatrixTarget, SynthBypass, SynthLfo};
use ordrumbox_dsp::{MasterSettings, StripSettings, SynthPatch};

/// A strip setting's value for the code of a mode (`FilterMode::code`…).
fn code(code: u8) -> f32 {
    f32::from(code)
}

/// The depth of an LFO route to an oscillator's octave: 300 cents, as a
/// share of the 1200 cents ([`ordrumbox_dsp::CENTS_PER_OCTAVE`]) an amount
/// of 1 moves.
const OCTAVE_WOBBLE: f64 = 0.3 * 1000.0 / 1200.0;

/// Settings changed from a quantum on: `(quantum, change)`.
pub type StripChange = (usize, fn(&mut StripSettings));

/// A strip case: its changes, over the bursts of `input` (`(left seed, right
/// seed, gain)`).
#[derive(Debug)]
pub struct StripCase {
    pub name: &'static str,
    pub sample_rate: f32,
    pub frames: usize,
    pub input: (u32, u32, f64),
    pub changes: &'static [StripChange],
}

/// A master bus case: settings set before the first quantum.
#[derive(Debug)]
pub struct MasterCase {
    pub name: &'static str,
    pub sample_rate: f32,
    pub frames: usize,
    pub input: (u32, u32, f64),
    pub settings: fn(&mut MasterSettings),
}

/// A synth case: one note of `patch`, started and released at these times
/// (seconds), rendered over `frames`.
#[derive(Debug)]
pub struct SynthCase {
    pub name: &'static str,
    pub sample_rate: f32,
    pub frames: usize,
    pub start_time: f64,
    pub release_time: f64,
    pub patch: SynthPatch,
}

pub const STRIP_CASES: &[StripCase] = &[
    StripCase { name: "dry", sample_rate: 48000.0, frames: 8192, input: (1, 2, 1.0), changes: &[(0, |_| {})] },
    StripCase {
        name: "lowpass",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.cutoff = 800.0;
            s.q = 2.0;
            s.filter_mode = code(FilterMode::Lowpass.code());
        })],
    },
    StripCase {
        name: "highpass",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.cutoff = 2000.0;
            s.q = 0.707;
            s.filter_mode = code(FilterMode::Highpass.code());
        })],
    },
    StripCase {
        name: "bandpass",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.cutoff = 1000.0;
            s.q = 5.0;
            s.filter_mode = code(FilterMode::Bandpass.code());
        })],
    },
    StripCase {
        name: "notch",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.cutoff = 1000.0;
            s.q = 1.0;
            s.filter_mode = code(FilterMode::Notch.code());
        })],
    },
    StripCase {
        name: "sat_soft",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.saturation_type = code(Saturation::Tanh.code());
            s.saturation_drive = 4.0;
            s.saturation_makeup = 0.925;
            s.saturation_on = 1.0;
        })],
    },
    StripCase {
        name: "sat_hard",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.saturation_type = code(Saturation::HardClip.code());
            s.saturation_drive = 7.0;
            s.saturation_makeup = 0.85;
            s.saturation_on = 1.0;
        })],
    },
    StripCase {
        name: "sat_tape",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.saturation_type = code(Saturation::Tape.code());
            s.saturation_drive = 2.2;
            s.saturation_makeup = 0.97;
            s.saturation_on = 1.0;
        })],
    },
    StripCase {
        name: "reverb_room",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.reverb_room = 0.5;
            s.reverb_damping = 0.5;
            s.reverb_width = 0.8;
            s.reverb_mix = 0.4;
        })],
    },
    StripCase {
        name: "reverb_hall",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.reverb_room = 0.85;
            s.reverb_damping = 0.3;
            s.reverb_width = 1.0;
            s.reverb_mix = 0.6;
        })],
    },
    StripCase {
        name: "delay_slap",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.delay_left_seconds = 0.03;
            s.delay_right_seconds = 0.03;
            s.delay_mode = code(DelayMode::Slap.code());
            s.delay_mix = 0.5;
        })],
    },
    StripCase {
        name: "delay_pingpong",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.delay_left_seconds = 0.02001;
            s.delay_right_seconds = 0.03;
            s.delay_mode = code(DelayMode::PingPong.code());
            s.delay_mix = 0.7;
        })],
    },
    StripCase {
        name: "comp",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.comp_mix = 1.0;
            s.comp_threshold_db = -24.0;
            s.comp_ratio = 4.0;
            s.comp_attack_seconds = 0.005;
            s.comp_release_seconds = 0.05;
        })],
    },
    StripCase {
        name: "comp_parallel",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.comp_mix = 0.5;
            s.comp_threshold_db = -40.0;
            s.comp_ratio = 20.0;
            s.comp_attack_seconds = 0.0001;
            s.comp_release_seconds = 0.2;
        })],
    },
    StripCase {
        name: "everything",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.cutoff = 3000.0;
            s.q = 4.0;
            s.filter_mode = code(FilterMode::Lowpass.code());
            s.saturation_type = code(Saturation::Tanh.code());
            s.saturation_drive = 2.5;
            s.saturation_makeup = 0.96;
            s.saturation_on = 1.0;
            s.reverb_room = 0.7;
            s.reverb_damping = 0.4;
            s.reverb_width = 0.9;
            s.reverb_mix = 0.5;
            s.delay_left_seconds = 0.025;
            s.delay_right_seconds = 0.0375;
            s.delay_mode = code(DelayMode::Tape.code());
            s.delay_mix = 0.4;
            s.volume = 1.5;
            s.pan = 0.5;
        })],
    },
    StripCase {
        name: "pan_left_quiet",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[(0, |s| {
            s.pan = -1.0;
            s.volume = 0.5;
        })],
    },
    StripCase {
        name: "changes",
        sample_rate: 48000.0,
        frames: 8192,
        input: (1, 2, 1.0),
        changes: &[
            (0, |s| {
                s.reverb_room = 0.5;
                s.reverb_mix = 0.3;
            }),
            (24, |s| {
                s.cutoff = 500.0;
                s.q = 8.0;
                s.reverb_mix = 0.0;
                s.delay_left_seconds = 0.01;
                s.delay_right_seconds = 0.01;
                s.delay_mix = 0.6;
            }),
            (40, |s| {
                s.filter_mode = code(FilterMode::Highpass.code());
                s.cutoff = 4000.0;
                s.pan = 0.3;
                s.delay_mix = 0.0;
            }),
        ],
    },
    StripCase {
        name: "rate_44100",
        sample_rate: 44100.0,
        frames: 8192,
        input: (3, 4, 1.0),
        changes: &[(0, |s| {
            s.reverb_room = 0.85;
            s.reverb_damping = 0.3;
            s.reverb_mix = 0.5;
            s.delay_left_seconds = 0.02;
            s.delay_right_seconds = 0.02;
            s.delay_mix = 0.5;
            s.cutoff = 15000.0;
        })],
    },
];

pub const MASTER_CASES: &[MasterCase] = &[
    MasterCase { name: "defaults", sample_rate: 48000.0, frames: 8192, input: (5, 6, 2.0), settings: |_| {} },
    MasterCase {
        name: "bypass",
        sample_rate: 48000.0,
        frames: 8192,
        input: (5, 6, 2.0),
        settings: |m| {
            m.bypass = 1.0;
            m.lowcut_on = 0.0;
            (m.saturation_on, m.presence_on) = (0.0, 0.0);
            m.master = 0.7;
        },
    },
    MasterCase {
        name: "hard_knee_strong",
        sample_rate: 48000.0,
        frames: 8192,
        input: (5, 6, 2.0),
        settings: |m| {
            m.threshold = -30.0;
            m.ratio = 20.0;
            m.knee = 0.0;
            m.pre_gain = 6.0;
        },
    },
    MasterCase {
        name: "soft_knee_slow",
        sample_rate: 48000.0,
        frames: 8192,
        input: (5, 6, 2.0),
        settings: |m| {
            m.threshold = -12.0;
            m.ratio = 3.0;
            m.knee = 12.0;
            m.attack = 0.03;
            m.release = 0.4;
            m.makeup = 2.0;
        },
    },
    MasterCase {
        name: "low_cut",
        sample_rate: 48000.0,
        frames: 8192,
        input: (5, 6, 2.0),
        settings: |m| {
            m.lowcut = 200.0;
            m.master = 0.5;
            m.pre_gain = -6.0;
        },
    },
    MasterCase {
        name: "three_bands",
        sample_rate: 48000.0,
        frames: 8192,
        input: (5, 6, 2.0),
        settings: |m| m.multiband = 0.7,
    },
    MasterCase {
        name: "colour_alone",
        sample_rate: 44100.0,
        frames: 8192,
        input: (5, 6, 1.0),
        settings: |m| {
            m.bypass = 1.0;
            (m.lowcut_on, m.limiter_on) = (0.0, 0.0);
            (m.saturation, m.presence) = (1.0, 1.0);
        },
    },
];

/// A matrix whose first lines are `lines`: what each LFO's own target and depth were, then the modulation envelope's.
fn lfo_routes(lines: &[(MatrixSource, MatrixTarget, f64)]) -> [MatrixRoute; MATRIX_SIZE] {
    let mut routes = [MatrixRoute::default(); MATRIX_SIZE];
    for (route, &(source, target, amount)) in routes.iter_mut().zip(lines) {
        *route = MatrixRoute { source, target, amount };
    }
    routes
}

/// The patch most cases share, a busy one: three oscillators, noise, drive,
/// both envelopes. A case sets only what it changes.
fn base() -> SynthPatch {
    SynthPatch {
        osc_freq: [163.51597831287415, 40.87899457821854, 327.0319566257483],
        osc_gain: [0.67, 0.63, 0.3],
        osc_detune: [0.0, 8.0, -7.0],
        osc_wave: [Wave::Square, Wave::Sawtooth, Wave::Triangle],
        noise_mix: 0.2,
        noise_filter_type: FilterMode::Bandpass,
        noise_filter_freq: 3000.0,
        noise_filter_q: 2.0,
        filter_type: FilterMode::Lowpass,
        filter_freq: 380.0,
        filter_q: 5.0,
        filter_slope: FilterSlope::Db12,
        filter_env_amount: 0.17,
        drive: 0.25,
        sub_gain: 0.35,
        volume: 1.0,
        pan: 0.2,
        peak: 0.21796875,
        envelope: Adsr { attack: 0.003, decay: 0.22, sustain: 0.35, release: 0.1 },
        lfo1: SynthLfo::free(Wave::Sine, 0.0),
        lfo2: SynthLfo::free(Wave::Sine, 0.0),
        fm_amount: 0.0,
        fm_algorithm: 0.0,
        mod_envelope: Adsr { attack: 0.01, decay: 0.05, sustain: 0.3, release: 0.05 },
        ..SynthPatch::default()
    }
}

/// A synth case at 48 kHz, its note started at 0.00625 s.
fn case(name: &'static str, frames: usize, release_time: f64, patch: SynthPatch) -> SynthCase {
    SynthCase { name, sample_rate: 48000.0, frames, start_time: 0.00625, release_time, patch }
}

/// The synth cases: presets of every kind, two note variants, busy patches
/// (every LFO target and wave, FM algorithm, modulation target: a test checks
/// that each route is heard) and bypasses.
#[must_use]
pub fn synth_cases() -> Vec<SynthCase> {
    vec![
        case(
            "BASS0",
            9088,
            0.06875,
            SynthPatch {
                osc_freq: [65.40639132514966, 65.40639132514966, 32.70319566257483],
                osc_gain: [0.75, 0.35, 0.0],
                osc_detune: [0.0, 5.0, 0.0],
                osc_wave: [Wave::Sawtooth, Wave::Sine, Wave::Sine],
                noise_mix: 0.0,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 480.0,
                filter_q: 2.5,
                filter_env_amount: 0.35,
                drive: 0.15,
                sub_gain: 0.4,
                pan: 0.0,
                peak: 0.7727272727272727,
                envelope: Adsr { attack: 0.005, decay: 0.28, sustain: 0.4, release: 0.12 },
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "BASS1",
            8192,
            0.06875,
            SynthPatch {
                osc_freq: [130.8127826502993, 32.70319566257483, 32.70319566257483],
                osc_gain: [0.67, 0.63, 0.0],
                osc_detune: [0.0, 8.0, 0.0],
                osc_wave: [Wave::Square, Wave::Sawtooth, Wave::Sine],
                noise_mix: 0.02,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1500.0,
                noise_filter_q: 1.0,
                pan: 0.0,
                peak: 0.23846153846153847,
                lfo1: SynthLfo::free(Wave::Sine, 0.5),
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                matrix: lfo_routes(&[(MatrixSource::Lfo1, MatrixTarget::FilterFreq, 0.1)]),
                ..base()
            },
        ),
        case(
            "BASS2",
            10624,
            0.06875,
            SynthPatch {
                osc_freq: [65.40639132514966, 65.40639132514966, 32.70319566257483],
                osc_gain: [0.7, 0.4, 0.0],
                osc_detune: [0.0, -7.0, 0.0],
                osc_wave: [Wave::Triangle, Wave::Sawtooth, Wave::Sine],
                noise_mix: 0.0,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 520.0,
                filter_q: 3.0,
                filter_env_amount: 0.35,
                drive: 0.15,
                sub_gain: 0.3,
                pan: 0.0,
                peak: 0.7727272727272727,
                envelope: Adsr { attack: 0.005, decay: 0.32, sustain: 0.5, release: 0.15 },
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "BASS3",
            7168,
            0.06875,
            SynthPatch {
                osc_freq: [130.8127826502993, 65.40639132514966, 32.70319566257483],
                osc_gain: [0.75, 0.4, 0.0],
                osc_detune: [0.0, 0.0, 0.0],
                osc_wave: [Wave::Square, Wave::Triangle, Wave::Sine],
                noise_mix: 0.08,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 2500.0,
                noise_filter_q: 1.0,
                filter_freq: 750.0,
                filter_q: 6.0,
                filter_env_amount: 0.5,
                drive: 0.2,
                pan: 0.0,
                peak: 0.7391304347826088,
                envelope: Adsr { attack: 0.003, decay: 0.16, sustain: 0.2, release: 0.08 },
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "BASS4",
            8192,
            0.06875,
            SynthPatch {
                osc_freq: [65.40639132514966, 130.8127826502993, 32.70319566257483],
                osc_gain: [0.95, 0.0, 0.0],
                osc_detune: [0.0, 0.0, 0.0],
                osc_wave: [Wave::Sawtooth, Wave::Square, Wave::Sine],
                noise_mix: 0.0,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 340.0,
                filter_q: 14.0,
                filter_env_amount: 0.65,
                drive: 0.35,
                sub_gain: 0.15,
                pan: 0.0,
                peak: 0.894736842105263,
                envelope: Adsr { attack: 0.003, decay: 0.22, sustain: 0.0, release: 0.1 },
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "BASS5",
            9088,
            0.06875,
            SynthPatch {
                osc_freq: [65.40639132514966, 130.8127826502993, 32.70319566257483],
                osc_gain: [0.85, 0.5, 0.0],
                osc_detune: [0.0, 0.0, 0.0],
                osc_wave: [Wave::Sine, Wave::Sawtooth, Wave::Sine],
                noise_mix: 0.0,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 600.0,
                filter_q: 6.5,
                filter_env_amount: 0.4,
                drive: 0.3,
                pan: 0.0,
                peak: 0.6296296296296295,
                envelope: Adsr { attack: 0.004, decay: 0.25, sustain: 0.35, release: 0.12 },
                lfo1: SynthLfo::free(Wave::Sawtooth, 2.0),
                fm_amount: 0.45,
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                matrix: lfo_routes(&[(MatrixSource::Lfo1, MatrixTarget::FmAmount, 0.3)]),
                ..base()
            },
        ),
        case(
            "SYNTH1",
            12928,
            0.06875,
            SynthPatch {
                osc_freq: [130.8127826502993, 130.8127826502993, 261.6255653005986],
                osc_gain: [0.6, 0.6, 0.0],
                osc_detune: [-6.0, 6.0, 0.0],
                osc_wave: [Wave::Sawtooth, Wave::Square, Wave::Sine],
                noise_mix: 0.0,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 2200.0,
                filter_q: 2.0,
                filter_env_amount: 0.3,
                drive: 0.05,
                sub_gain: 0.0,
                pan: 0.0,
                peak: 0.6666666666666667,
                envelope: Adsr { attack: 0.01, decay: 0.3, sustain: 0.6, release: 0.2 },
                lfo1: SynthLfo::free(Wave::Sine, 3.0),
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                matrix: lfo_routes(&[(MatrixSource::Lfo1, MatrixTarget::FilterFreq, 0.15)]),
                ..base()
            },
        ),
        case(
            "SYNTH2",
            10624,
            0.06875,
            SynthPatch {
                osc_freq: [130.8127826502993, 261.6255653005986, 130.8127826502993],
                osc_gain: [0.7, 0.5, 0.0],
                osc_detune: [0.0, 4.0, 0.0],
                osc_wave: [Wave::Sawtooth, Wave::Sawtooth, Wave::Sine],
                noise_mix: 0.0,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 4500.0,
                filter_q: 1.5,
                filter_env_amount: 0.2,
                drive: 0.1,
                sub_gain: 0.0,
                pan: 0.0,
                peak: 0.6666666666666667,
                envelope: Adsr { attack: 0.005, decay: 0.2, sustain: 0.8, release: 0.15 },
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "SYNTH3",
            7168,
            0.06875,
            SynthPatch {
                osc_freq: [130.8127826502993, 261.6255653005986, 130.8127826502993],
                osc_gain: [0.8, 0.4, 0.0],
                osc_detune: [0.0, 0.0, 0.0],
                osc_wave: [Wave::Square, Wave::Sine, Wave::Sine],
                noise_mix: 0.0,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 1800.0,
                filter_q: 4.0,
                filter_env_amount: 0.6,
                drive: 0.1,
                sub_gain: 0.0,
                pan: 0.0,
                peak: 0.7083333333333333,
                envelope: Adsr { attack: 0.003, decay: 0.18, sustain: 0.0, release: 0.08 },
                fm_amount: 0.1,
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "PIANO",
            15360,
            0.06875,
            SynthPatch {
                osc_freq: [130.8127826502993, 261.6255653005986, 523.2511306011972],
                osc_gain: [0.7, 0.0, 0.0],
                osc_detune: [0.0, 0.0, -4.0],
                osc_wave: [Wave::Sine, Wave::Sine, Wave::Sine],
                noise_mix: 0.01,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 2000.0,
                noise_filter_q: 1.0,
                filter_freq: 2700.0,
                filter_q: 3.4000000000000004,
                filter_env_amount: 0.1,
                drive: 0.0,
                sub_gain: 0.0,
                pan: 0.0,
                peak: 1.2142857142857144,
                envelope: Adsr { attack: 0.003, decay: 0.66, sustain: 0.18, release: 0.338 },
                lfo1: SynthLfo::free(Wave::Square, 0.0),
                lfo2: SynthLfo::free(Wave::Square, 13.333333333333334),
                mod_envelope: Adsr { attack: 0.005, decay: 0.45, sustain: 0.52, release: 0.248 },
                bypass: SynthBypass {
                    noise: true,
                    filter: true,
                    lfo1: true,
                    lfo2: true,
                    fm: true,
                    mod_env: true,
                    filter_env: true,
                    ..SynthBypass::default()
                },
                ..base()
            },
        ),
        case(
            "SN",
            7168,
            0.06875,
            SynthPatch {
                osc_freq: [130.8127826502993, 130.8127826502993, 130.8127826502993],
                osc_gain: [0.6, 0.0, 0.0],
                osc_detune: [0.0, 0.0, 0.0],
                osc_wave: [Wave::Triangle, Wave::Sine, Wave::Sine],
                noise_mix: 0.75,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1500.0,
                noise_filter_q: 1.0,
                filter_type: FilterMode::Highpass,
                filter_freq: 800.0,
                filter_q: 2.0,
                filter_env_amount: 0.3,
                drive: 0.2,
                sub_gain: 0.0,
                pan: 0.0,
                peak: 1.416666666666667,
                envelope: Adsr { attack: 0.003, decay: 0.18, sustain: 0.0, release: 0.08 },
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "TOM",
            10624,
            0.06875,
            SynthPatch {
                osc_freq: [65.40639132514966, 65.40639132514966, 130.8127826502993],
                osc_gain: [0.9, 0.2, 0.0],
                osc_detune: [0.0, 0.0, 0.0],
                osc_wave: [Wave::Sine, Wave::Triangle, Wave::Sine],
                noise_mix: 0.05,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 1200.0,
                filter_q: 3.0,
                filter_env_amount: 0.4,
                drive: 0.15,
                sub_gain: 0.2,
                pan: 0.0,
                peak: 0.7727272727272727,
                envelope: Adsr { attack: 0.003, decay: 0.35, sustain: 0.0, release: 0.15 },
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "CHH_SYNTH",
            4352,
            0.06875,
            SynthPatch {
                osc_freq: [523.2511306011972, 523.2511306011972, 130.8127826502993],
                osc_gain: [0.2, 0.2, 0.0],
                osc_detune: [0.0, 350.0, 0.0],
                osc_wave: [Wave::Square, Wave::Square, Wave::Sine],
                noise_mix: 0.8,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 5000.0,
                noise_filter_q: 1.0,
                filter_type: FilterMode::Highpass,
                filter_freq: 6500.0,
                filter_q: 4.0,
                filter_env_amount: 0.1,
                drive: 0.1,
                sub_gain: 0.0,
                pan: 0.0,
                peak: 1.875,
                envelope: Adsr { attack: 0.003, decay: 0.04, sustain: 0.0, release: 0.02 },
                fm_amount: 0.2,
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "OHH_SYNTH",
            10624,
            0.06875,
            SynthPatch {
                osc_freq: [523.2511306011972, 523.2511306011972, 130.8127826502993],
                osc_gain: [0.2, 0.2, 0.0],
                osc_detune: [0.0, 350.0, 0.0],
                osc_wave: [Wave::Square, Wave::Square, Wave::Sine],
                noise_mix: 0.8,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 4500.0,
                noise_filter_q: 1.0,
                filter_type: FilterMode::Highpass,
                filter_freq: 5500.0,
                filter_q: 3.0,
                filter_env_amount: 0.1,
                drive: 0.1,
                sub_gain: 0.0,
                pan: 0.0,
                peak: 1.875,
                envelope: Adsr { attack: 0.003, decay: 0.25, sustain: 0.1, release: 0.15 },
                fm_amount: 0.2,
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "BELL1",
            15360,
            0.06875,
            SynthPatch {
                osc_freq: [261.6255653005986, 523.2511306011972, 130.8127826502993],
                osc_gain: [0.8, 0.5, 0.0],
                osc_detune: [0.0, 3.0, 0.0],
                osc_wave: [Wave::Sine, Wave::Sine, Wave::Sine],
                noise_mix: 0.0,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 4000.0,
                filter_q: 2.5,
                filter_env_amount: 0.3,
                drive: 0.0,
                sub_gain: 0.0,
                pan: 0.0,
                peak: 0.6153846153846154,
                envelope: Adsr { attack: 0.003, decay: 0.7, sustain: 0.0, release: 0.4 },
                fm_amount: 0.6,
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "BELL2",
            15360,
            0.06875,
            SynthPatch {
                osc_freq: [261.6255653005986, 523.2511306011972, 1046.5022612023945],
                osc_gain: [0.7, 0.5, 0.2],
                osc_detune: [0.0, 7.0, -3.0],
                osc_wave: [Wave::Sine, Wave::Sine, Wave::Sine],
                noise_mix: 0.0,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1000.0,
                noise_filter_q: 1.0,
                filter_freq: 5000.0,
                filter_q: 3.0,
                filter_env_amount: 0.35,
                drive: 0.0,
                sub_gain: 0.0,
                pan: 0.0,
                peak: 0.5714285714285715,
                envelope: Adsr { attack: 0.003, decay: 0.9, sustain: 0.05, release: 0.5 },
                fm_amount: 0.4,
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                ..base()
            },
        ),
        case(
            "PIANO_variant",
            15360,
            0.11736111111111111,
            SynthPatch {
                osc_freq: [196.21917397544897, 392.43834795089793, 784.8766959017959],
                osc_gain: [0.7, 0.0, 0.0],
                osc_detune: [0.0, 0.0, -4.0],
                osc_wave: [Wave::Sine, Wave::Sine, Wave::Sine],
                noise_mix: 0.01,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 2000.0,
                noise_filter_q: 1.0,
                filter_freq: 2700.0,
                filter_q: 3.4000000000000004,
                filter_env_amount: 0.1,
                drive: 0.0,
                sub_gain: 0.0,
                pan: 0.5,
                peak: 0.6071428571428572,
                envelope: Adsr { attack: 0.003, decay: 0.66, sustain: 0.18, release: 0.338 },
                lfo1: SynthLfo::free(Wave::Square, 0.0),
                lfo2: SynthLfo::free(Wave::Square, 13.333333333333334),
                mod_envelope: Adsr { attack: 0.005, decay: 0.45, sustain: 0.52, release: 0.248 },
                bypass: SynthBypass {
                    noise: true,
                    filter: true,
                    lfo1: true,
                    lfo2: true,
                    fm: true,
                    mod_env: true,
                    filter_env: true,
                    ..SynthBypass::default()
                },
                ..base()
            },
        ),
        case(
            "BASS1_low",
            7552,
            0.05625,
            SynthPatch {
                osc_freq: [65.40639132514966, 16.351597831287414, 16.351597831287414],
                osc_gain: [0.67, 0.63, 0.0],
                osc_detune: [0.0, 8.0, 0.0],
                osc_wave: [Wave::Square, Wave::Sawtooth, Wave::Sine],
                noise_mix: 0.02,
                noise_filter_type: FilterMode::Highpass,
                noise_filter_freq: 1500.0,
                noise_filter_q: 1.0,
                pan: -0.7,
                peak: 0.2980769230769231,
                lfo1: SynthLfo::free(Wave::Sine, 0.5),
                mod_envelope: Adsr { attack: 0.005, decay: 0.12, sustain: 0.0, release: 0.1 },
                matrix: lfo_routes(&[(MatrixSource::Lfo1, MatrixTarget::FilterFreq, 0.1)]),
                ..base()
            },
        ),
        case(
            "busy_0",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sine, 3.0),
                lfo2: SynthLfo::free(Wave::Sawtooth, 13.333333333333334),
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::FilterFreq, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Osc1Octave, 0.5),
                ]),
                ..base()
            },
        ),
        case(
            "busy_1",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Triangle, 4.0),
                lfo2: SynthLfo::free(Wave::Square, 13.333333333333334),
                fm_amount: 0.1,
                fm_algorithm: 1.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc1Octave, OCTAVE_WOBBLE),
                    (MatrixSource::Lfo2, MatrixTarget::Osc2Gain, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FilterOpen, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_2",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sawtooth, 5.0),
                lfo2: SynthLfo::free(Wave::Random, 13.333333333333334),
                fm_amount: 0.2,
                fm_algorithm: 2.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc2Octave, OCTAVE_WOBBLE),
                    (MatrixSource::Lfo2, MatrixTarget::Osc2Detune, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Pitch, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_3",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Square, 6.0),
                lfo2: SynthLfo::free(Wave::Sine, 13.333333333333334),
                fm_amount: 0.30000000000000004,
                fm_algorithm: 3.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc3Octave, OCTAVE_WOBBLE),
                    (MatrixSource::Lfo2, MatrixTarget::Osc2Octave, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FmBoost, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_4",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Random, 7.0),
                lfo2: SynthLfo::free(Wave::Triangle, 13.333333333333334),
                fm_algorithm: 4.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Volume, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Osc3Gain, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Shape, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_5",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sine, 8.0),
                lfo2: SynthLfo::free(Wave::Sawtooth, 13.333333333333334),
                fm_amount: 0.1,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc1Gain, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Osc3Detune, 0.5),
                ]),
                ..base()
            },
        ),
        case(
            "busy_6",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Triangle, 9.0),
                lfo2: SynthLfo::free(Wave::Square, 13.333333333333334),
                fm_amount: 0.2,
                fm_algorithm: 1.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc1Detune, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Osc3Octave, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FilterOpen, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_7",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sawtooth, 10.0),
                lfo2: SynthLfo::free(Wave::Random, 13.333333333333334),
                fm_amount: 0.30000000000000004,
                fm_algorithm: 2.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc1Octave, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::FilterFreq, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Pitch, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_8",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Square, 11.0),
                lfo2: SynthLfo::free(Wave::Sine, 13.333333333333334),
                fm_algorithm: 3.0,
                fm_amount: 0.2,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc2Gain, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::FilterEnvAmount, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FmBoost, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_9",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Random, 12.0),
                lfo2: SynthLfo::free(Wave::Triangle, 13.333333333333334),
                fm_amount: 0.1,
                fm_algorithm: 4.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc2Detune, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::FilterQ, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Shape, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_10",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sine, 13.0),
                lfo2: SynthLfo::free(Wave::Sawtooth, 13.333333333333334),
                fm_amount: 0.2,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc2Octave, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::NoiseMix, 0.5),
                ]),
                ..base()
            },
        ),
        case(
            "busy_11",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Triangle, 14.0),
                lfo2: SynthLfo::free(Wave::Square, 13.333333333333334),
                fm_amount: 0.30000000000000004,
                fm_algorithm: 1.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc3Gain, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::SubGain, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FilterOpen, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_12",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sawtooth, 15.0),
                lfo2: SynthLfo::free(Wave::Random, 13.333333333333334),
                fm_algorithm: 2.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc3Detune, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::PitchEnvAmount, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Pitch, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_13",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Square, 16.0),
                lfo2: SynthLfo::free(Wave::Sine, 13.333333333333334),
                fm_amount: 0.1,
                fm_algorithm: 3.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Osc3Octave, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Drive, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FmBoost, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_14",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Random, 17.0),
                lfo2: SynthLfo::free(Wave::Triangle, 13.333333333333334),
                fm_amount: 0.2,
                fm_algorithm: 4.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::FilterFreq, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::NoiseFilterFreq, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Shape, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_15",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sine, 18.0),
                lfo2: SynthLfo::free(Wave::Sawtooth, 13.333333333333334),
                fm_amount: 0.30000000000000004,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::FilterEnvAmount, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::NoiseFilterQ, 0.5),
                ]),
                ..base()
            },
        ),
        case(
            "busy_16",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Triangle, 19.0),
                lfo2: SynthLfo::free(Wave::Square, 13.333333333333334),
                fm_algorithm: 1.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::FilterQ, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::FmAmount, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FilterOpen, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_17",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sawtooth, 20.0),
                lfo2: SynthLfo::free(Wave::Random, 13.333333333333334),
                fm_amount: 0.1,
                fm_algorithm: 2.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::NoiseMix, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::FmAlgorithm, 1.0),
                    (MatrixSource::ModEnvelope, MatrixTarget::Pitch, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_18",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Square, 21.0),
                lfo2: SynthLfo::free(Wave::Sine, 13.333333333333334),
                fm_amount: 0.2,
                fm_algorithm: 3.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::SubGain, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::EnvAttack, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FmBoost, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_19",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Random, 22.0),
                lfo2: SynthLfo::free(Wave::Triangle, 13.333333333333334),
                fm_amount: 0.30000000000000004,
                fm_algorithm: 4.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::PitchEnvAmount, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::EnvDecay, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Shape, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_20",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sine, 23.0),
                lfo2: SynthLfo::free(Wave::Sawtooth, 13.333333333333334),
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::Drive, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::EnvSustain, 0.5),
                ]),
                ..base()
            },
        ),
        case(
            "busy_21",
            3072,
            0.03,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Triangle, 24.0),
                lfo2: SynthLfo::free(Wave::Square, 13.333333333333334),
                fm_amount: 0.1,
                fm_algorithm: 1.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::NoiseFilterFreq, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::EnvRelease, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FilterOpen, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_22",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sawtooth, 25.0),
                lfo2: SynthLfo::free(Wave::Random, 13.333333333333334),
                fm_amount: 0.2,
                fm_algorithm: 2.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::NoiseFilterQ, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::ModEnvAttack, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Pitch, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_23",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Square, 26.0),
                lfo2: SynthLfo::free(Wave::Sine, 13.333333333333334),
                fm_amount: 0.30000000000000004,
                fm_algorithm: 3.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::FmAmount, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::ModEnvDecay, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FmBoost, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_24",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Random, 27.0),
                lfo2: SynthLfo::free(Wave::Triangle, 13.333333333333334),
                fm_algorithm: 4.0,
                fm_amount: 0.2,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::FmAlgorithm, -1.0),
                    (MatrixSource::Lfo2, MatrixTarget::ModEnvSustain, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Shape, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_25",
            3072,
            0.03,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sine, 28.0),
                lfo2: SynthLfo::free(Wave::Sawtooth, 13.333333333333334),
                fm_amount: 0.1,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::EnvAttack, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::ModEnvRelease, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FilterOpen, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_26",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Triangle, 29.0),
                lfo2: SynthLfo::free(Wave::Square, 13.333333333333334),
                fm_amount: 0.2,
                fm_algorithm: 1.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::EnvDecay, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::FilterFreq, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FilterOpen, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_27",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sawtooth, 30.0),
                lfo2: SynthLfo::free(Wave::Random, 13.333333333333334),
                fm_amount: 0.30000000000000004,
                fm_algorithm: 2.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::EnvSustain, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Osc1Octave, 0.5 * 1000.0 / 1200.0),
                    (MatrixSource::ModEnvelope, MatrixTarget::Pitch, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_28",
            3072,
            0.03,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Square, 31.0),
                lfo2: SynthLfo::free(Wave::Sine, 13.333333333333334),
                fm_algorithm: 3.0,
                fm_amount: 0.2,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::EnvRelease, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Osc2Octave, 0.5 * 1000.0 / 1200.0),
                    (MatrixSource::ModEnvelope, MatrixTarget::FmBoost, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_29",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Random, 32.0),
                lfo2: SynthLfo::free(Wave::Triangle, 13.333333333333334),
                fm_amount: 0.1,
                fm_algorithm: 4.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::ModEnvAttack, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Osc3Octave, 0.5 * 1000.0 / 1200.0),
                    (MatrixSource::ModEnvelope, MatrixTarget::Shape, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_30",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sine, 33.0),
                lfo2: SynthLfo::free(Wave::Sawtooth, 13.333333333333334),
                fm_amount: 0.2,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::ModEnvDecay, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Volume, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FilterOpen, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_31",
            3072,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Triangle, 34.0),
                lfo2: SynthLfo::free(Wave::Square, 13.333333333333334),
                fm_amount: 0.30000000000000004,
                fm_algorithm: 1.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::ModEnvSustain, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Osc1Gain, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::FilterOpen, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "busy_32",
            3072,
            0.03,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sawtooth, 35.0),
                lfo2: SynthLfo::free(Wave::Random, 13.333333333333334),
                fm_algorithm: 2.0,
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::ModEnvRelease, 0.3),
                    (MatrixSource::Lfo2, MatrixTarget::Osc1Detune, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Pitch, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "bypassed",
            8704,
            0.08125,
            SynthPatch {
                lfo1: SynthLfo::free(Wave::Sine, 2.0),
                fm_amount: 0.3,
                fm_algorithm: 1.0,
                bypass: SynthBypass {
                    noise: true,
                    filter: true,
                    lfo1: true,
                    fm: true,
                    mod_env: true,
                    filter_env: true,
                    ..SynthBypass::default()
                },
                matrix: lfo_routes(&[
                    (MatrixSource::Lfo1, MatrixTarget::FilterFreq, 0.5),
                    (MatrixSource::ModEnvelope, MatrixTarget::Pitch, 1.0),
                ]),
                ..base()
            },
        ),
        case(
            "no_env",
            8704,
            0.08125,
            SynthPatch {
                filter_type: FilterMode::Notch,
                filter_freq: 9000.0,
                filter_q: 0.5,
                drive: 0.0,
                bypass: SynthBypass { env: true, ..SynthBypass::default() },
                ..base()
            },
        ),
        case("warm_filter", 8704, 0.08125, SynthPatch { is_filter_warm: true, filter_q: 14.0, drive: 0.0, ..base() }),
        case(
            "warm_filter_steep",
            8704,
            0.08125,
            SynthPatch { is_filter_warm: true, filter_slope: FilterSlope::Db24, filter_q: 24.0, ..base() },
        ),
    ]
}
