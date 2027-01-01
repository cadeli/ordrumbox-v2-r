//! The patch a note plays with, read from its preset.

use super::*;
use ordrumbox_core::num::finite_or;
use ordrumbox_core::song::{SECONDS_PER_MINUTE, beat_seconds};
use ordrumbox_dsp::SEMITONES_PER_OCTAVE;
use ordrumbox_dsp::synth::SUB_OCTAVE_RANGE;

/// The note a patch is built for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthNote {
    /// Pitch ratio (1 = C3).
    pub ratio: f64,
    pub velocity: f64,
    pub pan: f64,
    pub bpm: f64,
}

/// The number `value` holds (a number or a numeric string), `fallback` without one.
fn number_or(value: Option<&Value>, fallback: f64) -> f64 {
    value.and_then(Value::to_number).unwrap_or(fallback)
}

/// A level of a preset (a gain, a mix, the master volume), inside 0–1 as
/// its control is: a file's level outside would play louder than full scale.
fn level(value: Option<&Value>, fallback: f64) -> f64 {
    clamp(number_or(value, fallback), 0.0, 1.0)
}

/// The choice of `choices` at the place `value` has in `names`; an unknown
/// name is the first choice.
fn choice<T: Copy + Default>(value: Option<&Value>, names: &[&str], choices: &[T]) -> T {
    choice_named(value.and_then(Value::as_str), names, choices)
}

/// The choice of `choices` named `name` in `names` (same order); the default for another name or none.
fn choice_named<T: Copy + Default>(name: Option<&str>, names: &[&str], choices: &[T]) -> T {
    names.iter().zip(choices).find(|(n, _)| Some(**n) == name).map_or_else(T::default, |(_, choice)| *choice)
}

/// The filter mode a preset names `name` (one of [`FILTER_TYPES`]); low-pass
/// for another name or none. The voice and the drawn curve both read it so.
pub(crate) fn filter_mode(name: Option<&str>) -> FilterMode {
    choice_named(name, &FILTER_TYPES, &FilterMode::ALL)
}

/// The routing of the second filter a preset names `name` (one of
/// [`FILTER2_ROUTINGS`]); serial for another name or none.
pub(crate) fn filter2_routing(name: Option<&str>) -> Filter2Routing {
    choice_named(name, &FILTER2_ROUTINGS, &Filter2Routing::ALL)
}

/// The routes of a preset's `matrix` group: line `n` (1 to [`MATRIX_SIZE`])
/// is its `source<n>`, `target<n>` and `amount<n>`; a line missing is empty.
fn matrix(group: Option<&Value>) -> [MatrixRoute; MATRIX_SIZE] {
    std::array::from_fn(|i| {
        let n = i + 1;
        MatrixRoute {
            source: choice(get(group, &MatrixField::Source.key(n)), &MATRIX_SOURCES, &MatrixSource::ALL),
            target: matrix_target(get(group, &MatrixField::Target.key(n))),
            amount: clamp(number_or(get(group, &MatrixField::Amount.key(n)), 0.0), -1.0, 1.0),
        }
    })
}

fn matrix_target(value: Option<&Value>) -> MatrixTarget {
    value.and_then(Value::as_str).map_or(MatrixTarget::Off, matrix_target_named)
}

/// The LFO target a preset names `name`; off for an unknown one.
#[must_use]
pub fn matrix_target_named(name: &str) -> MatrixTarget {
    MATRIX_TARGETS.iter().find(|(n, _)| *n == name).map_or(MatrixTarget::Off, |&(_, target)| target)
}

/// The rate, Hz, of `sync` (a note value) at `bpm`: `None` when off, unknown, or without a tempo.
#[must_use]
pub fn sync_to_hz(sync: Option<&Value>, bpm: f64) -> Option<f64> {
    let sync = sync?.as_str()?;
    if sync == SYNC_OFF || bpm.is_nan() || bpm <= 0.0 {
        return None;
    }
    let base = SYNC_NOTE_HZ.iter().find(|(label, _)| *label == sync)?.1;
    Some(base * (bpm / SECONDS_PER_MINUTE))
}

/// Property `key` of `value` (`value?.[key]`; `None` for non-objects).
fn get<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    value.and_then(|v| v.as_object()).and_then(|o| o.get(key))
}

/// `a` unless missing or null, else `b`.
fn or_else<'a>(a: Option<&'a Value>, b: Option<&'a Value>) -> Option<&'a Value> {
    a.filter(|v| !v.is_null()).or(b)
}

/// The peak level of a note of `velocity` on a preset whose oscillators have
/// `gains`: normalised by what the voice mixes, then the master volume,
/// accented above half, raised by the voice's `accent` (0–1), and trimmed
/// to the level of the kit samples.
fn peak_level(preset: &Value, gains: [f64; 3], velocity: f64, accent: f64) -> f64 {
    let at = |key: &str| get(Some(preset), key);
    let total_gain: f64 = gains.iter().sum();
    // The voice mixes oscillators and noise by `noise.mix`: both count, or a
    // sound mostly made of noise would be raised by its quiet oscillators.
    let noise_mix = if is_value_flagged(preset, "noise") { 0.0 } else { level(get(at("noise"), "mix"), 0.0) };
    let mix_gain = total_gain * (1.0 - noise_mix) + noise_mix;
    let mix_norm = if mix_gain > MIN_MIX_GAIN { 1.0 / mix_gain } else { 1.0 };
    let mixed = velocity * mix_norm;
    let velocity_accent = if mixed > ACCENT_VELOCITY { VELOCITY_ACCENT } else { 1.0 };
    let master_volume = level(at("masterVolume"), MASTER_VOLUME_DEFAULT);
    // The voice's accent, on top: louder as the velocity rises.
    let voice_accent = 1.0 + ACCENT_LEVEL * accent * velocity;
    mixed * master_volume * velocity_accent * voice_accent * SYNTH_TRIM
}

/// The frequency of each oscillator at `note_ratio` (1 is C3), its octave
/// and semitones added; 0 for a missing one.
fn osc_frequencies(vcos: [Option<&Value>; 3], note_ratio: f64) -> [f64; 3] {
    vcos.map(|vco| {
        if !vco.is_some_and(|v| v.as_object().is_some()) {
            return 0.0;
        }
        let octave = clamp(number_or(get(vco, "octave"), 0.0), OCTAVE_RANGE.0, OCTAVE_RANGE.1);
        let semitones = clamp(number_or(get(vco, "semitone"), 0.0), SEMITONE_RANGE.0, SEMITONE_RANGE.1);
        ordrumbox_dsp::C3_HZ * note_ratio.max(MIN_NOTE_RATIO) * 2.0_f64.powf(octave + semitones / SEMITONES_PER_OCTAVE)
    })
}

/// The shortest attack of the amplitude envelope, seconds: shorter clicks.
const ATTACK_MIN_SECONDS: f64 = 0.003;
/// The shortest release of the amplitude envelope, seconds: shorter clicks.
const RELEASE_MIN_SECONDS: f64 = 0.008;

/// An envelope from `env`'s attack, decay, sustain and release, a stage
/// absent from it at its value in `fallback`. The voice bounds the sustain
/// (`modulated_adsr`).
fn adsr(env: Option<&Value>, fallback: Adsr) -> Adsr {
    Adsr {
        attack: clamp(number_or(get(env, "attack"), fallback.attack), ATTACK_MIN_SECONDS, ATTACK_MAX_SECONDS),
        decay: number_or(get(env, "decay"), fallback.decay).min(DECAY_MAX_SECONDS),
        sustain: number_or(get(env, "sustain"), fallback.sustain),
        release: clamp(number_or(get(env, "release"), fallback.release), RELEASE_MIN_SECONDS, RELEASE_MAX_SECONDS),
    }
}

/// The amplitude envelope of a preset's `envelope` group.
pub(crate) fn amp_adsr(env: Option<&Value>) -> Adsr {
    adsr(env, SynthPatch::default().envelope)
}

/// What a stage of the filter envelope's ADSR that a preset does not set
/// plays with: the amplitude envelope's attack, decay and release
/// (`envelope`), no sustain, as the filter envelope of the presets before.
#[must_use]
pub fn filter_adsr_default(envelope: Adsr) -> Adsr {
    Adsr { sustain: 0.0, ..envelope }
}

/// The filter envelope's own ADSR (`filterEnv`), when the preset sets one
/// of its stages; the others then take [`filter_adsr_default`].
fn filter_adsr(filter_env: Option<&Value>, envelope: Adsr) -> Option<Adsr> {
    if !FILTER_ENV_STAGES.iter().any(|stage| get(filter_env, stage).is_some()) {
        return None;
    }
    let base = filter_adsr_default(envelope);
    Some(Adsr {
        attack: clamp(number_or(get(filter_env, "attack"), base.attack), 0.0, ATTACK_MAX_SECONDS),
        decay: clamp(number_or(get(filter_env, "decay"), base.decay), 0.0, DECAY_MAX_SECONDS),
        sustain: clamp(number_or(get(filter_env, "sustain"), base.sustain), 0.0, 1.0),
        release: clamp(number_or(get(filter_env, "release"), base.release), 0.0, RELEASE_MAX_SECONDS),
    })
}

/// The second filter of a `filter2` group: off without one, or when bypassed.
fn filter2(group: Option<&Value>, is_bypassed: bool) -> Option<Filter2> {
    if is_bypassed || !group.is_some_and(|g| g.as_object().is_some()) {
        return None;
    }
    let mode = get(group, "type").and_then(Value::as_str).unwrap_or(FILTER2_TYPE_DEFAULT);
    Some(Filter2 {
        mode: filter_mode(Some(mode)),
        freq: number_or(get(group, "freq"), FILTER2_FREQ_DEFAULT),
        q: number_or(get(group, "Q"), FILTER2_Q_DEFAULT),
        routing: filter2_routing(get(group, "routing").and_then(Value::as_str)),
        balance: clamp(number_or(get(group, "balance"), FILTER2_BALANCE_DEFAULT), 0.0, 1.0),
    })
}

/// The cards a preset switches off, each by its flag: the card's group, the flag.
pub const BYPASS_FLAGS: [(&str, &str); 13] = [
    ("vco1", "bypassVco1"),
    ("vco2", "bypassVco2"),
    ("vco3", "bypassVco3"),
    ("noise", "bypassNoise"),
    ("filter", "bypassFilter"),
    ("filterEnv", "bypassFilterEnv"),
    ("envelope", "bypassEnv"),
    ("lfo", "bypassLfo1"),
    ("lfo2", "bypassLfo2"),
    ("fm", "bypassFm"),
    ("modEnvelope", "bypassModEnv"),
    ("pitchEnv", "bypassPitchEnv"),
    ("filter2", "bypassFilter2"),
];

/// The flag that switches card `group` off, if it has one.
#[must_use]
pub fn bypass_flag(group: &str) -> Option<&'static str> {
    BYPASS_FLAGS.iter().find(|(g, _)| *g == group).map(|(_, flag)| *flag)
}

/// Whether `preset` switches card `group` off by its flag.
#[must_use]
pub fn is_flagged(preset: &Object, group: &str) -> bool {
    bypass_flag(group).is_some_and(|flag| preset.get(flag).is_some_and(Value::is_true))
}

/// Whether a preset, read from a file, switches card `group` off by its flag.
fn is_value_flagged(preset: &Value, group: &str) -> bool {
    preset.as_object().is_some_and(|preset| is_flagged(preset, group))
}

/// Which modules of the preset are bypassed.
fn bypass_flags(preset: &Value) -> SynthBypass {
    let flag = |group: &str| is_value_flagged(preset, group);
    SynthBypass {
        noise: flag("noise"),
        filter: flag("filter"),
        env: flag("envelope"),
        lfo1: flag("lfo"),
        lfo2: flag("lfo2"),
        fm: flag("fm"),
        mod_env: flag("modEnvelope"),
        filter_env: flag("filterEnv"),
        pitch_env: flag("pitchEnv"),
        osc: OSCILLATORS.map(flag),
    }
}

/// The LFO an `lfo` object of a preset describes, its sync read at `bpm`.
fn synth_lfo(lfo: Option<&Value>, bpm: f64) -> SynthLfo {
    SynthLfo {
        wave: choice(get(lfo, "wave"), &LFO_WAVES, &Wave::LFO),
        freq: sync_to_hz(get(lfo, "sync"), bpm).unwrap_or_else(|| number_or(get(lfo, "freq"), 0.0)),
        delay_seconds: clamp(number_or(get(lfo, "delay"), 0.0), 0.0, LFO_DELAY_MAX_SECONDS),
        is_retriggered: get(lfo, "retrigger").is_some_and(Value::is_true),
    }
}

/// The pitch envelope a `pitchEnv` object of a preset describes, in range.
fn pitch_env(pitch_env: Option<&Value>) -> PitchEnv {
    PitchEnv {
        amount: clamp(number_or(get(pitch_env, "amount"), 0.0), PITCH_ENV_AMOUNT_RANGE.0, PITCH_ENV_AMOUNT_RANGE.1),
        decay: clamp(
            number_or(get(pitch_env, "decay"), PITCH_ENV_DECAY_DEFAULT),
            PITCH_ENV_DECAY_RANGE.0,
            PITCH_ENV_DECAY_RANGE.1,
        ),
    }
}

/// The patch a note `note` of `preset` plays with: what the preset does not
/// set, or sets to what cannot be read, at the value of [`SynthPatch::default`].
#[must_use]
pub fn synth_patch(preset: &Value, note: SynthNote) -> SynthPatch {
    let preset = legacy_modulation::upgraded(preset);
    let preset = preset.as_ref();
    let base = SynthPatch::default();
    let at = |key: &str| get(Some(preset), key);
    let note_ratio = finite_or(note.ratio, 1.0).max(MIN_NOTE_RATIO);

    let vcos = OSCILLATORS.map(at);
    let bypass = bypass_flags(preset);
    // Switched off, an oscillator counts for nothing in the mix.
    let gains = std::array::from_fn(|n| if bypass.osc[n] { 0.0 } else { level(get(vcos[n], "gain"), 0.0) });
    let voice = at("voice");
    let accent = level(get(voice, "accent"), 0.0);
    let velocity = clamp(finite_or(note.velocity, 0.0), 0.0, 1.0);
    let peak = peak_level(preset, gains, velocity, accent);

    let osc_freq = osc_frequencies(vcos, note_ratio);

    let noise = at("noise");
    let filter = at("filter");
    let env = at("envelope");
    let mod_env = at("modEnvelope");
    let fm = at("fm");
    let envelope = amp_adsr(env);
    let filter_env = or_else(at("filterEnv"), filter);
    let filter_env_amount = clamp(number_or(get(filter_env, "filterEnvelopeAmount"), 0.0), 0.0, 1.0);

    let mut patch = SynthPatch {
        osc_freq,
        osc_gain: gains,
        // Bypassed, it keeps its amount: the voice skips it (`SynthBypass::pitch_env`).
        pitch_env: pitch_env(at("pitchEnv")),
        envelope,
        hold_seconds: clamp(number_or(get(env, "hold"), 0.0), 0.0, HOLD_MAX_SECONDS),
        volume: 1.0,
        pan: finite_or(note.pan, 0.0),
        peak,
        lfo1: synth_lfo(at("lfo"), note.bpm),
        lfo2: synth_lfo(at("lfo2"), note.bpm),
        // The accent opens it further, the more the louder the note.
        filter_env_amount: filter_env_amount + (1.0 - filter_env_amount) * accent * velocity,
        filter_env: FilterEnv {
            adsr: filter_adsr(at("filterEnv"), envelope),
            is_inverted: get(at("filterEnv"), "invert").is_some_and(Value::is_true),
            curve: choice(get(at("filterEnv"), "curve"), &FILTER_ENV_CURVES, &FilterEnvCurve::ALL),
        },
        filter2: filter2(at("filter2"), is_value_flagged(preset, "filter2")),
        fm_amount: clamp(number_or(get(fm, "amount"), 0.0), 0.0, 1.0),
        fm_algorithm: clamp(number_or(get(fm, "algo"), 0.0).round(), 0.0, FM_ALGORITHM_MAX),
        mod_envelope: adsr(mod_env, base.mod_envelope),
        matrix: matrix(at("matrix")),
        velocity,
        // Two octaves each way fill the source: ratio 1 is C3.
        note_key: clamp(note_ratio.log2() / 2.0, -1.0, 1.0),
        bypass,
        ..base
    };
    set_oscillators(&mut patch, &base, vcos, at("subGain"));
    set_cycles(&mut patch, &base, at("phase"), at("sub"));
    set_voice(&mut patch, voice, at("unison"));
    set_noise(&mut patch, &base, noise);
    set_filter(&mut patch, &base, filter);
    patch
}

/// The shape of the oscillators of `patch` from a preset's oscillator
/// groups `vcos` and its `subGain` (their pitch and gain are set apart).
fn set_oscillators(patch: &mut SynthPatch, base: &SynthPatch, vcos: [Option<&Value>; 3], sub_gain: Option<&Value>) {
    patch.osc_detune = vcos.map(|vco| number_or(get(vco, "detune"), 0.0));
    patch.osc_wave = vcos.map(|vco| choice(get(vco, "wave"), &WAVES, &Wave::ALL));
    patch.osc_width = std::array::from_fn(|n| level(get(vcos[n], "width"), base.osc_width[n]));
    patch.ring = level(get(vcos[1], "ring"), 0.0);
    patch.is_osc2_synced = get(vcos[1], "sync").and_then(Value::as_str) == Some(OSC2_SYNC_VCO1);
    patch.sub_gain = level(sub_gain, 0.0);
    patch.sub_wave = choice(get(vcos[0], "subWave"), &SUB_WAVES, &SUB_WAVE_CHOICES);
}

/// Where the cycles of `patch` start, from a preset's `phase` group, and
/// where its sub-oscillator sounds and goes, from its `sub` group.
fn set_cycles(patch: &mut SynthPatch, base: &SynthPatch, phase: Option<&Value>, sub: Option<&Value>) {
    patch.osc_phase = OSCILLATORS.map(|vco| level(get(phase, vco), 0.0));
    patch.is_phase_restarted = get(phase, "restart").is_some_and(Value::is_true);
    let octave = number_or(get(sub, "octave"), base.sub_octave).round();
    patch.sub_octave = clamp(octave, SUB_OCTAVE_RANGE.0, SUB_OCTAVE_RANGE.1);
    patch.is_sub_direct = get(sub, "direct").is_some_and(Value::is_true);
}

/// How `patch` plays its notes from a preset's `voice` and `unison` groups:
/// its mode, its glide, its unison layers.
fn set_voice(patch: &mut SynthPatch, voice: Option<&Value>, unison: Option<&Value>) {
    patch.voice_mode = choice(get(voice, "mode"), &VOICE_MODES, &VoiceMode::ALL);
    patch.glide_seconds = clamp(number_or(get(voice, "glide"), 0.0), 0.0, GLIDE_MAX_SECONDS);
    patch.unison_count = unison_count(get(unison, "count"));
    patch.unison_detune = clamp(number_or(get(unison, "detune"), 0.0), 0.0, UNISON_DETUNE_MAX);
    patch.unison_spread = clamp(number_or(get(unison, "spread"), 0.0), 0.0, 1.0);
}

/// The noise of `patch` from a preset's `noise` group (the defaults where it has none).
fn set_noise(patch: &mut SynthPatch, base: &SynthPatch, noise: Option<&Value>) {
    patch.noise_mix = level(get(noise, "mix"), 0.0);
    patch.noise_mode = choice(get(noise, "mode"), &NOISE_MODES, &NoiseMode::ALL);
    patch.noise_rate = clamp(number_or(get(noise, "rate"), base.noise_rate), NOISE_RATE_RANGE.0, NOISE_RATE_RANGE.1);
    patch.noise_filter_type = filter_mode(get(noise, "filterType").and_then(Value::as_str));
    patch.noise_filter_freq = number_or(get(noise, "filterFreq"), base.noise_filter_freq);
    patch.noise_filter_q = number_or(get(noise, "filterQ"), base.noise_filter_q);
    patch.is_noise_direct = get(noise, "direct").is_some_and(Value::is_true);
}

/// The main filter of `patch` from a preset's `filter` group (the defaults where it has none).
fn set_filter(patch: &mut SynthPatch, base: &SynthPatch, filter: Option<&Value>) {
    patch.filter_type = filter_mode(get(filter, "type").and_then(Value::as_str));
    patch.filter_freq = number_or(get(filter, "freq"), base.filter_freq);
    patch.filter_q = number_or(get(filter, "Q"), base.filter_q);
    patch.filter_slope =
        get(filter, "slope").and_then(Value::to_number).map_or(base.filter_slope, FilterSlope::from_db_per_octave);
    patch.is_filter_warm = get(filter, "warm").is_some_and(Value::is_true);
    patch.drive = number_or(get(filter, "drive"), 0.0);
}

/// The layers of a unison from a preset's `count`: a whole number from 1 to [`MAX_UNISON`].
fn unison_count(value: Option<&Value>) -> usize {
    let count = clamp(number_or(value, 1.0).round(), 1.0, MAX_UNISON as f64);
    // In range and whole: the conversion loses nothing.
    count as usize
}

/// Note length of a synth note: one grid step (`60 / bpm / stepsPerBeat`),
/// on a grid of at least one step a beat ([`ordrumbox_core::Track::steps_per_beat`]).
#[must_use]
pub fn note_seconds(bpm: f64, steps_per_beat: i32) -> f64 {
    beat_seconds(bpm) / f64::from(steps_per_beat)
}
