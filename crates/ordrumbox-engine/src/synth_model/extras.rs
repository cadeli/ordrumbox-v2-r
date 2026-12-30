//! The controls added since the first presets: written only once set (a
//! preset without one plays as it always did), shown last in their card,
//! at the value the engine plays with while they are absent; what touching
//! one of them switches on.

use ordrumbox_core::json::{Object, Value};

use super::FRACTION_UNIT;
use super::implicit::switch_on;
use super::{Meta, meta, number, set, time};
use crate::synth_preset::{
    self, ATTACK_MAX_SECONDS, DECAY_MAX_SECONDS, FILTER_ENV_STAGES, FILTER2_BALANCE_DEFAULT, FILTER2_FREQ_DEFAULT,
    FILTER2_Q_DEFAULT, FILTER2_TYPE_DEFAULT, GLIDE_MAX_SECONDS, LFO_DELAY_MAX_SECONDS, NOISE_RATE_RANGE,
    RELEASE_MAX_SECONDS,
};
use ordrumbox_dsp::synth::patch::{NOISE_RATE_DEFAULT, SUB_OCTAVE_DEFAULT};
use ordrumbox_dsp::synth::{SUB_OCTAVE_RANGE, WIDTH_MAX, WIDTH_MIN};
use ordrumbox_dsp::{MAX_FILTER_FREQ, MAX_SYNTH_Q, MIN_FILTER_FREQ, MIN_SYNTH_Q};

/// Fields added since the first presets, shown last in their card and written
/// only once set (absent, the engine's default applies): kept out of
/// [`super::DEFAULTS`] so a hydrated preset keeps the keys it was written
/// with. The groups of [`EXTRA_GROUPS`] are made of them alone: a preset
/// holds them only once one of their controls is set.
pub(super) const EXTRA_FIELDS: [(&str, &str); 36] = [
    ("filter", "slope"),
    ("vco1", "semitone"),
    ("vco2", "semitone"),
    ("vco3", "semitone"),
    ("vco1", "width"),
    ("vco1", "subWave"),
    ("vco2", "width"),
    ("vco2", "ring"),
    ("vco2", "sync"),
    ("vco3", "width"),
    ("noise", "mode"),
    ("noise", "rate"),
    ("filterEnv", "attack"),
    ("filterEnv", "decay"),
    ("filterEnv", "sustain"),
    ("filterEnv", "release"),
    ("filterEnv", "invert"),
    ("filterEnv", "curve"),
    ("filter2", "type"),
    ("filter2", "freq"),
    ("filter2", "Q"),
    ("filter2", "routing"),
    ("filter2", "balance"),
    ("lfo", "delay"),
    ("lfo", "retrigger"),
    ("lfo2", "delay"),
    ("lfo2", "retrigger"),
    ("voice", "mode"),
    ("voice", "glide"),
    ("voice", "accent"),
    ("sub", "octave"),
    ("sub", "direct"),
    ("phase", "vco1"),
    ("phase", "vco2"),
    ("phase", "vco3"),
    ("phase", "restart"),
];

/// The controls of [`EXTRA_FIELDS`] that are knobs: the width of each
/// oscillator, where its cycle starts, the sub-oscillator's octave, how far oscillator 1 ring-modulates oscillator 2, the clock
/// of the console noise, the filter envelope's stages, the second filter's
/// cutoff, resonance and balance, the LFOs' fade-in, the glide and the accent.
pub const EXTRA_METAS: [Meta; 20] = [
    Meta { label: Some("Width"), ..meta("vco1.width", WIDTH_MIN, WIDTH_MAX, 0.01, FRACTION_UNIT) },
    Meta { label: Some("Width"), ..meta("vco2.width", WIDTH_MIN, WIDTH_MAX, 0.01, FRACTION_UNIT) },
    Meta { label: Some("Width"), ..meta("vco3.width", WIDTH_MIN, WIDTH_MAX, 0.01, FRACTION_UNIT) },
    Meta { label: Some("VCO1"), ..meta("phase.vco1", 0.0, 1.0, 0.01, FRACTION_UNIT) },
    Meta { label: Some("VCO2"), ..meta("phase.vco2", 0.0, 1.0, 0.01, FRACTION_UNIT) },
    Meta { label: Some("VCO3"), ..meta("phase.vco3", 0.0, 1.0, 0.01, FRACTION_UNIT) },
    Meta { label: Some("Octave"), ..meta(SUB_OCTAVE, SUB_OCTAVE_RANGE.0, SUB_OCTAVE_RANGE.1, 1.0, "oct") },
    Meta { label: Some("Ring"), ..meta("vco2.ring", 0.0, 1.0, 0.01, FRACTION_UNIT) },
    Meta { log: true, label: Some("Rate"), ..meta("noise.rate", NOISE_RATE_RANGE.0, NOISE_RATE_RANGE.1, 1.0, "Hz") },
    time("filterEnv.attack", ATTACK_MAX_SECONDS),
    time("filterEnv.decay", DECAY_MAX_SECONDS),
    meta("filterEnv.sustain", 0.0, 1.0, 0.01, FRACTION_UNIT),
    time("filterEnv.release", RELEASE_MAX_SECONDS),
    Meta { log: true, ..meta("filter2.freq", MIN_FILTER_FREQ, MAX_FILTER_FREQ, 1.0, "Hz") },
    meta("filter2.Q", MIN_SYNTH_Q, MAX_SYNTH_Q, 0.1, ""),
    meta("filter2.balance", 0.0, 1.0, 0.01, FRACTION_UNIT),
    Meta { label: Some("Delay"), ..meta("lfo.delay", 0.0, LFO_DELAY_MAX_SECONDS, 0.01, "s") },
    Meta { label: Some("Delay"), ..meta("lfo2.delay", 0.0, LFO_DELAY_MAX_SECONDS, 0.01, "s") },
    Meta { label: Some("Glide"), ..meta("voice.glide", 0.0, GLIDE_MAX_SECONDS, 0.001, "s") },
    Meta { label: Some("Accent"), ..meta("voice.accent", 0.0, 1.0, 0.01, FRACTION_UNIT) },
];

/// The controls of [`EXTRA_METAS`] that do not play at their lowest while a preset does not set them.
const EXTRA_DEFAULTS: [(&str, f64); 8] = [
    ("vco1.width", 0.5),
    ("vco2.width", 0.5),
    ("vco3.width", 0.5),
    (SUB_OCTAVE, SUB_OCTAVE_DEFAULT),
    ("noise.rate", NOISE_RATE_DEFAULT),
    ("filter2.freq", FILTER2_FREQ_DEFAULT),
    ("filter2.Q", FILTER2_Q_DEFAULT),
    ("filter2.balance", FILTER2_BALANCE_DEFAULT),
];

/// The controls of [`EXTRA_FIELDS`] that are switches, off while absent.
pub const SWITCHES: [&str; 5] = ["filterEnv.invert", "lfo.retrigger", "lfo2.retrigger", SUB_DIRECT, "phase.restart"];

/// The sub-oscillator's octave from oscillator 1: a number offered on a spin.
pub const SUB_OCTAVE: &str = "sub.octave";
/// The switch that sends the sub-oscillator past the filters and the drive.
pub const SUB_DIRECT: &str = "sub.direct";

/// The controls named shorter than their key, for their strips to fit: the
/// LFOs' restart, the second filter's routing.
pub const SHORT_LABELS: [(&str, &str); 3] =
    [("lfo.retrigger", "Retrig"), ("lfo2.retrigger", "Retrig"), ("filter2.routing", "Route")];

/// The groups made of extra fields alone: absent from a preset until one is set.
pub(super) const EXTRA_GROUPS: [&str; 4] = ["filter2", "voice", "sub", "phase"];

/// The value of extra control `path` while a preset does not set it, if `path` is one.
pub fn extra_default(path: &str) -> Option<f64> {
    let set = EXTRA_DEFAULTS.iter().find(|(p, _)| *p == path).map(|(_, value)| *value);
    set.or_else(|| EXTRA_METAS.iter().find(|m| m.path == path).map(|m| m.min))
}

/// The value extra control `path` plays with while `draft` does not set it:
/// a stage of the filter envelope follows the amplitude envelope
/// ([`synth_preset::filter_adsr_default`]), any other its default.
pub fn extra_value(draft: &Object, path: &str) -> Option<f64> {
    let Some(stage) = path.strip_prefix("filterEnv.").filter(|stage| FILTER_ENV_STAGES.contains(stage)) else {
        return extra_default(path);
    };
    let envelope = synth_preset::amp_adsr(draft.get("envelope"));
    let adsr = synth_preset::filter_adsr_default(envelope);
    Some(match stage {
        "attack" => adsr.attack,
        "decay" => adsr.decay,
        "sustain" => adsr.sustain,
        "release" => adsr.release,
        _ => return None,
    })
}

/// Whether `path` is an extra field: its group may be absent from a preset.
pub(super) fn is_extra(path: &str) -> bool {
    path.split_once('.').is_some_and(|(group, key)| EXTRA_FIELDS.contains(&(group, key)))
}

/// The second filter a power button turns on: its type, cutoff and resonance.
pub(super) fn filter2_defaults() -> Object {
    let mut group = Object::default();
    group.insert("type", Value::from(FILTER2_TYPE_DEFAULT));
    group.insert("freq", Value::from(FILTER2_FREQ_DEFAULT));
    group.insert("Q", Value::from(FILTER2_Q_DEFAULT));
    group
}

/// The amount of the filter envelope its stages switch on when it has none.
const IMPLICIT_FILTER_ENV_AMOUNT: f64 = 0.5;

/// What touching extra control `key` of `group` switches on, when it is one
/// that does: a stage of the filter envelope writes all four (the envelope
/// then has its own ADSR, at the values shown) and gives it an amount; a
/// control of the second filter turns it on. The paths it changed; `None`
/// when `group.key` is no such control.
pub(super) fn implicit_enable_extra(draft: &mut Object, group: &str, key: &str) -> Option<Vec<String>> {
    let mut changed = Vec::new();
    if group == "filterEnv" && FILTER_ENV_STAGES.contains(&key) {
        if !FILTER_ENV_STAGES.iter().any(|stage| super::get(draft, &format!("filterEnv.{stage}")).is_some()) {
            for stage in FILTER_ENV_STAGES {
                let path = format!("filterEnv.{stage}");
                let value = extra_value(draft, &path).unwrap_or(0.0);
                set(draft, &path, Value::from(value));
                changed.push(path);
            }
        }
        if number(draft, "filterEnv.filterEnvelopeAmount").unwrap_or(0.0) == 0.0 {
            set(draft, "filterEnv.filterEnvelopeAmount", Value::from(IMPLICIT_FILTER_ENV_AMOUNT));
            changed.push("filterEnv.filterEnvelopeAmount".into());
        }
        switch_on(draft, group, &mut changed);
        return Some(changed);
    }
    if group == "filter2" {
        if draft.get(group).is_none() {
            let defaults = filter2_defaults();
            changed.extend(defaults.iter().map(|(key, _)| format!("{group}.{key}")));
            draft.insert(group, Value::Object(defaults));
        }
        switch_on(draft, group, &mut changed);
        return Some(changed);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::{defaults, fields, get, hydrate, implicit_enable};
    use super::*;

    #[test]
    fn every_extra_control_is_an_extra_field() {
        // One left out of EXTRA_FIELDS would be written into DEFAULTS by hydration.
        let metas = EXTRA_METAS.iter().map(|m| m.path);
        let labels = SHORT_LABELS.iter().map(|&(path, _)| path);
        for path in metas.chain(SWITCHES).chain(labels) {
            assert!(is_extra(path), "{path} is not in EXTRA_FIELDS");
        }
    }

    #[test]
    fn the_filter_envelope_starts_at_the_shortest_time_a_knob_sets() {
        let attack = EXTRA_METAS.iter().find(|m| m.path == "filterEnv.attack").map(|m| m.min);
        assert_eq!(attack, Some(super::super::TIME_MIN), "as the envelopes' do");
    }

    #[test]
    fn a_filter_stage_touched_writes_the_four_at_the_values_shown() {
        let mut d = defaults();
        set(&mut d, "envelope.attack", Value::from(0.02));
        assert_eq!(extra_value(&d, "filterEnv.attack"), Some(0.02));
        assert_eq!(extra_value(&d, "filterEnv.sustain"), Some(0.0));
        let changed = implicit_enable(&mut d, "filterEnv.sustain");
        assert_eq!(changed.len(), 6, "the four stages, the amount, the flag: {changed:?}");
        assert_eq!(number(&d, "filterEnv.attack"), Some(0.02));
        assert_eq!(number(&d, "filterEnv.filterEnvelopeAmount"), Some(IMPLICIT_FILTER_ENV_AMOUNT));
        assert!(implicit_enable(&mut d, "filterEnv.decay").is_empty(), "already its own");
    }

    #[test]
    fn the_second_filter_and_the_voice_are_absent_until_set() {
        let mut d = defaults();
        hydrate(&mut d);
        assert!(d.get("filter2").is_none() && d.get("voice").is_none());
        assert_eq!(fields(&d, "voice"), ["voice.mode", "voice.glide", "voice.accent"]);
        assert!(set(&mut d, "voice.glide", Value::from(0.1)), "the group is made");
        assert_eq!(get(&d, "voice.glide"), Some(&Value::from(0.1)));
        assert_eq!(
            implicit_enable(&mut d, "filter2.freq"),
            ["filter2.type", "filter2.freq", "filter2.Q", "bypassFilter2"]
        );
        assert_eq!(d.get("bypassFilter2"), Some(&Value::Bool(false)));
    }

    #[test]
    fn a_set_extra_group_shows_each_control_once() {
        let mut d = defaults();
        hydrate(&mut d);
        implicit_enable(&mut d, "filter2.freq");
        assert!(set(&mut d, "voice.glide", Value::from(0.1)));
        assert_eq!(
            fields(&d, "filter2"),
            ["filter2.type", "filter2.freq", "filter2.Q", "filter2.routing", "filter2.balance"]
        );
        assert_eq!(fields(&d, "voice"), ["voice.mode", "voice.glide", "voice.accent"]);
    }

    #[test]
    fn an_extra_control_plays_at_its_default_else_at_its_lowest() {
        let defaults = ["vco1.width", "filter2.freq", "voice.accent", "vco1.gain"].map(extra_default);
        assert_eq!(defaults, [Some(0.5), Some(FILTER2_FREQ_DEFAULT), Some(0.0), None]);
    }
}
