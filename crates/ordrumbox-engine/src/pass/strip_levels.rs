//! Values set over a strip and its LFO for one pass, one per tick: the
//! song's automation lanes, and the moves of Perform mode, write them the
//! same way. A value the whole pass holds sets the strip; values that change
//! are set tick by tick in its LFO.

use ordrumbox_core::AutomationTarget;
use ordrumbox_dsp::{StripSettings, switch_value};

use crate::strip_settings::{StripLfo, is_slap, set_strip_control, strip_control};

/// `strip` and `lfo` with the levels `levels` gives for each control other
/// than the volume, mute and solo (one per tick, in the control's unit,
/// `None` where it leaves the strip's own; empty: none for that control).
pub(super) fn set_levels(
    strip: &mut StripSettings,
    lfo: &mut StripLfo,
    levels: impl Fn(AutomationTarget) -> Vec<Option<f32>>,
) {
    let cutoffs = levels(AutomationTarget::Cutoff);
    // A cutoff level filters a track whose filter is off, as a note's lock
    // does. Such a track's strip has its cutoff open (`allpass`), so where
    // nothing is set it passes everything as before.
    if cutoffs.iter().any(Option::is_some) {
        strip.filter_on = switch_value(true);
    }
    set_per_tick(&mut strip.cutoff, &mut lfo.cutoff, &cutoffs);
    set_per_tick(&mut strip.pan, &mut lfo.pan, &levels(AutomationTarget::Pan));
    set_per_tick(&mut strip.q, &mut lfo.q, &levels(AutomationTarget::Q));
    for target in AutomationTarget::ALL {
        // A slap is one echo: no feedback to set.
        if target == AutomationTarget::DelayFeedback && is_slap(strip) {
            continue;
        }
        let Some(mut value) = strip_control(strip, target) else { continue };
        let target_levels = levels(target);
        if target_levels.is_empty() {
            continue;
        }
        // Over the control's own LFO, which goes on where the levels set nothing.
        let own = lfo.controls.iter().position(|(t, _)| *t == target);
        let mut ticks = own.map(|i| lfo.controls.swap_remove(i).1).unwrap_or_default();
        set_per_tick(&mut value, &mut ticks, &target_levels);
        set_strip_control(strip, target, value);
        if !ticks.is_empty() {
            lfo.controls.push((target, ticks));
        }
    }
}

/// A strip's value and its LFO's ticks with `levels` (one per tick, or one
/// for the whole pass) set over them: one value for the whole pass sets the
/// strip and drops its LFO; values that change are set tick by tick, the
/// LFO's own (or the strip's) where they set nothing.
pub(super) fn set_per_tick(value: &mut f32, ticks: &mut Vec<f32>, levels: &[Option<f32>]) {
    let Some(&first) = levels.first() else { return };
    if levels.iter().all(|&level| level == first) {
        if let Some(level) = first {
            *value = level;
            ticks.clear();
        }
        return;
    }
    let own = std::mem::take(ticks);
    *ticks = levels
        .iter()
        .enumerate()
        .map(|(tick, level)| level.unwrap_or_else(|| own.get(tick).copied().unwrap_or(*value)))
        .collect();
}
