//! What the synth editor edits: a preset as JSON, filled
//! with the group defaults; its cards, their bypassed state and what turning
//! one on or off does; the groups a control quietly switches on; the LFO
//! modulation; and what the scope, the envelope and the filter curve plot.

mod breed;
mod choices;
mod extras;
mod filter_curve;
mod implicit;
mod matrix_lines;
mod octave;
mod power;
mod preview;

pub use breed::Breeding;
pub use choices::{
    CHOICE_PATHS, FILTER_ENV_CURVE_LABELS, FILTER_SLOPES, FILTER2_ROUTING_LABELS, FM_ALGORITHM_LABELS, LFO_SYNCS,
    NOISE_MODE_LABELS, VOICE_MODE_LABELS, choice_labels, choice_value, choices,
};
pub use extras::{EXTRA_METAS, SHORT_LABELS, SUB_DIRECT, SUB_OCTAVE, SWITCHES, extra_default, extra_value};
pub use filter_curve::{FilterNow, filter_now, filters_response};
pub use implicit::{apply_settings, implicit_enable};
pub use matrix_lines::{first_free_line, is_matrix_line_used, matrix_lines_listed};
pub use octave::{PRESET_OCTAVE, set_preset_octave};
pub use power::{bypassed, has_power, is_inert, toggle_card};
pub use preview::{
    EnvelopePlot, SCOPE_POINTS, envelope, is_any_lfo_routed, is_lfo_targeted, lfo_mod_on, lfo_value, scope, wave_shape,
};

use ordrumbox_core::json::{self, Object, Value};
use ordrumbox_core::names::first_free;
use ordrumbox_dsp::synth::FM_ALGORITHM_MAX;
use ordrumbox_dsp::synth::patch::{MATRIX_SIZE, MatrixTarget};
use ordrumbox_dsp::{CENTS_PER_OCTAVE, slope};

use crate::synth_preset::tags::TAG_KEYS;
use crate::synth_preset::{
    ATTACK_MAX_SECONDS, DECAY_MAX_SECONDS, FILTER_TYPES, LFO_FREQ_MAX_HZ, MATRIX_SOURCE_LFO1, MATRIX_SOURCE_LFO2,
    MATRIX_SOURCE_OFF, MATRIX_SOURCES, MATRIX_TARGET_OFF, MatrixField, NOISE_MODES, OCTAVE_RANGE, OSC2_SYNCS,
    OSCILLATORS, PITCH_ENV_AMOUNT_RANGE, PITCH_ENV_DECAY_RANGE, RELEASE_MAX_SECONDS, UNISON_DETUNE_MAX, WAVES,
    bypass_flag, is_flagged,
};
use extras::{EXTRA_FIELDS, EXTRA_GROUPS, is_extra};

/// Each group's defaults, in order.
const DEFAULTS: &str = r#"{"masterVolume":0.8,"subGain":0,
    "vco1":{"gain":1,"octave":0,"detune":0,"wave":"sine"},
    "vco2":{"gain":0,"octave":0,"detune":0,"wave":"sine"},
    "vco3":{"gain":0,"octave":0,"detune":0,"wave":"sine"},
    "filter":{"type":"lowpass","freq":400,"Q":1,"drive":0},
    "filterEnv":{"filterEnvelopeAmount":0},
    "fm":{"amount":0,"algo":0},
    "unison":{"count":1,"detune":0,"spread":0},
    "lfo":{"wave":"sine","freq":0,"sync":"off"},
    "lfo2":{"wave":"sine","freq":0,"sync":"off"},
    "noise":{"mix":0,"filterType":"highpass","filterFreq":1000,"filterQ":1},
    "envelope":{"attack":0,"decay":0.12,"sustain":1,"release":0.05},
    "modEnvelope":{"attack":0,"decay":0.12,"sustain":0,"release":0.1},
    "pitchEnv":{"amount":0,"decay":0.05}}"#;

/// A preset's defaults, as a draft holds them: each group's values, and the matrix off.
#[must_use]
pub fn defaults() -> Object {
    default_values().clone()
}

/// The value control `path` of `draft` goes back to: the one it plays with
/// while the preset does not set it.
#[must_use]
pub fn default_value(draft: &Object, path: &str) -> Option<f64> {
    extra_value(draft, path).or_else(|| number(default_values(), path))
}

// audit: allow(globals): the defaults are a constant, parsed once from the text above and
// only read after; `const` cannot parse it.
/// The defaults, parsed once: read for every field the editor shows.
#[expect(clippy::expect_used, reason = "a constant, read by the tests")]
fn default_values() -> &'static Object {
    static DEFAULTS_PARSED: std::sync::OnceLock<Object> = std::sync::OnceLock::new();
    DEFAULTS_PARSED.get_or_init(|| {
        let mut defaults =
            json::parse(DEFAULTS).ok().and_then(|v| v.as_object().cloned()).expect("DEFAULTS is a JSON object");
        let mut matrix = Object::default();
        for n in 1..=MATRIX_SIZE {
            matrix.insert(MatrixField::Source.key(n), Value::from(MATRIX_SOURCE_OFF));
            matrix.insert(MatrixField::Target.key(n), Value::from(MATRIX_TARGET_OFF));
            matrix.insert(MatrixField::Amount.key(n), Value::from(0.0));
        }
        defaults.insert("matrix", Value::Object(matrix));
        defaults
    })
}

/// The unit of a fraction, stored 0–1 (or −1 to 1) and read out of 100.
pub const FRACTION_UNIT: &str = "%";

/// A numeric control: its path, range, step, unit, label.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meta {
    pub path: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: &'static str,
    pub label: Option<&'static str>,
    pub log: bool,
}

const fn meta(path: &'static str, min: f64, max: f64, step: f64, unit: &'static str) -> Meta {
    Meta { path, min, max, step, unit, label: None, log: false }
}

/// Every numeric control, in the editor's order (the LFO targets follow it).
pub const METAS: [Meta; 32] = [
    meta("masterVolume", 0.0, 1.0, 0.01, FRACTION_UNIT),
    Meta { label: Some("Level"), ..meta("subGain", 0.0, 1.0, 0.01, FRACTION_UNIT) },
    meta("vco1.gain", 0.0, 1.0, 0.01, FRACTION_UNIT),
    meta("vco1.octave", OCTAVE_RANGE.0, OCTAVE_RANGE.1, 1.0, "oct"),
    meta("vco1.detune", -100.0, 100.0, 1.0, "ct"),
    meta("vco2.gain", 0.0, 1.0, 0.01, FRACTION_UNIT),
    meta("vco2.octave", OCTAVE_RANGE.0, OCTAVE_RANGE.1, 1.0, "oct"),
    meta("vco2.detune", -100.0, 100.0, 1.0, "ct"),
    meta("vco3.gain", 0.0, 1.0, 0.01, FRACTION_UNIT),
    meta("vco3.octave", OCTAVE_RANGE.0, OCTAVE_RANGE.1, 1.0, "oct"),
    meta("vco3.detune", -100.0, 100.0, 1.0, "ct"),
    Meta {
        log: true,
        ..meta("filter.freq", ordrumbox_dsp::MIN_FILTER_FREQ, ordrumbox_dsp::MAX_FILTER_FREQ, 1.0, "Hz")
    },
    meta("filter.Q", ordrumbox_dsp::MIN_SYNTH_Q, ordrumbox_dsp::MAX_SYNTH_Q, 0.1, ""),
    meta("filter.drive", 0.0, 1.0, 0.01, FRACTION_UNIT),
    Meta { label: Some("Env"), ..meta("filterEnv.filterEnvelopeAmount", 0.0, 1.0, 0.01, FRACTION_UNIT) },
    Meta { log: true, ..meta("lfo.freq", LFO_FREQ_MIN, LFO_FREQ_MAX_HZ, 0.01, "Hz") },
    Meta { log: true, ..meta("lfo2.freq", LFO_FREQ_MIN, LFO_FREQ_MAX_HZ, 0.01, "Hz") },
    meta("noise.mix", 0.0, 1.0, 0.01, FRACTION_UNIT),
    Meta {
        log: true,
        ..meta("noise.filterFreq", ordrumbox_dsp::MIN_FILTER_FREQ, ordrumbox_dsp::MAX_FILTER_FREQ, 1.0, "Hz")
    },
    meta("noise.filterQ", ordrumbox_dsp::MIN_SYNTH_Q, ordrumbox_dsp::MAX_SYNTH_Q, 0.1, ""),
    Meta { label: Some("FM"), ..meta("fm.amount", 0.0, 1.0, 0.01, FRACTION_UNIT) },
    Meta { label: Some("Algo"), ..meta(FM_ALGORITHM, 0.0, FM_ALGORITHM_MAX, 1.0, "") },
    Meta { label: Some("Layers"), ..meta(UNISON_COUNT, 1.0, ordrumbox_dsp::synth::MAX_UNISON as f64, 1.0, "") },
    meta("unison.detune", 0.0, UNISON_DETUNE_MAX, 1.0, "ct"),
    meta("unison.spread", 0.0, 1.0, 0.01, FRACTION_UNIT),
    time("envelope.attack", ATTACK_MAX_SECONDS),
    time("envelope.decay", DECAY_MAX_SECONDS),
    meta("envelope.sustain", 0.0, 1.0, 0.01, FRACTION_UNIT),
    time("envelope.release", RELEASE_MAX_SECONDS),
    time("modEnvelope.attack", ATTACK_MAX_SECONDS),
    time("modEnvelope.decay", DECAY_MAX_SECONDS),
    meta("modEnvelope.sustain", 0.0, 1.0, 0.01, FRACTION_UNIT),
];

/// `modEnvelope.release`.
const MOD_RELEASE: Meta = time("modEnvelope.release", RELEASE_MAX_SECONDS);

/// The slowest LFO a knob sets, Hz (0, which a preset may hold, is still).
const LFO_FREQ_MIN: f64 = 0.01;
/// The shortest time of an envelope a knob sets, seconds: its knob spans
/// milliseconds to seconds, the shortest stage as fine as the longest.
pub(crate) const TIME_MIN: f64 = 0.001;

/// An envelope's time at `path`, up to `max` seconds, on a logarithmic knob.
const fn time(path: &'static str, max: f64) -> Meta {
    Meta { log: true, ..meta(path, TIME_MIN, max, 0.001, "s") }
}

/// The amount of each line of the matrix: either way, a fraction of what a
/// full swing is worth on the target.
pub const MATRIX_AMOUNTS: [Meta; MATRIX_SIZE] = [
    meta("matrix.amount1", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount2", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount3", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount4", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount5", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount6", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount7", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount8", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount9", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount10", -1.0, 1.0, 0.01, FRACTION_UNIT),
    meta("matrix.amount11", -1.0, 1.0, 0.01, FRACTION_UNIT),
];

/// The pitch envelope's controls: its offset and its decay.
pub const PITCH_ENV_METAS: [Meta; 2] = [
    Meta {
        label: Some("Amount"),
        ..meta("pitchEnv.amount", PITCH_ENV_AMOUNT_RANGE.0, PITCH_ENV_AMOUNT_RANGE.1, 1.0, "st")
    },
    Meta {
        log: true,
        label: Some("Decay"),
        ..meta("pitchEnv.decay", PITCH_ENV_DECAY_RANGE.0, PITCH_ENV_DECAY_RANGE.1, 0.001, "s")
    },
];

pub fn metas() -> impl Iterator<Item = &'static Meta> {
    METAS.iter().chain(std::iter::once(&MOD_RELEASE)).chain(&MATRIX_AMOUNTS).chain(&EXTRA_METAS).chain(&PITCH_ENV_METAS)
}

#[must_use]
pub fn find_meta(path: &str) -> Option<&'static Meta> {
    metas().find(|m| m.path == path)
}

/// The keys whose name under their control is not their key capitalized:
/// the noise's filter and the master volume.
const KEY_LABELS: [(&str, &str); 4] =
    [("masterVolume", "Volume"), ("filterFreq", "Cutoff"), ("filterQ", "Q"), ("filterType", "Type")];

/// The name under the control of field `path`: its label, a short name
/// ([`SHORT_LABELS`]), the name of its key ([`KEY_LABELS`]), else its key
/// with a capital, as every other name.
#[must_use]
pub fn field_label(path: &str) -> String {
    let short = || SHORT_LABELS.iter().find(|(p, _)| *p == path).map(|(_, label)| *label);
    let key = path.rsplit('.').next().unwrap_or(path);
    let named = || KEY_LABELS.iter().find(|(k, _)| *k == key).map(|(_, label)| *label);
    if let Some(label) = find_meta(path).and_then(|m| m.label).or_else(short).or_else(named) {
        return label.to_owned();
    }
    let mut chars = key.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// What a line of the matrix can modulate: off, every control that is
/// a target (not the LFOs', the unison's, the matrix's, the voice's nor the filter envelope's
/// stages), each with the others of its card (an oscillator's width and ring with its gain),
/// then the effects on several ([`crate::synth_preset::EFFECT_TARGETS`]).
#[must_use]
pub fn matrix_targets() -> Vec<&'static str> {
    let mut controls: Vec<&'static str> =
        metas().map(|m| m.path).filter(|p| crate::synth_preset::matrix_target_named(p) != MatrixTarget::Off).collect();
    let group = |path: &'static str| path.split_once('.').map_or(path, |(group, _)| group);
    let groups: Vec<&str> = controls.iter().map(|p| group(p)).collect();
    // A stable sort: the cards in the order they first come, their controls in theirs.
    controls.sort_by_key(|p| groups.iter().position(|g| *g == group(p)));
    std::iter::once(MATRIX_TARGET_OFF).chain(controls).chain(crate::synth_preset::EFFECT_TARGETS).collect()
}

/// What one unit of a matrix source is worth on a target, in the draft's
/// units: the synth's own swing, with an octave target in octaves (the
/// synth moves it in cents).
#[must_use]
pub fn lfo_scale(target: &str) -> f64 {
    let target = crate::synth_preset::matrix_target_named(target);
    let swing = ordrumbox_dsp::synth::lfo_swing(target);
    match target {
        MatrixTarget::Osc1Octave | MatrixTarget::Osc2Octave | MatrixTarget::Osc3Octave => swing / CENTS_PER_OCTAVE,
        _ => swing,
    }
}

/// The groups that the synth view places by name: the scope, the filter,
/// the second filter (drawn in the filter's card) and the matrix.
pub const SCOPE_GROUP: &str = "scope";
pub const FILTER_GROUP: &str = "filter";
pub const FILTER2_GROUP: &str = "filter2";
pub const MATRIX_GROUP: &str = "matrix";

/// The cards in order, and the master card's controls.
pub const GROUP_ORDER: [&str; 20] = [
    SCOPE_GROUP,
    "vco1",
    "vco2",
    "vco3",
    "voice",
    "unison",
    "fm",
    "sub",
    "noise",
    FILTER_GROUP,
    "filterEnv",
    FILTER2_GROUP,
    "envelope",
    "pitchEnv",
    "phase",
    "lfo",
    "lfo2",
    "modEnvelope",
    MATRIX_GROUP,
    "master",
];
pub const MASTER_KEYS: [&str; 1] = ["masterVolume"];

/// The keys of a preset that hold one number (each shown in a card: the
/// master's, or one of [`BORROWED_FIELDS`]); a test checks it against them.
const NUMBER_KEYS: [&str; 2] = ["masterVolume", "subGain"];

/// The fields shown last in another card than their group's: the card, the
/// field. The sub-oscillator's
/// level and wave, in the sub's card; the
/// filter envelope's amount in the filter's card, its stages in a card of
/// their own.
pub const BORROWED_FIELDS: [(&str, &str); 3] =
    [("sub", "subGain"), ("sub", "vco1.subWave"), ("filter", "filterEnv.filterEnvelopeAmount")];

/// The fields of [`BORROWED_FIELDS`] that card `group` shows.
pub fn borrowed_fields(group: &str) -> impl Iterator<Item = &'static str> + '_ {
    BORROWED_FIELDS.iter().filter(move |(card, _)| *card == group).map(|(_, path)| *path)
}

/// The card that shows field `path`, when it is not its group's.
#[must_use]
pub fn borrowing_card(path: &str) -> Option<&'static str> {
    BORROWED_FIELDS.iter().find(|(_, field)| *field == path).map(|(card, _)| *card)
}

/// A card's title.
#[must_use]
pub fn group_label(group: &str) -> String {
    match group {
        "scope" => "Scope".into(),
        "master" => "Master".into(),
        "filter" => "Filter".into(),
        "filterEnv" => "Filter Env".into(),
        "filter2" => "Filter 2".into(),
        "voice" => "Voice".into(),
        "sub" => "Sub".into(),
        "phase" => "Phase".into(),
        "fm" => "FM".into(),
        "unison" => "Unison".into(),
        "lfo" => "LFO1".into(),
        "lfo2" => "LFO2".into(),
        "matrix" => "Matrix".into(),
        "envelope" => "Envelope".into(),
        "modEnvelope" => "Mod Env".into(),
        "pitchEnv" => "Pitch Env".into(),
        "noise" => "Noise".into(),
        g if g.get(..3).is_some_and(|vco| vco.eq_ignore_ascii_case("vco"))
            && g.len() > 3
            && g[3..].chars().all(|c| c.is_ascii_digit()) =>
        {
            g.to_uppercase()
        }
        g => g.to_owned(),
    }
}

/// Where the value of list field `path` stands among `values`; the first
/// when `draft` holds none of them.
#[must_use]
pub fn chosen_index<'a>(draft: &Object, path: &str, mut values: impl Iterator<Item = &'a str>) -> usize {
    let current = get(draft, path).and_then(Value::to_text).unwrap_or_default();
    values.position(|value| value == current).unwrap_or(0)
}

/// The value at a dotted `path` of `draft`.
#[must_use]
pub fn get<'a>(draft: &'a Object, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let mut value = draft.get(parts.next()?)?;
    for part in parts {
        value = value.as_object()?.get(part)?;
    }
    Some(value)
}

#[must_use]
pub fn number(draft: &Object, path: &str) -> Option<f64> {
    get(draft, path).and_then(Value::as_f64)
}

fn text<'a>(draft: &'a Object, path: &str) -> Option<&'a str> {
    get(draft, path).and_then(Value::as_str)
}

/// The control that syncs oscillator 2 to oscillator 1: a LED, not a list.
pub const OSC2_SYNC: &str = "vco2.sync";
/// The FM algorithm's control: a number offered as a list of routings.
pub const FM_ALGORITHM: &str = "fm.algo";
/// The unison's layers: a whole number offered as a list.
pub const UNISON_COUNT: &str = "unison.count";

/// Whether oscillator 2 is synced to oscillator 1 ([`OSC2_SYNC`]).
#[must_use]
pub fn is_osc2_synced(draft: &Object) -> bool {
    text(draft, OSC2_SYNC) == Some(OSC2_SYNCS[1])
}

/// The [`OSC2_SYNC`] value that syncs oscillator 2 (`on`) or frees it.
#[must_use]
pub fn osc2_sync_value(on: bool) -> Value {
    Value::from(if on { OSC2_SYNCS[1] } else { OSC2_SYNCS[0] })
}

/// Set the value at a dotted `path` (its group must exist, unless `path`
/// is an extra field: its group is then made); whether it was set.
pub fn set(draft: &mut Object, path: &str, value: Value) -> bool {
    match path.split_once('.') {
        None => {
            draft.insert(path, value);
            true
        }
        Some((group, key)) => match draft.get_mut(group) {
            Some(Value::Object(object)) => {
                object.insert(key, value);
                true
            }
            None if is_extra(path) => {
                let mut object = Object::default();
                object.insert(key, value);
                draft.insert(group, Value::Object(object));
                true
            }
            _ => false,
        },
    }
}

/// Fill what `draft` lacks with the group defaults (`hydrate`), once its older
/// LFO settings are brought up to date ([`crate::synth_preset::legacy_modulation`]).
pub fn hydrate(draft: &mut Object) {
    crate::synth_preset::legacy_modulation::upgrade(draft);
    // Written by earlier versions when the envelope was turned back on, never read.
    draft.remove("_resetEnv");
    for (key, default) in default_values().iter() {
        let Value::Object(children) = default else {
            if draft.get(key).is_none() {
                draft.insert(key, default.clone());
            }
            continue;
        };
        let Some(Value::Object(group)) = draft.get_mut(key) else {
            draft.insert(key, default.clone());
            continue;
        };
        for (child, value) in children.iter() {
            if group.get(child).is_none() {
                group.insert(child, value.clone());
            }
        }
    }
}

/// The cards of `draft`, in order: the known ones,
/// then any other group it has (an object of fields, not a tag), by name. A
/// key of another kind (a bypass flag, a text such as a stray `profile`) is
/// kept in the preset but makes no card.
#[must_use]
pub fn groups(draft: &Object) -> Vec<String> {
    let mut groups: Vec<String> = GROUP_ORDER.iter().map(|g| (*g).to_owned()).collect();
    for (key, value) in draft.iter() {
        let is_card = matches!(value, Value::Object(_)) && !NUMBER_KEYS.contains(&key) && !TAG_KEYS.contains(&key);
        if is_card && !groups.iter().any(|g| g == key) {
            groups.push(key.to_owned());
        }
    }
    // The known cards in order, then the others by name.
    let rank = |g: &str| GROUP_ORDER.iter().position(|o| *o == g).unwrap_or(usize::MAX);
    groups.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.cmp(b)));
    groups
}

/// A card's fields: the master keys, a group's own
/// keys known to its defaults but those another card shows (then its extra
/// fields, then those it borrows), or the value itself.
#[must_use]
pub fn fields(draft: &Object, group: &str) -> Vec<String> {
    if group == "master" {
        return MASTER_KEYS.iter().map(|k| (*k).to_owned()).collect();
    }
    let extras = || EXTRA_FIELDS.iter().filter(move |(g, _)| *g == group).map(|(g, key)| format!("{g}.{key}"));
    let extras = || extras().filter(|path| borrowing_card(path).is_none());
    let defaults = default_values();
    match draft.get(group) {
        Some(Value::Object(object)) => object
            .iter()
            .filter(|(key, _)| match defaults.get(group) {
                Some(Value::Object(known)) => known.get(key).is_some(),
                // A group of extra fields alone (`filter2`, `voice`): they come last, from `extras`.
                _ => !EXTRA_FIELDS.contains(&(group, *key)),
            })
            .map(|(key, _)| format!("{group}.{key}"))
            .filter(|path| borrowing_card(path).is_none())
            .chain(extras())
            .chain(borrowed_fields(group).map(str::to_owned))
            .collect(),
        None if EXTRA_GROUPS.contains(&group) => extras().chain(borrowed_fields(group).map(str::to_owned)).collect(),
        _ => vec![group.to_owned()],
    }
}

/// An LFO of the editor: its group (its card, and its bypass flag's) and the matrix source it is.
#[derive(Debug)]
pub struct Lfo {
    pub group: &'static str,
    pub source: &'static str,
}

/// The two LFOs.
pub const LFOS: [Lfo; 2] =
    [Lfo { group: "lfo", source: MATRIX_SOURCE_LFO1 }, Lfo { group: "lfo2", source: MATRIX_SOURCE_LFO2 }];

/// The lines of the matrix of `draft` that read `source` and move something:
/// target and amount.
pub fn routes_of<'a>(draft: &'a Object, source: &'a str) -> impl Iterator<Item = (&'a str, f64)> + 'a {
    // The source first: most lines read another one, and are passed by on one look.
    (1..=MATRIX_SIZE).filter(move |&n| text(draft, &MatrixField::Source.path(n)) == Some(source)).filter_map(move |n| {
        let target = text(draft, &MatrixField::Target.path(n)).filter(|t| *t != MATRIX_TARGET_OFF)?;
        let amount = number(draft, &MatrixField::Amount.path(n)).filter(|a| *a != 0.0)?;
        Some((target, amount))
    })
}

/// Whether a line of the matrix of `draft` sends `source` somewhere.
#[must_use]
pub fn is_routed(draft: &Object, source: &str) -> bool {
    routes_of(draft, source).next().is_some()
}

/// The name of a new preset: `new_preset`.
pub const NEW_PRESET: &str = "new_preset";

/// The first of `base`, `base_1`, `base_2`… that is not one of `keys`: a new
/// preset ([`NEW_PRESET`]) or a copy (`bass_copy`) never replaces one.
#[must_use]
pub fn free_preset_name(base: &str, keys: &[&str]) -> String {
    let names = std::iter::once(base.to_owned()).chain((1..).map(|n| format!("{base}_{n}")));
    first_free(names, |name| keys.contains(&name))
}

/// The preset to show after deleting `deleted` from `keys` (sorted, before
/// the deletion): the next one, else the previous.
#[must_use]
pub fn after_delete<'a>(keys: &[&'a str], deleted: &str) -> Option<&'a str> {
    let index = keys.iter().position(|k| *k == deleted)?;
    keys.get(index + 1).or_else(|| keys.get(index.checked_sub(1)?)).copied()
}

#[cfg(test)]
mod tests;
