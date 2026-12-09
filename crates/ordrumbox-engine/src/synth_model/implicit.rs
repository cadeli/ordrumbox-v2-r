//! A card switched on by a touch: a group off by default (an oscillator at
//! gain 0, FM, the noise, an LFO or a source with nowhere to go, the
//! modulation envelope, the filter envelope, filter 2) turns on when one of
//! its controls is touched.

use ordrumbox_core::json::{Object, Value};

use super::extras::implicit_enable_extra;
use super::power::{IMPLICIT_GAIN, SAVED_GAIN};
use super::{LFOS, bypassed, first_free_line, is_routed, number, set, text};
use crate::synth_preset::{MATRIX_SOURCES, MATRIX_TARGET_OFF, MatrixField, bypass_flag};

/// What a group off by default is switched on at when one of its controls
/// is touched: FM's amount, the noise's mix, the amount of the route an LFO
/// or a source of the matrix gets onto the filter, and the mod envelope's.
const IMPLICIT_FM_AMOUNT: f64 = 0.3;
const IMPLICIT_NOISE_MIX: f64 = 0.15;
const IMPLICIT_ROUTE_AMOUNT: f64 = 0.5;
const IMPLICIT_MOD_ENV_AMOUNT: f64 = 1.0;
/// Where a route switched on with nowhere to go lands.
const IMPLICIT_TARGET: &str = "filter.freq";

/// Clear the bypass flag of card `group`, if it has one; added to `changed`
/// when it was set.
pub(super) fn switch_on(draft: &mut Object, group: &str, changed: &mut Vec<String>) {
    if let Some(flag) = bypass_flag(group)
        && draft.insert(flag, Value::Bool(false)) != Some(Value::Bool(false))
    {
        changed.push(flag.to_owned());
    }
}

/// A group off by default switched on when one of its controls is touched:
/// an oscillator at gain 0 to [`IMPLICIT_GAIN`], FM and the noise, an LFO
/// onto the filter (a free line of the matrix, when no line reads it), the
/// mod envelope opening the filter (a free line). The paths it changed, the
/// bypass flag cleared included.
pub fn implicit_enable(draft: &mut Object, path: &str) -> Vec<String> {
    let Some((group, key)) = path.split_once('.') else { return Vec::new() };
    if let Some(changed) = implicit_enable_extra(draft, group, key) {
        return changed;
    }
    let mut changed = Vec::new();
    let gain = |d: &Object, g: &str| number(d, &format!("{g}.gain")).unwrap_or(0.0);
    if matches!(group, "vco2" | "vco3")
        && matches!(key, "octave" | "detune" | "wave" | "width" | "ring" | "sync")
        && gain(draft, group) == 0.0
        && bypassed(draft, group)
    {
        if let Some(Value::Object(vco)) = draft.get_mut(group) {
            vco.insert("gain", Value::from(IMPLICIT_GAIN));
            vco.remove(SAVED_GAIN);
        }
        changed.push(format!("{group}.gain"));
        switch_on(draft, group, &mut changed);
    } else if group == "fm" && key == "algo" && number(draft, "fm.amount").unwrap_or(0.0) == 0.0 {
        set(draft, "fm.amount", Value::from(IMPLICIT_FM_AMOUNT));
        changed.push("fm.amount".into());
        switch_on(draft, group, &mut changed);
    } else if group == "noise"
        && (key.starts_with("filter") || matches!(key, "mode" | "rate"))
        && number(draft, "noise.mix").unwrap_or(0.0) == 0.0
    {
        set(draft, "noise.mix", Value::from(IMPLICIT_NOISE_MIX));
        changed.push("noise.mix".into());
        switch_on(draft, group, &mut changed);
    } else if let Some(lfo) = LFOS.iter().find(|lfo| lfo.group == group)
        && matches!(key, "wave" | "freq" | "sync" | "delay" | "retrigger")
        && !is_routed(draft, lfo.source)
    {
        // An LFO touched with nowhere to go: onto the filter, on the first free line.
        switch_on(draft, group, &mut changed);
        changed.extend(add_route(draft, lfo.source, IMPLICIT_TARGET, IMPLICIT_ROUTE_AMOUNT));
    } else if group == "matrix"
        && let Some(n) = key.strip_prefix("source").and_then(|n| n.parse::<usize>().ok())
        && text(draft, &MatrixField::Target.path(n)) == Some(MATRIX_TARGET_OFF)
    {
        // A source touched with nowhere to go: onto the filter (an `off` source adds nothing).
        let (target, amount) = (MatrixField::Target.path(n), MatrixField::Amount.path(n));
        set(draft, &target, Value::from(IMPLICIT_TARGET));
        changed.push(target);
        if number(draft, &amount).unwrap_or(0.0) == 0.0 {
            set(draft, &amount, Value::from(IMPLICIT_ROUTE_AMOUNT));
            changed.push(amount);
        }
    } else if group == "modEnvelope"
        && matches!(key, "attack" | "decay" | "sustain" | "release")
        && !is_routed(draft, MOD_ENV_SOURCE)
    {
        // Onto the filter, all the way, on the first free line.
        switch_on(draft, group, &mut changed);
        changed.extend(add_route(draft, MOD_ENV_SOURCE, "filter.open", IMPLICIT_MOD_ENV_AMOUNT));
    }
    changed
}

/// The matrix source the modulation envelope is.
const MOD_ENV_SOURCE: &str = MATRIX_SOURCES[4];

/// Set the first free line of the matrix of `draft` ([`first_free_line`])
/// to `source` → `target` at `amount`; the paths it changed (none when every
/// line is in use).
fn add_route(draft: &mut Object, source: &str, target: &str, amount: f64) -> Vec<String> {
    let Some(n) = first_free_line(draft) else { return Vec::new() };
    let fields = [
        (MatrixField::Source, Value::from(source)),
        (MatrixField::Target, Value::from(target)),
        (MatrixField::Amount, Value::from(amount)),
    ];
    fields
        .into_iter()
        .map(|(field, value)| {
            let path = field.path(n);
            set(draft, &path, value);
            path
        })
        .collect()
}
