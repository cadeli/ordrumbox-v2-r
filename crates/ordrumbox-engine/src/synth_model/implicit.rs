//! A card switched on by a touch: a group off by default (an oscillator at
//! gain 0, FM, the noise, an LFO or a source with nowhere to go, the
//! modulation envelope, the filter envelope, filter 2) turns on when one of
//! its controls is touched.

use ordrumbox_core::json::{Object, Value};

use super::extras::implicit_enable_extra;
use super::power::{IMPLICIT_GAIN, SAVED_GAIN};
use super::{LFOS, bypassed, first_free_line, is_routed, number, set, text};
use crate::synth_preset::{MATRIX_SOURCE_MOD_ENV, MATRIX_TARGET_OFF, MatrixField, bypass_flag};

/// FM's amount when touching its algorithm switches it on.
const IMPLICIT_FM_AMOUNT: f64 = 0.3;
/// The noise's mix when touching one of its controls switches it on.
const IMPLICIT_NOISE_MIX: f64 = 0.15;
/// The amount of the route an LFO or a source of the matrix touched with
/// nowhere to go gets onto [`IMPLICIT_TARGET`].
const IMPLICIT_ROUTE_AMOUNT: f64 = 0.5;
/// The amount of the route the mod envelope gets onto [`IMPLICIT_MOD_ENV_TARGET`]: all the way.
const IMPLICIT_MOD_ENV_AMOUNT: f64 = 1.0;
/// Where a route switched on with nowhere to go lands.
const IMPLICIT_TARGET: &str = "filter.freq";
/// Where the mod envelope's route lands: the filter's opening.
const IMPLICIT_MOD_ENV_TARGET: &str = "filter.open";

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
/// onto the filter (a free line of the matrix, when no line reads it), a
/// source of the matrix with no target onto the filter, the mod envelope
/// opening the filter (a free line), and the extra controls'
/// groups ([`implicit_enable_extra`]: the filter envelope, filter 2). The
/// paths it changed, the bypass flag cleared included.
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
            changed.push(format!("{group}.gain"));
        }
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
        && !is_routed(draft, MATRIX_SOURCE_MOD_ENV)
    {
        // Onto the filter, all the way, on the first free line.
        switch_on(draft, group, &mut changed);
        changed.extend(add_route(draft, MATRIX_SOURCE_MOD_ENV, IMPLICIT_MOD_ENV_TARGET, IMPLICIT_MOD_ENV_AMOUNT));
    }
    changed
}

/// Set `settings` (path, value) of `draft`, given together, as the editor
/// sets each: a card off is switched on when one of its controls is set. The
/// order they come in tells nothing: what is given stays as given, a power,
/// a gain or a line of the matrix included.
pub fn apply_settings(draft: &mut Object, settings: &[(String, Value)]) {
    // First what says whether a card is on, for nothing to switch on what already is.
    for (path, value) in settings.iter().filter(|(path, _)| is_power(path)) {
        set(draft, path, value.clone());
    }
    let mut paths: Vec<&str> = settings.iter().map(|(path, _)| path.as_str()).collect();
    // The matrix first: a line given is a route its LFO needs no other for.
    paths.sort_by_key(|path| (!path.starts_with(MATRIX_PREFIX), *path));
    for path in paths {
        implicit_enable(draft, path);
    }
    for (path, value) in settings {
        set(draft, path, value.clone());
    }
}

/// The start of the path of a matrix's field.
const MATRIX_PREFIX: &str = "matrix.";

/// Whether setting `path` says that a card is on or off: a bypass flag, the
/// amount of what the card adds, a line of the matrix.
fn is_power(path: &str) -> bool {
    path.starts_with(MATRIX_PREFIX)
        || path.split_once('.').is_none_or(|(_, key)| matches!(key, "gain" | "amount" | "mix" | "filterEnvelopeAmount"))
}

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
