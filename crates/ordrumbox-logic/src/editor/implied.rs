//! What setting one thing of a track sets with it, so that it is heard: an
//! effect goes on as its type is chosen, a groove gets an amount. The same
//! for every edit of a track's settings, a view's or a tool's.

use std::borrow::Cow;

use super::Editor;
use ordrumbox_core::groove::PICKED_GROOVE_AMOUNT;
use ordrumbox_core::json::Value;
use ordrumbox_core::{DelayType, FilterType, Groove, JsonField, Pattern, ReverbType, SaturationType, Track};

/// The settings of the equalizer: one set switches it on.
const EQ_CONTROLS: [&str; 4] = ["eqLowDb", "eqMidDb", "eqMidHz", "eqHighDb"];
/// Cutoff a filter gets when switched on from its 20 Hz default, Hz (a
/// lowpass at 20 Hz is silence).
const FILTER_ON_CUTOFF: f64 = 1_000.0;
/// The amount an effect that was off goes on at when its type is chosen.
pub const FX_ON_AMOUNT: f64 = 0.5;

impl Editor {
    /// `updates` of track `t` of pattern `p`, with what they imply ([`implied`]).
    pub(super) fn with_implied<'u>(
        &self,
        p: usize,
        t: usize,
        updates: &'u [(&'u str, Value)],
    ) -> Cow<'u, [(&'u str, Value)]> {
        let Some(pattern) = self.library.patterns.get(p) else { return Cow::Borrowed(updates) };
        let Some(track) = pattern.tracks.get(t) else { return Cow::Borrowed(updates) };
        let implied = implied(pattern, track, updates);
        if implied.is_empty() { Cow::Borrowed(updates) } else { Cow::Owned([updates, &implied].concat()) }
    }
}

/// What `updates` of `track`, of `pattern`, bring with them; never a setting
/// they set themselves:
/// - the pattern's groove as the track's own, with the groove amount of a
///   track that plays the pattern's (the amount moved is the track's, and the
///   groove heard stays the same);
/// - an amount, with a groove picked on a track that had none;
/// - the equalizer on, with one of its controls;
/// - an effect that was off on, with its type; the filter, out of its bypass,
///   with a cutoff that lets something through.
fn implied(pattern: &Pattern, track: &Track, updates: &[(&str, Value)]) -> Vec<(&'static str, Value)> {
    let given = |key: &str| updates.iter().find(|(k, _)| Track::canonical_key(k) == Some(key)).map(|(_, value)| value);
    let sets = |key: &str| given(key).is_some();
    let mut implied = Vec::new();
    if sets("grooveAmount") && !sets("groove") && track.groove.is_none() {
        implied.push(("groove", pattern.groove.to_json()));
    }
    let picked = given("groove").and_then(Groove::from_json);
    if picked.is_some_and(|groove| !groove.is_straight()) && !sets("grooveAmount") && track.groove_amount == 0.0 {
        implied.push(("grooveAmount", Value::Number(PICKED_GROOVE_AMOUNT)));
    }
    if EQ_CONTROLS.into_iter().any(sets) && !sets("eqOn") && !track.eq_on {
        implied.push(("eqOn", Value::Bool(true)));
    }
    let filter = given("filterType").and_then(FilterType::from_json).filter(|&t| t != FilterType::Allpass);
    let is_shut = track.filter_type == FilterType::Allpass && track.filter_cutoff <= Track::default().filter_cutoff;
    if filter.is_some() && is_shut && !sets("filterCutoff") {
        implied.push(("filterCutoff", Value::Number(FILTER_ON_CUTOFF)));
    }
    let delay = given("delayType").and_then(DelayType::from_json).is_some_and(|t| t != DelayType::None);
    let reverb = given("reverbType").and_then(ReverbType::from_json).is_some_and(|t| t != ReverbType::None);
    let saturation = given("saturationType").and_then(SaturationType::from_json).is_some();
    let effects = [
        (delay, "delayMix", track.delay_mix),
        (reverb, "reverbMix", track.reverb_mix),
        (saturation, "saturationMix", track.saturation_drive),
    ];
    for (is_chosen, key, amount) in effects {
        if is_chosen && amount <= 0.0 && !sets(key) {
            implied.push((key, Value::Number(FX_ON_AMOUNT)));
        }
    }
    implied
}
