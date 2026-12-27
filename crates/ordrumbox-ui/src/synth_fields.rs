//! The fields of the synth editor's cards: which there are, in what order
//! (the index an [`Id::SynthField`](crate::panel::Id::SynthField) names), and the control each shows as
//! (a knob, a fader, a list, a wave, a switch, a LED).

use crate::editors::FILTER_ICONS;
use crate::panel::Kind;
use crate::synth_cells::{Cell, Place};
use crate::synth_control::{field_id, knob_kind};
use crate::synth_faders;
use crate::synth_strip;
use ordrumbox_core::json::{Object, Value};
use ordrumbox_dsp::synth::SUB_OCTAVE_RANGE;
use ordrumbox_engine::synth_model as model;
use ordrumbox_engine::synth_preset::{FILTER_TYPES, WAVES};

/// Every field of the draft's cards, card after card: the index a
/// [`Id::SynthField`](crate::panel::Id::SynthField) names.
pub fn all_fields(draft: &Object) -> Vec<String> {
    model::groups(draft).iter().flat_map(|g| model::fields(draft, g)).collect()
}

/// What a field shows as: a knob, a list (values and labels, on a spin: the
/// unison's layers among them), a wave (on a spin that draws
/// it), a switch, a LED (oscillator 2's sync), or nothing (an object).
enum Field {
    Knob,
    List(Vec<(String, String)>),
    Wave,
    Switch,
    Led,
    /// No control: a field the editor does not show.
    Hidden,
}

/// The values, labels and selected index of list field `path` with `options`.
fn list_choice(draft: &Object, path: &str, options: Vec<(String, String)>) -> (Vec<String>, Vec<String>, usize) {
    let default = model::extra_default(path).filter(|_| model::get(draft, path).is_none()).map(|n| n.to_string());
    let selected = match default {
        // A number unset stands at the one it plays with.
        Some(default) => options.iter().position(|(value, _)| *value == default).unwrap_or(0),
        None => model::chosen_index(draft, path, options.iter().map(|(value, _)| value.as_str())),
    };
    let (values, labels) = options.into_iter().unzip();
    (values, labels, selected)
}

/// The sub-oscillator's wave, drawn on its spin as an oscillator's.
const SUB_WAVE: &str = "vco1.subWave";

/// The control of field `path`, by its key, the model's tables, then its value.
fn field_kind(path: &str, value: Option<&Value>) -> Field {
    let key = path.rsplit('.').next().unwrap_or(path);
    if key == "wave" || path == SUB_WAVE {
        return Field::Wave;
    }
    if model::SWITCHES.contains(&path) {
        return Field::Switch;
    }
    if path == model::OSC2_SYNC {
        return Field::Led;
    }
    if let Some(options) = list_options(path) {
        return Field::List(options);
    }
    if model::extra_default(path).is_some() {
        return Field::Knob;
    }
    match value {
        Some(Value::Number(_)) => Field::Knob,
        Some(Value::Bool(_)) => Field::Switch,
        _ => Field::Hidden,
    }
}

/// The values of list field `path` and their labels, if it is one: a list
/// of the model ([`model::choices`]), the filter types by their icons, and
/// numbers offered on a list: the FM algorithm, the unison's layers and the sub-oscillator's octave.
fn list_options(path: &str) -> Option<Vec<(String, String)>> {
    let owned = |(value, label): (&str, &str)| (value.to_owned(), label.to_owned());
    if path == model::FM_ALGORITHM {
        let labels = model::FM_ALGORITHM_LABELS.iter().enumerate();
        return Some(labels.map(|(i, (label, _))| (i.to_string(), (*label).to_owned())).collect());
    }
    if path == model::UNISON_COUNT {
        // Whole layers, 1 to the most a preset holds: saturating is meant.
        let most = model::find_meta(path).map_or(1.0, |meta| meta.max).round() as i32;
        return Some((1..=most).map(|n| (n.to_string(), n.to_string())).collect());
    }
    if path == model::SUB_OCTAVE {
        // Whole octaves: saturating is meant.
        let octaves = SUB_OCTAVE_RANGE.0 as i32..=SUB_OCTAVE_RANGE.1 as i32;
        return Some(octaves.map(|octave| (octave.to_string(), octave.to_string())).collect());
    }
    let values = model::choices(path)?;
    let labels = if values == FILTER_TYPES {
        FILTER_ICONS.to_vec()
    } else {
        model::choice_labels(path).unwrap_or_else(|| values.clone())
    };
    Some(values.into_iter().zip(labels).map(owned).collect())
}

/// The tooltip of the FM algorithm's spin (`path` `fm.algo`): its routing in full.
#[must_use]
pub fn fm_tip(draft: &Object, path: &str) -> Option<[String; 2]> {
    if path != model::FM_ALGORITHM {
        return None;
    }
    // A whole algorithm, 0 to 4: the cast saturates.
    let algorithm = model::number(draft, path).unwrap_or(0.0).round().max(0.0) as usize;
    let (_, routing) = model::FM_ALGORITHM_LABELS.get(algorithm)?;
    Some(["FM Algorithm".to_owned(), (*routing).to_owned()])
}

/// The fields whose control goes under another's, in its column: the
/// field, the one it goes under.
const STACKED: [(&str, &str); 2] = [("filter.slope", "filter.type"), ("filterEnv.curve", "filterEnv.invert")];

/// The controls of `group`, in its fields' order, as cells of a row; a
/// field of [`STACKED`] right after the one it goes under.
pub(crate) fn field_cells(
    draft: &Object,
    group: &str,
    fields: &[String],
    lfo: &impl Fn(&str) -> Option<f64>,
) -> Vec<Cell> {
    let mut cells = Vec::new();
    for path in model::fields(draft, group) {
        let Some(id) = field_id(fields, &path) else { continue };
        let mut label = model::field_label(&path);
        let kind = match field_kind(&path, model::get(draft, &path)) {
            Field::Knob => match synth_faders::letter(&path) {
                Some(letter) => {
                    letter.clone_into(&mut label);
                    synth_faders::fader_kind(draft, &path, lfo)
                }
                None => knob_kind(draft, &path, lfo),
            },
            // An LFO's waves, fewer than an oscillator's (whose strip draws its own).
            Field::Wave => {
                synth_strip::wave_spin(draft, &path, &model::choices(&path).unwrap_or_else(|| WAVES.to_vec()))
            }
            Field::List(options) => {
                let (values, labels, selected) = list_choice(draft, &path, options);
                Kind::spin(values, labels, selected)
            }
            Field::Switch => Kind::Toggle { on: model::get(draft, &path).and_then(Value::as_bool).unwrap_or(false) },
            Field::Led => Kind::Led { on: model::is_osc2_synced(draft) },
            Field::Hidden => continue,
        };
        let above = STACKED.iter().find(|(field, _)| *field == path).map(|(_, above)| *above);
        let above = above.and_then(|above| field_id(fields, above));
        match above.and_then(|above| cells.iter().position(|c: &Cell| c.id == above)) {
            Some(at) => cells.insert(at + 1, Cell { id, kind, label, place: Place::Under }),
            None => cells.push(Cell { id, kind, label, place: Place::Beside }),
        }
    }
    cells
}

/// The item of control `path` in `items`, built from `fields` (`all_fields`).
#[cfg(test)]
pub(crate) fn field_item<'a>(items: &'a [crate::panel::Item], fields: &[String], path: &str) -> &'a crate::panel::Item {
    let id = field_id(fields, path).unwrap_or_else(|| panic!("{path}"));
    crate::panel::find(items, id).unwrap_or_else(|| panic!("{path}"))
}
