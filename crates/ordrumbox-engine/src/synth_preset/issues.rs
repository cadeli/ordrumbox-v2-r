//! What of the presets of a file a patch cannot read, told when they are loaded.

use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::{Issue, refusal};
use ordrumbox_dsp::synth::patch::MATRIX_SIZE;

use super::{
    FILTER_ENV_CURVES, FILTER_TYPES, FILTER2_ROUTINGS, LFO_WAVES, MATRIX_SOURCES, MATRIX_TARGETS, MatrixField,
    NOISE_MODES, OSC2_SYNCS, SUB_WAVES, SYNC_NOTE_HZ, SYNC_OFF, SynthPresets, VOICE_MODES, WAVES, legacy_modulation,
};

/// The keys of a preset that hold a group of settings (an object).
const PRESET_GROUPS: [&str; 18] = [
    "vco1",
    "vco2",
    "vco3",
    "sub",
    "phase",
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

impl SynthPresets {
    /// What of the presets a patch cannot read, and plays as its default
    /// instead: a preset that is not an object, a group of one that is not
    /// an object, a value in a group that is not a number, text or yes/no,
    /// a name its setting does not have (a wave, a filter, a target of the matrix),
    /// a level that is not a number, an older LFO or modulation envelope
    /// target the matrix has no free line for.
    #[must_use]
    pub fn issues(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        for (key, preset) in self.iter() {
            match preset.as_object() {
                Some(preset) => preset_issues(key, preset, &mut issues),
                None => {
                    issues.push(Issue::new(key, format!("not an object ({}), plays as the defaults", preset.to_json())))
                }
            }
        }
        issues
    }
}

/// Report what of `preset`, of key `key`, cannot be read.
fn preset_issues(key: &str, preset: &Object, issues: &mut Vec<Issue>) {
    for (name, value) in preset.iter() {
        let at = format!("{key}.{name}");
        if PRESET_GROUPS.contains(&name) {
            group_issues(name, value, &at, issues);
        } else if PRESET_NUMBERS.contains(&name) && value.to_number().is_none() {
            issues.push(Issue::new(at, refusal(value)));
        }
    }
    let mut upgraded = preset.clone();
    legacy_modulation::upgrade(&mut upgraded);
    // As upgraded: an older name of a target is one the matrix has.
    if let Some(matrix) = upgraded.get("matrix").and_then(Value::as_object) {
        for n in 1..=MATRIX_SIZE {
            let targets: Vec<&str> = MATRIX_TARGETS.iter().map(|(name, _)| *name).collect();
            for (field, names) in [(MatrixField::Source, &MATRIX_SOURCES[..]), (MatrixField::Target, &targets)] {
                let named = matrix.get(&field.key(n));
                issues.extend(named.and_then(|value| name_issue(value, names, format!("{key}.{}", field.path(n)))));
            }
        }
    }
    for group in legacy_modulation::stranded(&upgraded) {
        let text = "no free line in the matrix for this target: not played";
        issues.push(Issue::new(format!("{key}.{group}.target"), text.to_owned()));
    }
}

/// Report group `value`, of name `group`, of a preset at `at` when it is not
/// an object, or a value of it no setting reads (a list, an object, `null`,
/// a name its setting does not have).
fn group_issues(group: &str, value: &Value, at: &str, issues: &mut Vec<Issue>) {
    let Some(settings) = value.as_object() else {
        issues.push(Issue::new(at, refusal(value)));
        return;
    };
    for (name, value) in settings.iter() {
        let at = format!("{at}.{name}");
        if matches!(value, Value::Array(_) | Value::Object(_) | Value::Null) {
            issues.push(Issue::new(at, refusal(value)));
        } else if let Some(names) = names_of(group, name) {
            issues.extend(name_issue(value, &names, at));
        }
    }
}

/// The names setting `key` of `group` takes, when it takes names; those of
/// the matrix are checked apart ([`preset_issues`]).
fn names_of(group: &str, key: &str) -> Option<Vec<&'static str>> {
    let names: &[&str] = match (group, key) {
        ("vco1" | "vco2" | "vco3", "wave") => &WAVES,
        ("vco1", "subWave") => &SUB_WAVES,
        ("vco2", "sync") => &OSC2_SYNCS,
        ("noise", "mode") => &NOISE_MODES,
        ("noise", "filterType") | ("filter" | "filter2", "type") => &FILTER_TYPES,
        ("filter2", "routing") => &FILTER2_ROUTINGS,
        ("filterEnv", "curve") => &FILTER_ENV_CURVES,
        ("lfo" | "lfo2", "wave") => &LFO_WAVES,
        ("lfo" | "lfo2", "sync") => {
            return Some([SYNC_OFF].into_iter().chain(SYNC_NOTE_HZ.iter().map(|(name, _)| *name)).collect());
        }
        ("voice", "mode") => &VOICE_MODES,
        _ => return None,
    };
    Some(names.to_vec())
}

/// The issue at `at` of `value`, which is none of `names`.
fn name_issue(value: &Value, names: &[&str], at: String) -> Option<Issue> {
    if value.as_str().is_some_and(|name| names.contains(&name)) {
        return None;
    }
    Some(Issue::new(at, format!("unknown name ({}), default kept; one of {}", value.to_json(), names.join(", "))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::json;

    fn issues(text: &str) -> Vec<Issue> {
        SynthPresets::from_json(&json::parse(text).unwrap()).unwrap().issues()
    }

    #[test]
    fn what_a_patch_cannot_read_is_said() {
        let text = r#"{"ok":{"vco1":{"wave":"sawtooth","gain":0.5},"subGain":"0.2"},"flat":3,
            "odd":{"filter":[1],"noise":{"mix":null},"masterVolume":"loud","style":"x","sub":2,"phase":{"vco1":[]}}}"#;
        let at: Vec<String> = issues(text).into_iter().map(|i| i.at).collect();
        assert_eq!(at, ["flat", "odd.filter", "odd.noise.mix", "odd.masterVolume", "odd.sub", "odd.phase.vco1"]);
    }

    #[test]
    fn an_unknown_name_is_said_with_those_its_setting_takes() {
        let text = r#"{"p":{"vco3":{"wave":"sawtoth"},"filter":{"type":4},"lfo":{"wave":"fold","sync":"1/8T"},
            "voice":{"mode":"legato"},"matrix":{"source1":"lfo1","target1":"filter.fr","target2":"FLT","amount1":1}}}"#;
        let issues = issues(text);
        let at: Vec<&str> = issues.iter().map(|i| i.at.as_str()).collect();
        assert_eq!(at, ["p.vco3.wave", "p.filter.type", "p.lfo.wave", "p.matrix.target1"], "FLT: an older name");
        assert_eq!(issues[1].message, "unknown name (4), default kept; one of lowpass, highpass, bandpass, notch");
    }
}
