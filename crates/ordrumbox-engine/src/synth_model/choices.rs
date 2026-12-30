//! The synth editor's controls set from a list: which they are, the values
//! each takes and their labels.

use ordrumbox_core::json::Value;
use ordrumbox_dsp::synth::FM_ALGORITHM_COUNT;

use super::{
    FILTER_TYPES, FM_ALGORITHM, MATRIX_SIZE, MATRIX_SOURCES, NOISE_MODES, OSC2_SYNCS, OSCILLATORS, SUB_OCTAVE,
    UNISON_COUNT, WAVES, matrix_targets,
};
use crate::synth_preset::{FILTER_ENV_CURVES, FILTER2_ROUTINGS, LFO_WAVES, SUB_WAVES, SYNC_OFF, VOICE_MODES};

/// The labels of the noise's modes, in the order of [`NOISE_MODES`].
pub const NOISE_MODE_LABELS: [&str; 3] = ["Wht", "Long", "Shrt"];
/// Filter slopes, dB per octave, and their labels.
pub const FILTER_SLOPES: [(&str, &str); 2] = [("12", "12dB"), ("24", "24dB")];
/// LFO syncs, and their labels.
pub const LFO_SYNCS: [(&str, &str); 8] = [
    (SYNC_OFF, "free"),
    ("1/1", "1/1"),
    ("1/2", "1/2"),
    ("1/4", "1/4"),
    ("1/8", "1/8"),
    ("1/16", "1/16"),
    ("1/8T", "1/8T"),
    ("1/16T", "1/16T"),
];

/// The labels of the filter envelope's curves, in the order of [`FILTER_ENV_CURVES`].
pub const FILTER_ENV_CURVE_LABELS: [&str; 2] = ["Lin", "Oct"];

/// The labels of the voice's modes, in the order of [`VOICE_MODES`].
pub const VOICE_MODE_LABELS: [&str; 3] = ["Poly", "Mono", "Leg"];

/// The labels of the second filter's routings, in the order of [`FILTER2_ROUTINGS`].
pub const FILTER2_ROUTING_LABELS: [&str; 2] = ["Ser", "Par"];

/// The FM algorithms, by number: which oscillators modulate which, short
/// on a spin, then in full.
pub const FM_ALGORITHM_LABELS: [(&str, &str); FM_ALGORITHM_COUNT] =
    [("2→1", "2 → 1"), ("3→1", "3 → 1"), ("3→2", "3 → 2 → 1"), ("2+3", "2 + 3 → 1"), ("2↔1", "2 ↔ 1")];

/// The labels of the values of list control `path` ([`choices`]), in their
/// order, where they are not the values themselves.
#[must_use]
pub fn choice_labels(path: &str) -> Option<Vec<&'static str>> {
    let labels = |list: &[(&'static str, &'static str)]| list.iter().map(|(_, label)| *label).collect();
    Some(match path {
        "voice.mode" => VOICE_MODE_LABELS.to_vec(),
        "filter2.routing" => FILTER2_ROUTING_LABELS.to_vec(),
        "noise.mode" => NOISE_MODE_LABELS.to_vec(),
        "filterEnv.curve" => FILTER_ENV_CURVE_LABELS.to_vec(),
        "filter.slope" => labels(&FILTER_SLOPES),
        "lfo.sync" | "lfo2.sync" => labels(&LFO_SYNCS),
        _ => return None,
    })
}

/// The controls set from a list (`filter.slope` holds numbers).
pub const CHOICE_PATHS: [&str; 17 + 2 * MATRIX_SIZE] = [
    "vco1.wave",
    "vco2.wave",
    "vco3.wave",
    "vco1.subWave",
    "vco2.sync",
    "lfo.wave",
    "lfo2.wave",
    "filter.type",
    "noise.filterType",
    "filter.slope",
    "noise.mode",
    "filterEnv.curve",
    "lfo.sync",
    "lfo2.sync",
    "filter2.type",
    "filter2.routing",
    "voice.mode",
    "matrix.source1",
    "matrix.target1",
    "matrix.source2",
    "matrix.target2",
    "matrix.source3",
    "matrix.target3",
    "matrix.source4",
    "matrix.target4",
    "matrix.source5",
    "matrix.target5",
    "matrix.source6",
    "matrix.target6",
    "matrix.source7",
    "matrix.target7",
    "matrix.source8",
    "matrix.target8",
    "matrix.source9",
    "matrix.target9",
    "matrix.source10",
    "matrix.target10",
    "matrix.source11",
    "matrix.target11",
];

/// Whether `path` is `matrix.<name><n>` for a line `n` of the matrix.
fn is_matrix_line(path: &str, name: &str) -> bool {
    path.strip_prefix("matrix.")
        .and_then(|rest| rest.strip_prefix(name))
        // Written as the menus write it: no sign, no leading zero.
        .filter(|n| !n.starts_with(['0', '+']))
        .and_then(|n| n.parse::<usize>().ok())
        .is_some_and(|line| (1..=MATRIX_SIZE).contains(&line))
}

/// The values control `path` takes from a list, if it is one of [`CHOICE_PATHS`].
#[must_use]
pub fn choices(path: &str) -> Option<Vec<&'static str>> {
    let values = |list: &[(&'static str, &'static str)]| list.iter().map(|(value, _)| *value).collect();
    Some(match path {
        "vco1.wave" | "vco2.wave" | "vco3.wave" => WAVES.to_vec(),
        "lfo.wave" | "lfo2.wave" => LFO_WAVES.to_vec(),
        "filter.type" | "noise.filterType" | "filter2.type" => FILTER_TYPES.to_vec(),
        "voice.mode" => VOICE_MODES.to_vec(),
        "filter2.routing" => FILTER2_ROUTINGS.to_vec(),
        "filter.slope" => values(&FILTER_SLOPES),
        "noise.mode" => NOISE_MODES.to_vec(),
        "vco1.subWave" => SUB_WAVES.to_vec(),
        "filterEnv.curve" => FILTER_ENV_CURVES.to_vec(),
        "vco2.sync" => OSC2_SYNCS.to_vec(),
        "lfo.sync" | "lfo2.sync" => values(&LFO_SYNCS),
        _ if is_matrix_line(path, "source") => MATRIX_SOURCES.to_vec(),
        _ if is_matrix_line(path, "target") => matrix_targets(),
        _ => return None,
    })
}

/// Value `value` of list control `path` as a preset holds it: the slope,
/// the FM algorithm, the unison's layers, the sub-oscillator's octave and the oscillators' octaves and
/// semitones (numbers, which the editor offers on a list) hold numbers.
#[must_use]
pub fn choice_value(path: &str, value: &str) -> Value {
    let is_tuning = path
        .split_once('.')
        .is_some_and(|(group, key)| OSCILLATORS.contains(&group) && matches!(key, "octave" | "semitone"));
    let is_number = is_tuning || matches!(path, "filter.slope" | FM_ALGORITHM | UNISON_COUNT | SUB_OCTAVE);
    match value.trim().parse::<f64>() {
        Ok(number) if is_number && number.is_finite() => Value::from(number),
        _ => Value::from(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_matrix_paths_are_its_lines_in_order() {
        let lines = (1..=MATRIX_SIZE).flat_map(|n| [format!("matrix.source{n}"), format!("matrix.target{n}")]);
        let written = &CHOICE_PATHS[CHOICE_PATHS.len() - 2 * MATRIX_SIZE..];
        assert!(written.iter().copied().eq(lines.collect::<Vec<_>>().iter().map(String::as_str)));
        assert!(CHOICE_PATHS.iter().all(|path| choices(path).is_some()), "every path has its list");
    }

    #[test]
    fn labels_go_with_their_values() {
        for path in CHOICE_PATHS {
            if let (Some(values), Some(labels)) = (choices(path), choice_labels(path)) {
                assert_eq!(values.len(), labels.len(), "{path}");
            }
        }
    }

    #[test]
    fn a_choice_is_kept_as_a_preset_holds_it_and_shown_by_its_label() {
        assert_eq!(choice_value("filter.slope", "24"), Value::from(24.0));
        assert_eq!(choice_value("vco2.semitone", "-7"), Value::from(-7.0));
        assert_eq!(choice_value("vco1.wave", "sine"), Value::from("sine"));
        assert_eq!(choice_labels("filter2.routing"), Some(vec!["Ser", "Par"]));
        assert_eq!(choice_labels("vco1.wave"), None, "its values are its labels");
    }
}
