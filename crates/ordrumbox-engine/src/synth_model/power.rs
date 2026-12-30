//! The cards' power: which cards have a power button and its flag, which
//! show off (an oscillator silent and modulating nothing, an LFO at 0 Hz),
//! what turning one on or off does, and which controls do nothing as a
//! preset stands.

use ordrumbox_core::json::{Object, Value};
use ordrumbox_dsp::lfo::Wave;

use super::{LFOS, NOISE_MODES, OSCILLATORS, WAVES, bypass_flag, is_flagged, number, set, text};
use crate::synth_preset::{FILTER2_ROUTINGS, SYNC_OFF};

/// The rate an LFO turned on at 0 Hz takes, Hz.
pub(super) const LFO_ON_HZ: f64 = 1.0;

/// Where an oscillator kept its gain when older versions switched it off by
/// setting it to 0.
pub(super) const SAVED_GAIN: &str = "_savedGain";
/// The gain an oscillator off by default takes when one of its controls is touched.
pub(super) const IMPLICIT_GAIN: f64 = 0.5;

/// The gain oscillator 1, on by default, takes back when turned on: its default's.
const FIRST_OSCILLATOR_GAIN: f64 = 1.0;

/// Which cards show bypassed: a card whose bypass flag is set, an
/// oscillator at gain 0 that modulates nothing either, an LFO at 0 Hz, the
/// second filter while the preset has none.
#[must_use]
pub fn bypassed(draft: &Object, group: &str) -> bool {
    if group == "filter2" && draft.get(group).is_none() {
        return true;
    }
    let is_silent = |n| number(draft, &format!("{group}.gain")) == Some(0.0) && !is_fm_modulator(draft, n);
    is_flagged(draft, group) || vco_index(group).is_some_and(is_silent) || is_still_lfo(draft, group)
}

/// Whether `group` is an LFO that does not move: at 0 Hz, synced to nothing.
fn is_still_lfo(draft: &Object, group: &str) -> bool {
    let is_synced = text(draft, &format!("{group}.sync")).is_some_and(|sync| sync != SYNC_OFF);
    LFOS.iter().any(|lfo| lfo.group == group)
        && !is_synced
        && number(draft, &format!("{group}.freq")).is_none_or(|freq| freq <= 0.0)
}

/// Whether a card has a bypass state (a power button).
#[must_use]
pub fn has_power(group: &str) -> bool {
    bypass_flag(group).is_some()
}

/// A card turned on or off by its power button: a flagged card sets its
/// flag; an oscillator turned on that would still be silent and modulate
/// nothing gets its gain back, an LFO at 0 Hz a rate.
pub fn toggle_card(draft: &mut Object, group: &str) {
    let off = !bypassed(draft, group);
    let Some(flag) = bypass_flag(group) else { return };
    draft.insert(flag, Value::Bool(off));
    if group == "filter2" && draft.get(group).is_none() {
        draft.insert(group, Value::Object(super::extras::filter2_defaults()));
    }
    if !off && is_still_lfo(draft, group) {
        set(draft, &format!("{group}.freq"), Value::from(LFO_ON_HZ));
    }
    if !off && vco_index(group).is_some() && bypassed(draft, group) {
        let gain = if group == OSCILLATORS[0] { FIRST_OSCILLATOR_GAIN } else { IMPLICIT_GAIN };
        if let Some(Value::Object(vco)) = draft.get_mut(group) {
            let saved = vco.remove(SAVED_GAIN).and_then(|v| v.as_f64()).filter(|g| *g > 0.0);
            vco.insert("gain", Value::from(saved.unwrap_or(gain)));
        }
    }
}

/// The index of oscillator `group` (`vco1` to `vco3`), 0 to 2.
pub(super) fn vco_index(group: &str) -> Option<usize> {
    OSCILLATORS.iter().position(|g| *g == group)
}

/// Whether oscillator `n` (0 to 2) modulates another through FM in `draft`.
fn is_fm_modulator(draft: &Object, n: usize) -> bool {
    let is_fm_on = !is_flagged(draft, "fm") && number(draft, "fm.amount").unwrap_or(0.0) > 0.0;
    // A whole algorithm, 0 to 4: the cast saturates.
    let algorithm = number(draft, super::FM_ALGORITHM).unwrap_or(0.0).round().max(0.0) as usize;
    is_fm_on && ordrumbox_dsp::synth::fm_modulators(algorithm)[n]
}

/// Whether control `path` does nothing as `draft` stands: an oscillator's
/// width under a wave that has none ([`has_width`]), the noise's clock in
/// white noise, the balance of the two filters in series.
#[must_use]
pub fn is_inert(draft: &Object, path: &str) -> bool {
    match path.split_once('.') {
        Some((group, "width")) if vco_index(group).is_some() => {
            !has_width(text(draft, &format!("{group}.wave")).unwrap_or(WAVES[0]))
        }
        Some(("noise", "rate")) => text(draft, "noise.mode").unwrap_or(NOISE_MODES[0]) == NOISE_MODES[0],
        Some(("filter2", "balance")) => {
            text(draft, "filter2.routing").unwrap_or(FILTER2_ROUTINGS[0]) == FILTER2_ROUTINGS[0]
        }
        _ => false,
    }
}

/// Whether an oscillator playing the wave named `name` reads its width ([`Wave::has_width`]).
fn has_width(name: &str) -> bool {
    Wave::named(name).is_some_and(Wave::has_width)
}

#[cfg(test)]
mod tests {
    use super::super::defaults;
    use super::*;

    #[test]
    fn the_width_and_the_noise_clock_do_nothing_where_they_have_no_effect() {
        let mut d = defaults();
        assert!(is_inert(&d, "vco2.width") && is_inert(&d, "noise.rate"));
        set(&mut d, "vco2.wave", Value::from("square"));
        set(&mut d, "noise.mode", Value::from(NOISE_MODES[1]));
        assert!(!is_inert(&d, "vco2.width") && !is_inert(&d, "noise.rate"));
        assert!(is_inert(&d, "vco1.width"));
        assert!(!is_inert(&d, "vco2.gain"));
    }

    #[test]
    fn the_width_shapes_the_square_fold_warp_skew_and_tables_only() {
        const WIDTH_WAVES: [&str; 15] = [
            "square", "fold", "warp", "skew", "vowel", "organ", "resonant", "metal", "digital", "hardsync", "crash",
            "cowbell", "tom", "hitom", "ride",
        ];
        let mut d = defaults();
        for wave in WAVES {
            set(&mut d, "vco1.wave", Value::from(wave));
            assert_eq!(is_inert(&d, "vco1.width"), !WIDTH_WAVES.contains(&wave), "{wave}");
        }
    }

    #[test]
    fn the_balance_does_nothing_with_the_filters_in_series() {
        let mut d = defaults();
        assert!(is_inert(&d, "filter2.balance"));
        set(&mut d, "filter2.routing", Value::from(FILTER2_ROUTINGS[1]));
        assert!(!is_inert(&d, "filter2.balance"));
    }

    #[test]
    fn the_second_filter_keeps_its_settings_when_turned_off_and_on() {
        let mut d = defaults();
        toggle_card(&mut d, "filter2");
        set(&mut d, "filter2.freq", Value::from(3210.0));
        for is_off in [true, false] {
            toggle_card(&mut d, "filter2");
            assert_eq!((bypassed(&d, "filter2"), number(&d, "filter2.freq")), (is_off, Some(3210.0)));
        }
    }
}
