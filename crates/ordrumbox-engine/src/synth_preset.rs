//! Synth presets (`assets/data/synth_presets.json`) and the patch a note
//! plays with.
//!
//! Presets are free-form JSON, read leniently: a number or a numeric string,
//! else the default; a flag on only when `true`; an unknown enum name 0.

use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::num::clamp;
use ordrumbox_core::{FilterType, Issue, refusal};
use ordrumbox_dsp::SynthPatch;
use ordrumbox_dsp::lfo::Wave;
use ordrumbox_dsp::slope::{FilterMode, FilterSlope};
use ordrumbox_dsp::synth::patch::{
    Adsr, Filter2, Filter2Routing, FilterEnv, FilterEnvCurve, MATRIX_SIZE, MatrixRoute, MatrixSource, MatrixTarget,
    NoiseMode, PITCH_ENV_DECAY_DEFAULT, PitchEnv, SynthBypass, SynthLfo, VoiceMode,
};
use ordrumbox_dsp::synth::{FM_ALGORITHM_MAX, MAX_PITCH_ENV_SEMITONES, MAX_UNISON};

pub mod legacy_modulation;
mod patch;
pub mod tags;

pub use patch::{
    BYPASS_FLAGS, SynthNote, bypass_flag, filter_adsr_default, is_flagged, matrix_target_named, note_seconds,
    sync_to_hz, synth_patch,
};
pub(crate) use patch::{amp_adsr, filter_mode, filter2_routing};

/// The lowest pitch ratio a note plays at: none at 0 or below.
const MIN_NOTE_RATIO: f64 = 0.0001;
/// The synth's level against a kit sample's: −3 dB, the peak a kit sample is
/// normalised to ([`crate::kit::KIT_PEAK_DB`]), so a synth note at full
/// velocity peaks where a sample does.
const SYNTH_TRIM: f64 = ordrumbox_dsp::PEAK_GAIN;

/// The oscillator waves, by code.
pub const WAVES: [&str; 19] = ordrumbox_dsp::lfo::WAVE_NAMES;
/// The LFO waves, by code: the first ones of [`WAVES`], those with no width.
pub const LFO_WAVES: [&str; 5] = ordrumbox_dsp::lfo::LFO_WAVE_NAMES;
/// The filter types, by code (a strip's and a synth voice's filter mode):
/// the track filter's but its bypass.
pub const FILTER_TYPES: [&str; 4] =
    [FilterType::Lowpass.name(), FilterType::Highpass.name(), FilterType::Bandpass.name(), FilterType::Notch.name()];
/// The sub-oscillator's waves (`vco1.subWave`), by code: the three of [`WAVES`] it plays.
pub const SUB_WAVES: [&str; 3] = ["sine", "triangle", "square"];
const SUB_WAVE_CHOICES: [Wave; 3] = [Wave::Sine, Wave::Triangle, Wave::Square];
/// How the filter envelope moves the cutoff (`filterEnv.curve`), by code: in Hz, or in octaves.
pub const FILTER_ENV_CURVES: [&str; 2] = ["linear", "octaves"];
/// The noise's modes, by code: white, the console's long and short shift register.
pub const NOISE_MODES: [&str; 3] = ["white", "long", "short"];
/// The clock rate of the console noise, Hz: its range, and what a preset without one gets.
pub const NOISE_RATE_RANGE: (f64, f64) = (100.0, 32_000.0);
/// The oscillators' groups, in order.
pub const OSCILLATORS: [&str; 3] = ["vco1", "vco2", "vco3"];
/// The octaves an oscillator is tuned by.
pub const OCTAVE_RANGE: (f64, f64) = (-4.0, 4.0);
/// The widest a unison spreads its layers, cents each way.
pub const UNISON_DETUNE_MAX: f64 = 100.0;
/// The master volume of a preset that gives none.
pub const MASTER_VOLUME_DEFAULT: f64 = 0.8;
/// What oscillator 2 restarts its cycle with (`vco2.sync`), by code: nothing, or oscillator 1.
pub const OSC2_SYNCS: [&str; 2] = [SYNC_OFF, OSC2_SYNC_VCO1];
/// Oscillator 2's `sync` when it restarts with oscillator 1.
pub const OSC2_SYNC_VCO1: &str = "vco1";
/// The pitch envelope's offset, semitones: its range.
pub const PITCH_ENV_AMOUNT_RANGE: (f64, f64) = (-MAX_PITCH_ENV_SEMITONES, MAX_PITCH_ENV_SEMITONES);
/// The pitch envelope's decay, seconds: its range.
pub const PITCH_ENV_DECAY_RANGE: (f64, f64) = (0.005, 1.0);
/// The longest attack of an envelope.
pub const ATTACK_MAX_SECONDS: f64 = 2.0;
/// The longest decay of an envelope.
pub const DECAY_MAX_SECONDS: f64 = 4.0;
/// The longest release of an envelope.
pub const RELEASE_MAX_SECONDS: f64 = 4.0;
/// The fastest LFO.
pub const LFO_FREQ_MAX_HZ: f64 = 100.0;
/// The longest an LFO takes to fade in.
pub const LFO_DELAY_MAX_SECONDS: f64 = 4.0;
/// How a track's notes share a voice (`voice.mode`), by code.
pub const VOICE_MODES: [&str; 3] = ["poly", "mono", "legato"];
/// The longest glide.
pub const GLIDE_MAX_SECONDS: f64 = 2.0;
/// How much louder a note at full velocity plays at full accent: half again.
const ACCENT_LEVEL: f64 = 0.5;
/// A note above this velocity, once the mix is normalised, plays louder by [`VELOCITY_ACCENT`].
const ACCENT_VELOCITY: f64 = 0.5;
const VELOCITY_ACCENT: f64 = 1.25;
/// A mix quieter than this is not normalised: it would be raised without bound.
const MIN_MIX_GAIN: f64 = 0.001;
/// The second filter a preset turns on without saying more: a highpass,
pub const FILTER2_TYPE_DEFAULT: &str = "highpass";
/// at 100 Hz,
pub const FILTER2_FREQ_DEFAULT: f64 = 100.0;
/// with this Q.
pub const FILTER2_Q_DEFAULT: f64 = 0.7;
/// Where the second filter sits (`filter2.routing`), by code: after the first, or beside it.
pub const FILTER2_ROUTINGS: [&str; 2] = ["serial", "parallel"];
/// The balance of the two filters in parallel a preset that does not set it plays with: both at full level.
pub const FILTER2_BALANCE_DEFAULT: f64 = 0.5;
/// The stages of the filter envelope's own ADSR (`filterEnv.<stage>`).
pub const FILTER_ENV_STAGES: [&str; 4] = ["attack", "decay", "sustain", "release"];
/// The semitones an oscillator is tuned by, on top of its octave.
pub const SEMITONE_RANGE: (f64, f64) = (-12.0, 12.0);
/// What an empty line of the matrix reads, and modulates.
pub const MATRIX_SOURCE_OFF: &str = "off";
/// The matrix sources named where a rule needs them: the two LFOs, the modulation envelope.
pub const MATRIX_SOURCE_LFO1: &str = "lfo1";
pub const MATRIX_SOURCE_LFO2: &str = "lfo2";
pub const MATRIX_SOURCE_MOD_ENV: &str = "modEnv";
/// What a line of a preset's `matrix` reads, by code, in the order of [`MatrixSource::ALL`].
pub const MATRIX_SOURCES: [&str; 8] = [
    MATRIX_SOURCE_OFF,
    MATRIX_SOURCE_LFO1,
    MATRIX_SOURCE_LFO2,
    "env",
    MATRIX_SOURCE_MOD_ENV,
    "velocity",
    "key",
    "random",
];
pub const MATRIX_TARGET_OFF: &str = MATRIX_TARGETS[0].0;

/// A field of a line of a preset's `matrix`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixField {
    Source,
    Target,
    Amount,
}

/// Whether line `n` (1 to [`MATRIX_SIZE`]) of a preset's `matrix` group is
/// in use: it has a source or a target (an absent key is none). The editor
/// lists the lines in use, and a new route takes the first other one.
#[must_use]
pub fn is_matrix_line_used(matrix: &Object, n: usize) -> bool {
    let field = |field: MatrixField, off: &str| {
        matrix.get(&field.key(n)).and_then(Value::as_str).is_some_and(|value| value != off)
    };
    field(MatrixField::Source, MATRIX_SOURCE_OFF) || field(MatrixField::Target, MATRIX_TARGET_OFF)
}

impl MatrixField {
    /// The key of this field of line `n` (1 to [`MATRIX_SIZE`]) in a preset's `matrix`: `source3`.
    #[must_use]
    pub fn key(self, n: usize) -> String {
        let name = match self {
            Self::Source => "source",
            Self::Target => "target",
            Self::Amount => "amount",
        };
        format!("{name}{n}")
    }

    /// Its path in a preset: `matrix.source3`.
    #[must_use]
    pub fn path(self, n: usize) -> String {
        format!("matrix.{}", self.key(n))
    }
}

/// The targets of a line of the matrix by their name in a preset (two names for the
/// filter envelope amount; older names: [`legacy_modulation`]).
const MATRIX_TARGETS: [(&str, MatrixTarget); 43] = [
    ("NOT", MatrixTarget::Off),
    ("masterVolume", MatrixTarget::Volume),
    ("vco1.gain", MatrixTarget::Osc1Gain),
    ("vco1.detune", MatrixTarget::Osc1Detune),
    ("vco1.octave", MatrixTarget::Osc1Octave),
    ("vco2.gain", MatrixTarget::Osc2Gain),
    ("vco2.detune", MatrixTarget::Osc2Detune),
    ("vco2.octave", MatrixTarget::Osc2Octave),
    ("vco3.gain", MatrixTarget::Osc3Gain),
    ("vco3.detune", MatrixTarget::Osc3Detune),
    ("vco3.octave", MatrixTarget::Osc3Octave),
    ("filter.freq", MatrixTarget::FilterFreq),
    ("filter.filterEnvelopeAmount", MatrixTarget::FilterEnvAmount),
    ("filterEnv.filterEnvelopeAmount", MatrixTarget::FilterEnvAmount),
    ("filter.Q", MatrixTarget::FilterQ),
    ("noise.mix", MatrixTarget::NoiseMix),
    ("subGain", MatrixTarget::SubGain),
    ("filter.drive", MatrixTarget::Drive),
    ("noise.filterFreq", MatrixTarget::NoiseFilterFreq),
    ("noise.filterQ", MatrixTarget::NoiseFilterQ),
    ("fm.amount", MatrixTarget::FmAmount),
    ("fm.algo", MatrixTarget::FmAlgorithm),
    ("envelope.attack", MatrixTarget::EnvAttack),
    ("envelope.decay", MatrixTarget::EnvDecay),
    ("envelope.sustain", MatrixTarget::EnvSustain),
    ("envelope.release", MatrixTarget::EnvRelease),
    ("modEnvelope.attack", MatrixTarget::ModEnvAttack),
    ("modEnvelope.decay", MatrixTarget::ModEnvDecay),
    ("modEnvelope.sustain", MatrixTarget::ModEnvSustain),
    ("modEnvelope.release", MatrixTarget::ModEnvRelease),
    ("vco1.width", MatrixTarget::Osc1Width),
    ("vco2.width", MatrixTarget::Osc2Width),
    ("vco3.width", MatrixTarget::Osc3Width),
    ("noise.rate", MatrixTarget::NoiseRate),
    ("pitchEnv.amount", MatrixTarget::PitchEnvAmount),
    ("pitchEnv.decay", MatrixTarget::PitchEnvDecay),
    ("vco2.ring", MatrixTarget::Osc2Ring),
    ("filter.open", MatrixTarget::FilterOpen),
    ("pitch", MatrixTarget::Pitch),
    ("fm.boost", MatrixTarget::FmBoost),
    ("shape", MatrixTarget::Shape),
    ("filter2.freq", MatrixTarget::Filter2Freq),
    ("filter2.balance", MatrixTarget::Filter2Balance),
];

/// The targets that are no control of the editor but an effect on several:
/// open the filter, the pitch of the three oscillators, more FM, the shape.
pub const EFFECT_TARGETS: [&str; 4] = ["filter.open", "pitch", "fm.boost", "shape"];
/// An LFO's `sync` when it runs at its own rate.
pub const SYNC_OFF: &str = "off";
/// The cycles an LFO synced to each note value makes in a beat.
const SYNC_NOTE_HZ: [(&str, f64); 7] = [
    ("1/1", 0.25),
    ("1/2", 0.5),
    ("1/4", 1.0),
    ("1/8", 2.0),
    ("1/16", 4.0),
    ("1/8T", (2.0 * 2.0) / 3.0),
    ("1/16T", (4.0 * 2.0) / 3.0),
];

/// Every preset by key (`synth_presets.json` is an object of presets).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SynthPresets(Object);

impl SynthPresets {
    /// Read a presets file; anything but an object is an error.
    pub fn from_json(value: &Value) -> Result<Self, String> {
        value.as_object().cloned().map(Self).ok_or_else(|| "not an object of presets".to_owned())
    }

    /// What of the presets a patch cannot read, and plays as its default
    /// instead: a preset that is not an object, a group of one that is not
    /// an object, a value in a group that is not a number, text or yes/no,
    /// a level that is not a number, an older LFO or modulation envelope
    /// target the matrix has no free line for.
    #[must_use]
    pub fn issues(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        for (key, preset) in self.iter() {
            let Some(preset) = preset.as_object() else {
                issues.push(Issue::new(key, format!("not an object ({}), plays as the defaults", preset.to_json())));
                continue;
            };
            for (name, value) in preset.iter() {
                let at = format!("{key}.{name}");
                if PRESET_GROUPS.contains(&name) {
                    group_issues(value, &at, &mut issues);
                } else if PRESET_NUMBERS.contains(&name) && value.to_number().is_none() {
                    issues.push(Issue::new(at, refusal(value)));
                }
            }
            let mut upgraded = preset.clone();
            legacy_modulation::upgrade(&mut upgraded);
            for group in legacy_modulation::stranded(&upgraded) {
                let text = "no free line in the matrix for this target: not played";
                issues.push(Issue::new(format!("{key}.{group}.target"), text.to_owned()));
            }
        }
        issues
    }

    /// Preset `key`, if there is one.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    /// How many presets there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Each preset with its key, in file order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter()
    }

    /// The presets as the object of a file, by key.
    #[must_use]
    pub const fn as_object(&self) -> &Object {
        &self.0
    }

    /// Preset keys, in file order.
    #[must_use]
    pub fn keys(&self) -> Vec<&str> {
        self.0.iter().map(|(k, _)| k).collect()
    }

    /// Whether there is no preset.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Set preset `key` (a new key goes last).
    pub fn set(&mut self, key: &str, preset: Value) {
        self.0.insert(key, preset);
    }

    /// Remove preset `key`; it, if there was one.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        self.0.remove(key)
    }

    /// Add the presets of `other` this one does not hold, leaving its own as they are.
    pub fn add_missing(&mut self, other: &Self) {
        for (key, preset) in other.iter() {
            if self.get(key).is_none() {
                self.set(key, preset.clone());
            }
        }
    }

    /// The presets as `synth_presets.json` holds them.
    #[must_use]
    pub fn to_json(&self) -> Value {
        Value::Object(self.0.clone())
    }
}

/// The keys of a preset that hold a group of settings (an object).
const PRESET_GROUPS: [&str; 16] = [
    "vco1",
    "vco2",
    "vco3",
    "noise",
    "filter",
    "filterEnv",
    "envelope",
    "modEnvelope",
    "pitchEnv",
    "fm",
    "unison",
    "lfo",
    "lfo2",
    "matrix",
    "filter2",
    "voice",
];
/// The keys of a preset that hold one number (`pitchPunch`: an older one,
/// read as the pitch envelope).
const PRESET_NUMBERS: [&str; 3] = ["pitchPunch", "subGain", "masterVolume"];

/// Report group `value` of a preset at `at` when it is not an object, or a
/// value of it no setting reads (a list, an object, `null`).
fn group_issues(value: &Value, at: &str, issues: &mut Vec<Issue>) {
    let Some(group) = value.as_object() else {
        issues.push(Issue::new(at, refusal(value)));
        return;
    };
    for (name, value) in group.iter() {
        if matches!(value, Value::Array(_) | Value::Object(_) | Value::Null) {
            issues.push(Issue::new(format!("{at}.{name}"), refusal(value)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::json;
    use ordrumbox_dsp::synth::patch::NOISE_RATE_DEFAULT;

    /// A note at `ratio` and `velocity`, in the centre, at 120 bpm.
    fn centred_note(ratio: f64, velocity: f64) -> SynthNote {
        SynthNote { ratio, velocity, pan: 0.0, bpm: 120.0 }
    }

    #[test]
    fn the_sub_waves_are_named_as_the_oscillators_are() {
        for (name, wave) in SUB_WAVES.iter().zip(SUB_WAVE_CHOICES) {
            assert_eq!(WAVES[usize::from(wave.code())], *name);
        }
    }

    #[test]
    fn a_level_outside_its_control_is_brought_inside() {
        let patch = synth_patch(
            &json::parse(
                r#"{"masterVolume":1e308,"subGain":-3,"vco1":{"gain":2},"vco2":{"gain":-1e308},"noise":{"mix":7}}"#,
            )
            .unwrap(),
            centred_note(1.0, 0.4),
        );
        assert_eq!((patch.osc_gain, patch.noise_mix, patch.sub_gain), ([1.0, 0.0, 0.0], 1.0, 0.0));
        // All noise at full mix: the note's velocity at a master volume of 1, trimmed.
        assert!((patch.peak - 0.4 * SYNTH_TRIM).abs() < 1e-12, "{}", patch.peak);
    }

    #[test]
    fn missing_sections_fall_back() {
        let patch = synth_patch(
            &json::parse(r#"{"vco1":{"gain":0.5,"wave":"square","octave":-1}}"#).unwrap(),
            centred_note(2.0, 0.8),
        );
        assert_eq!(patch.osc_freq, [ordrumbox_dsp::C3_HZ, 0.0, 0.0]);
        assert_eq!(patch.osc_wave, [Wave::Square, Wave::Sine, Wave::Sine]);
        // 0.8 / 0.5 = 1.6, accented (×1.25), master volume 0.8, trimmed.
        assert!((patch.peak - 1.6 * 0.8 * 1.25 * SYNTH_TRIM).abs() < 1e-12);
        assert_eq!(patch.envelope, Adsr { attack: 0.01, decay: 0.1, sustain: 0.7, release: 0.1 });
    }

    #[test]
    fn the_chip_controls_are_read_and_bounded() {
        let note = centred_note(1.0, 0.5);
        let patch = synth_patch(
            &json::parse(
                r#"{"vco1":{"wave":"square","width":0.125},"vco2":{"width":9},"noise":{"mode":"short","rate":1}}"#,
            )
            .unwrap(),
            note,
        );
        assert_eq!(patch.osc_width, [0.125, 1.0, 0.5]);
        assert_eq!((patch.noise_mode, patch.noise_rate), (NoiseMode::Short, NOISE_RATE_RANGE.0));
        let plain = synth_patch(&json::parse("{}").unwrap(), note);
        assert_eq!((plain.noise_mode, plain.noise_rate), (NoiseMode::White, NOISE_RATE_DEFAULT));
    }

    #[test]
    fn the_pitch_envelope_ring_and_sync_are_read_and_bounded() {
        let note = centred_note(1.0, 0.5);
        let patch = synth_patch(
            &json::parse(r#"{"pitchEnv":{"amount":-99,"decay":0},"vco2":{"ring":0.25,"sync":"vco1"}}"#).unwrap(),
            note,
        );
        assert_eq!(patch.pitch_env, PitchEnv { amount: -MAX_PITCH_ENV_SEMITONES, decay: PITCH_ENV_DECAY_RANGE.0 });
        assert_eq!((patch.ring, patch.is_osc2_synced), (0.25, true));
        let plain = synth_patch(&json::parse(r#"{"vco2":{"sync":"nope"}}"#).unwrap(), note);
        assert_eq!(plain.pitch_env, PitchEnv { amount: 0.0, decay: PITCH_ENV_DECAY_DEFAULT });
        assert_eq!((plain.ring, plain.is_osc2_synced), (0.0, false));
        // Bypassed, it is kept for when it is switched back on: the voice skips it.
        let preset = r#"{"pitchEnv":{"amount":12,"decay":0.2},"bypassPitchEnv":true}"#;
        let bypassed = synth_patch(&json::parse(preset).unwrap(), note);
        assert_eq!(bypassed.pitch_env, PitchEnv { amount: 12.0, decay: 0.2 });
        assert!(bypassed.bypass.pitch_env);
    }

    #[test]
    fn what_a_patch_cannot_read_is_said() {
        let text = r#"{"ok":{"vco1":{"wave":"saw","gain":0.5},"subGain":"0.2"},"flat":3,
            "odd":{"filter":[1],"noise":{"mix":null},"masterVolume":"loud","style":"x"}}"#;
        let presets = SynthPresets::from_json(&json::parse(text).unwrap()).unwrap();
        let at: Vec<String> = presets.issues().into_iter().map(|i| i.at).collect();
        assert_eq!(at, ["flat", "odd.filter", "odd.noise.mix", "odd.masterVolume"]);
    }

    #[test]
    fn add_missing_keeps_what_is_there() {
        let presets = |text: &str| SynthPresets::from_json(&json::parse(text).unwrap()).unwrap();
        let mut saved = presets(r#"{"A":{"masterVolume":0.1}}"#);
        saved.add_missing(&presets(r#"{"A":{"masterVolume":0.9},"B":{"masterVolume":0.5}}"#));
        assert_eq!(saved, presets(r#"{"A":{"masterVolume":0.1},"B":{"masterVolume":0.5}}"#));
    }

    #[test]
    fn the_level_counts_the_noise_in_the_mix() {
        let velocity = |preset: &str| synth_patch(&json::parse(preset).unwrap(), centred_note(1.0, 0.8)).peak;
        // Oscillators at 0.4 for 20% of the mix, noise for 80%: 0.88 in all.
        let noisy = velocity(r#"{"masterVolume":1,"vco1":{"gain":0.4},"noise":{"mix":0.8}}"#);
        assert!((noisy - 0.8 / 0.88 * 1.25 * SYNTH_TRIM).abs() < 1e-12, "{noisy}");
        // Bypassed, the noise is not in the mix.
        let bypassed = velocity(r#"{"masterVolume":1,"vco1":{"gain":0.4},"noise":{"mix":0.8},"bypassNoise":true}"#);
        assert!((bypassed - 0.8 / 0.4 * 1.25 * SYNTH_TRIM).abs() < 1e-12, "{bypassed}");
    }

    #[test]
    fn the_shaped_waves_are_an_oscillator_s_not_an_lfo_s() {
        let preset = json::parse(
            r#"{"vco1":{"wave":"fold"},"vco2":{"wave":"warp"},"vco3":{"wave":"skew"},"lfo":{"wave":"fold"}}"#,
        )
        .unwrap();
        let patch = synth_patch(&preset, SynthNote { bpm: 90.0, ..centred_note(1.0, 0.5) });
        assert_eq!(patch.osc_wave, [Wave::Fold, Wave::Warp, Wave::Skew]);
        assert_eq!(patch.lfo1.wave, Wave::default());
    }

    #[test]
    fn lfo_sync_and_targets() {
        let preset = json::parse(
            r#"{"lfo":{"target":"filter.Q","depth":0.3,"wave":"random","freq":3,"sync":"1/8"},"lfo2":{"target":"x"}}"#,
        )
        .unwrap();
        let patch = synth_patch(&preset, SynthNote { bpm: 90.0, ..centred_note(1.0, 0.5) });
        assert_eq!((patch.lfo1.wave, patch.lfo1.freq), (Wave::Random, 3.0));
        // An older LFO target is a line of the matrix; one without depth plays nothing.
        let mut routes = [MatrixRoute::default(); MATRIX_SIZE];
        routes[0] = MatrixRoute { source: MatrixSource::Lfo1, target: MatrixTarget::FilterQ, amount: 0.3 };
        assert_eq!(patch.matrix, routes);
        assert_eq!(note_seconds(120.0, 4), 0.125);
    }

    #[test]
    fn the_filter_envelope_filter_2_and_voice_are_read() {
        let note = centred_note(1.0, 0.5);
        let read = |text: &str| synth_patch(&json::parse(text).unwrap(), note);
        let plain = read(r#"{"envelope":{"attack":0.02,"decay":0.3,"release":0.4}}"#);
        assert_eq!(plain.filter_env, FilterEnv::default());
        assert_eq!(plain.sub_wave, Wave::Sine);
        assert_eq!((plain.filter2, plain.voice_mode, plain.glide_seconds), (None, VoiceMode::Poly, 0.0));
        // One stage set: the others from the amplitude envelope, no sustain.
        let own = read(
            r#"{"envelope":{"attack":0.02,"decay":0.3,"release":0.4},"filterEnv":{"sustain":0.6,"invert":true,"curve":"octaves"},"vco1":{"subWave":"square"}}"#,
        );
        let adsr = Adsr { attack: 0.02, decay: 0.3, sustain: 0.6, release: 0.4 };
        assert_eq!(own.filter_env, FilterEnv { adsr: Some(adsr), is_inverted: true, curve: FilterEnvCurve::Octaves });
        assert_eq!(own.sub_wave, Wave::Square);
        let second = read(r#"{"filter2":{"freq":2000},"voice":{"mode":"legato","glide":9}}"#);
        let serial = Filter2 {
            mode: FilterMode::Highpass,
            freq: 2000.0,
            q: FILTER2_Q_DEFAULT,
            routing: Filter2Routing::Serial,
            balance: FILTER2_BALANCE_DEFAULT,
        };
        assert_eq!(second.filter2, Some(serial));
        let beside = read(r#"{"filter2":{"routing":"parallel","balance":3}}"#).filter2;
        assert_eq!(beside.map(|f| (f.routing, f.balance)), Some((Filter2Routing::Parallel, 1.0)));
        assert_eq!((second.voice_mode, second.glide_seconds), (VoiceMode::Legato, GLIDE_MAX_SECONDS));
        assert_eq!(read(r#"{"filter2":{},"bypassFilter2":true}"#).filter2, None);
        let lfo = read(r#"{"lfo":{"delay":0.5,"retrigger":true}}"#).lfo1;
        assert_eq!((lfo.delay_seconds, lfo.is_retriggered), (0.5, true));
    }

    #[test]
    fn a_preset_sets_its_phases_and_its_sub() {
        let read = |text: &str| {
            synth_patch(&json::parse(text).unwrap(), SynthNote { ratio: 1.0, velocity: 0.8, pan: 0.0, bpm: 120.0 })
        };
        let plain = read("{}");
        assert_eq!((plain.osc_phase, plain.is_phase_restarted), ([0.0; 3], false));
        assert_eq!((plain.sub_octave, plain.is_sub_direct), (-1.0, false));
        let set = read(r#"{"phase":{"vco2":0.5,"vco3":7,"restart":true},"sub":{"octave":0,"direct":true}}"#);
        assert_eq!((set.osc_phase, set.is_phase_restarted), ([0.0, 0.5, 1.0], true));
        assert_eq!((set.sub_octave, set.is_sub_direct), (0.0, true));
        assert_eq!(read(r#"{"sub":{"octave":-9}}"#).sub_octave, -2.0);
    }

    #[test]
    fn the_accent_opens_the_filter_envelope_and_raises_the_level() {
        let at = |accent: f64, velocity: f64| {
            let text = format!(r#"{{"filterEnv":{{"filterEnvelopeAmount":0.2}},"voice":{{"accent":{accent}}}}}"#);
            synth_patch(&json::parse(&text).unwrap(), centred_note(1.0, velocity))
        };
        assert_eq!(at(0.0, 1.0).filter_env_amount, 0.2);
        assert!((at(1.0, 1.0).filter_env_amount - 1.0).abs() < 1e-12);
        assert!((at(1.0, 0.5).filter_env_amount - 0.6).abs() < 1e-12);
        assert!((at(1.0, 1.0).peak / at(0.0, 1.0).peak - 1.5).abs() < 1e-12);
    }

    #[test]
    fn a_velocity_out_of_range_is_read_as_its_bound_everywhere() {
        let preset = json::parse(r#"{"voice":{"accent":1}}"#).unwrap();
        let at = |velocity: f64| synth_patch(&preset, centred_note(1.0, velocity));
        let (over, full) = (at(1.5), at(1.0));
        assert_eq!((over.peak, over.velocity), (full.peak, full.velocity));
        assert_eq!(at(-0.5).peak, at(0.0).peak);
        // A note's value that is not a number plays as its fallback, not as NaN.
        let odd = synth_patch(&preset, SynthNote { ratio: f64::NAN, velocity: f64::NAN, pan: f64::NAN, bpm: 120.0 });
        assert_eq!((odd.note_key, odd.velocity, odd.pan), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_missing_value_plays_as_the_default_patch() {
        let note = centred_note(1.0, 0.5);
        let patch = synth_patch(&json::parse(r#"{"vco1":{}}"#).unwrap(), note);
        let base = SynthPatch::default();
        assert_eq!(
            (patch.filter_freq, patch.filter_q, patch.filter_slope),
            (base.filter_freq, base.filter_q, FilterSlope::Db12)
        );
        assert_eq!((patch.noise_filter_freq, patch.noise_filter_q), (base.noise_filter_freq, base.noise_filter_q));
        assert_eq!((patch.osc_width, patch.envelope), (base.osc_width, base.envelope));
        assert_eq!((patch.mod_envelope, patch.pitch_env.decay), (base.mod_envelope, PITCH_ENV_DECAY_DEFAULT));
    }

    #[test]
    fn a_matrix_is_read_line_by_line() {
        let preset = r#"{"matrix":{"source2":"lfo2","target2":"filter.freq","amount2":0.5,
            "source3":"nope","target3":"nope","amount3":9,"amount4":"-0.25"}}"#;
        let note = centred_note(4.0, 0.5);
        let patch = synth_patch(&json::parse(preset).unwrap(), note);
        let mut routes = [MatrixRoute::default(); MATRIX_SIZE];
        routes[1] = MatrixRoute { source: MatrixSource::Lfo2, target: MatrixTarget::FilterFreq, amount: 0.5 };
        // A name that is none leaves a line empty, and an amount stays in range.
        routes[2].amount = 1.0;
        routes[3].amount = -0.25;
        assert_eq!(patch.matrix, routes);
        // Two octaves up is the end of the key source.
        assert_eq!((patch.note_key, patch.velocity), (1.0, 0.5));
    }
}
