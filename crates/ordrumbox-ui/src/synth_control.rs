//! A control of the synth editor by its field: its [`Id`], and the knob of a
//! numeric field.

use ordrumbox_core::json::Object;
use ordrumbox_engine::synth_model as model;

use crate::control::{Spec, Style};
use crate::panel::{Id, Kind};
use crate::synth_cells::value_text;

/// The knob of a numeric control of `draft`.
fn knob_spec(draft: &Object, meta: &model::Meta) -> Spec {
    let default = model::default_value(draft, meta.path).unwrap_or(meta.min);
    let spec = Spec::knob(meta.min, meta.max, meta.step, default);
    let spec = if meta.unit == model::FRACTION_UNIT { spec.percent() } else { spec };
    if meta.log { spec.log_full_travel() } else { spec }
}

/// The spec of the knob of numeric field `path`. A field the model has no meta
/// for (none today; a test checks every knob has one) gets a plain 0–1 knob.
pub(crate) fn path_spec(draft: &Object, path: &str) -> Spec {
    model::find_meta(path).map_or_else(|| Spec::knob(0.0, 1.0, 0.01, 0.0), |meta| knob_spec(draft, meta))
}

/// The knob of numeric field `path`, at the value an LFO gives it now if
/// one moves it; greyed out where it does nothing ([`model::is_inert`]). It
/// writes its value under it where its row has a line for it
/// ([`crate::synth_cells::VALUE_H`]), and says it in its tooltip everywhere.
pub(crate) fn knob_kind(draft: &Object, path: &str, lfo: &impl Fn(&str) -> Option<f64>) -> Kind {
    let label = model::field_label(path);
    if model::is_inert(draft, path) {
        return Kind::Disabled { label, style: Style::Knob };
    }
    let base = model::number(draft, path).or_else(|| model::extra_value(draft, path)).unwrap_or(0.0);
    let spec = path_spec(draft, path);
    let value = lfo(path).map_or(base, |m| m.clamp(spec.min, spec.max));
    let lfo_on = model::is_lfo_targeted(draft, path);
    Kind::Value { spec, value, label: Some(label), text: value_text(path, value), lfo: lfo_on }
}

/// The id of control `path`, by its place in `fields` (`all_fields`).
#[must_use]
pub fn field_id(fields: &[String], path: &str) -> Option<Id> {
    fields.iter().position(|f| f == path).map(Id::synth_field)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::Stride;

    #[test]
    fn filter_freq_knob_is_logarithmic() {
        let spec = knob_spec(&model::defaults(), model::find_meta("filter.freq").unwrap());
        // Half of the knob's travel is the middle of the three decades, not 10 kHz.
        assert_eq!(spec.drag(20.0, 100.0, Stride::Normal), 632.0);
        assert_eq!(spec.drag(20.0, 200.0, Stride::Normal), 20_000.0);
        assert!((spec.fraction(632.456) - 0.5).abs() < 1e-5);
    }
}
