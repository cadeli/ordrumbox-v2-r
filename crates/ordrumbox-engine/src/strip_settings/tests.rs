
use super::*;

#[test]
fn a_note_without_lock_puts_back_what_the_lock_before_switched_on() {
    let base = StripSettings { filter_on: 0.0, reverb_on: 0.0, ..StripSettings::default() };
    let mut target = base;
    let lock = StripLock { cutoff: Some(500.0), reverb_mix: Some(0.5), delay_mix: None };
    lock.apply(&base, &mut target);
    assert_eq!((target.filter_on, target.cutoff, target.reverb_on), (1.0, 500.0, 1.0));
    StripLock::default().apply(&base, &mut target);
    assert_eq!(target, base);
}

#[test]
fn a_lock_holds_over_an_lfo_and_leaves_what_it_does_not_lock() {
    let lock = StripLock { cutoff: Some(500.0), reverb_mix: None, delay_mix: Some(0.7) };
    let mut target = StripSettings { cutoff: 3_000.0, reverb_mix: 0.4, delay_mix: 0.1, ..StripSettings::default() };
    lock.hold(&mut target);
    assert_eq!((target.cutoff, target.reverb_mix, target.delay_mix), (500.0, 0.4, 0.7));
    // A delay that is off stays off.
    let mut off = StripSettings { delay_on: 0.0, delay_mix: 0.1, ..StripSettings::default() };
    lock.hold(&mut off);
    assert_eq!(off.delay_mix, 0.1);
}

#[test]
fn defaults_are_a_clean_strip() {
    let s = strip_settings(&Track::default(), 120.0);
    assert_eq!(s.cutoff, 20_000.0);
    assert_eq!((s.saturation_on, s.reverb_mix, s.delay_mix), (0.0, 0.0, 0.0));
    assert_eq!((s.volume, s.pan), (1.0, 0.0));
}

#[test]
fn delay_follows_the_tempo() {
    let track = Track { delay_type: DelayType::PingPong, delay_beats: 0.5, delay_mix: 0.4, ..Track::default() };
    let s = strip_settings(&track, 120.0);
    assert_eq!((s.delay_left_seconds, s.delay_right_seconds, s.delay_mode, s.delay_mix), (0.25, 0.25, 2.0, 0.4));
    assert_eq!((s.delay_mono_in, s.delay_feedback), (1.0, 0.4));
}

#[test]
fn a_delay_without_amount_is_set_up_silent_and_none_is_off() {
    let silent = strip_settings(&Track { delay_beats: 0.5, delay_mix: 0.0, ..Track::default() }, 120.0);
    assert_eq!((silent.delay_on, silent.delay_mix, silent.delay_left_seconds), (1.0, 0.0, 0.25));
    let none = Track { delay_type: DelayType::None, reverb_type: ReverbType::None, delay_mix: 0.5, ..Track::default() };
    let none = strip_settings(&none, 120.0);
    assert_eq!((none.delay_on, none.delay_mix, none.reverb_on, none.reverb_mix), (0.0, 0.0, 0.0, 0.0));
}

#[test]
fn the_saturation_amount_reads_back() {
    let mut s = StripSettings::default();
    assert_eq!(saturation_amount(&s), 0.0);
    set_saturation(&mut s, 0.25);
    assert_eq!((s.saturation_drive, s.saturation_on, saturation_amount(&s)), (2.5, 1.0, 0.25));
}

#[test]
fn the_equalizer_is_flat_when_off_and_stays_in_its_range() {
    let track = Track { eq_low_db: 4.0, eq_mid_db: -30.0, eq_mid_hz: 400.0, eq_high_db: f64::NAN, ..Track::default() };
    let gains = |s: StripSettings| (s.eq_low_db, s.eq_mid_db, s.eq_high_db);
    let s = strip_settings(&track, 120.0);
    assert_eq!((gains(s), s.eq_mid_hz), ((4.0, -12.0, 0.0), 400.0));
    let off = Track { eq_on: false, ..track };
    assert_eq!(gains(strip_settings(&off, 120.0)), (0.0, 0.0, 0.0));
}

#[test]
fn the_saturation_s_settings_stay_in_their_range_and_a_lane_leaves_them() {
    let track = Track {
        saturation_type: SaturationType::Fold,
        saturation_bias: 0.5,
        saturation_tone: f64::NAN,
        saturation_split_hz: 5.0,
        saturation_blend: 0.25,
        saturation_output_db: 40.0,
        ..Track::default()
    };
    let shape = |s: &StripSettings| {
        let levels = (s.saturation_blend, s.saturation_output_db);
        (s.saturation_type, s.saturation_bias, s.saturation_tone, s.saturation_split_hz, levels)
    };
    let expected = (4.0, 0.5, 0.0, 20.0, (0.25, 12.0));
    let mut s = strip_settings(&track, 120.0);
    assert_eq!((shape(&s), s.saturation_on), (expected, 0.0), "no drive: off");
    set_strip_control(&mut s, AutomationTarget::Saturation, 0.5);
    assert_eq!((shape(&s), s.saturation_on), (expected, 1.0));
}

#[test]
fn the_bitcrush_and_clip_follow_the_saturation_led() {
    let crushed = Track { bitcrush: 0.4, hard_clip: 0.6, ..Track::default() };
    let on = strip_settings(&crushed, 120.0);
    assert_eq!((on.crush, on.clip), (0.4, 0.6));
    let off = strip_settings(&Track { saturation_on: false, ..crushed }, 120.0);
    assert_eq!((off.crush, off.clip), (0.0, 0.0));
}

#[test]
fn the_compressor_takes_the_tracks_settings() {
    let track = Track { comp_mix: 0.7, comp_threshold_db: -30.0, comp_attack_ms: 5.0, ..Track::default() };
    let s = strip_settings(&track, 120.0);
    assert_eq!((s.comp_mix, s.comp_threshold_db, s.comp_ratio), (0.7, -30.0, 4.0));
    assert_eq!((s.comp_attack_seconds, s.comp_release_seconds), (0.005, 0.1));
    assert_eq!(strip_settings(&Track::default(), 120.0).comp_mix, 0.0);
}

#[test]
fn each_delay_type_sounds_its_own() {
    let delay = |kind: DelayType| {
        let track = Track { delay_type: kind, delay_mix: 0.5, delay_feedback: 0.7, ..Track::default() };
        strip_settings(&track, 120.0)
    };
    let (slap, tape, ping_pong) = (delay(DelayType::Slap), delay(DelayType::Tape), delay(DelayType::PingPong));
    assert_eq!((slap.delay_feedback, slap.delay_wow_seconds), (0.0, 0.0));
    assert_eq!((tape.delay_feedback, tape.delay_wow_seconds, tape.delay_tone), (0.7, TAPE_WOW_SECONDS, TAPE_TONE));
    assert_eq!((ping_pong.delay_feedback, ping_pong.delay_mono_in), (0.7, 1.0));
}

#[test]
fn a_delay_too_long_halves_its_beats() {
    assert_eq!(delay_beats_used(4.0, 120.0), 4.0);
    assert_eq!(delay_beats_used(4.0, 90.0), 2.0);
    assert_eq!(delay_beats_used(4.0, 20.0), 0.5);
    let track = Track { delay_beats: 4.0, delay_mix: 0.5, ..Track::default() };
    assert_eq!(strip_settings(&track, 60.0).delay_left_seconds, 2.0);
}

#[test]
fn each_reverb_type_sounds_its_own() {
    let reverb = |reverb_type| strip_settings(&Track { reverb_type, reverb_mix: 0.5, ..Track::default() }, 120.0);
    use ReverbType::{Gated, Hall, Plate, Spring};
    assert!(reverb(Gated).reverb_gate_seconds > 0.0 && reverb(Hall).reverb_gate_seconds == 0.0);
    assert!(reverb(Spring).reverb_dispersion > 0.0 && reverb(Plate).reverb_dispersion == 0.0);
    assert!(reverb(Hall).reverb_predelay_seconds > reverb(Plate).reverb_predelay_seconds);
    assert_eq!(strip_settings(&Track::default(), 120.0).filter_on, 0.0);
}

#[test]
fn volume_pan_cutoff_and_q_are_finite_and_in_range() {
    let wild = |volume, pan, filter_cutoff, filter_q| {
        let track =
            Track { volume, pan, filter_cutoff, filter_q, filter_type: FilterType::Lowpass, ..Track::default() };
        let s = strip_settings(&track, 120.0);
        [s.volume, s.pan, s.cutoff, s.q]
    };
    let (min, max) = (StripSettings::MIN, StripSettings::MAX);
    assert_eq!(wild(f64::NAN, f64::NAN, f64::NAN, f64::INFINITY), [1.0, 0.0, min.cutoff, min.q]);
    assert_eq!(wild(3.0, 2.0, 5.0, 50.0), [max.volume, max.pan, min.cutoff, max.q]);
    assert_eq!(wild(-1.0, -2.0, 90_000.0, 0.1), [min.volume, min.pan, max.cutoff, min.q]);
}

#[test]
fn an_lfo_on_a_wild_setting_stays_in_range() {
    let lfo = ordrumbox_core::json::parse(r#"{"freq":1,"min":0,"max":0,"type":"sine"}"#).unwrap();
    let track = Track {
        pan: f64::NAN,
        filter_cutoff: 1.0,
        pan_lfo: lfo.as_object().cloned(),
        filter_cutoff_lfo: lfo.as_object().cloned(),
        ..Track::default()
    };
    let l = strip_lfo(0, &track, 0, 1).unwrap();
    assert_eq!((l.pan[0], l.cutoff[0]), (0.0, StripSettings::MIN.cutoff));
}

#[test]
fn lfo_values_per_tick() {
    let lfo = ordrumbox_core::json::parse(r#"{"freq":1,"min":-0.5,"max":0.5,"type":"sine"}"#).unwrap();
    let track = Track { pan: 0.8, pan_lfo: lfo.as_object().cloned(), ..Track::default() };
    let four_beats = 4 * ordrumbox_core::steps::TICK;
    let l = strip_lfo(2, &track, 0, four_beats).unwrap();
    assert_eq!((l.track, l.pan.len(), l.volume.len()), (2, four_beats as usize, 0));
    assert_eq!(l.pan[0], 0.3); // sine starts at its minimum
    assert_eq!(l.pan[four_beats as usize / 2], 1.0); // 0.8 + 0.5, clamped
    assert!(strip_lfo(0, &Track::default(), 0, four_beats).is_none());
}

#[test]
fn each_strip_lfo_fills_its_own_values_only() {
    let lfo = |min: f64, max: f64| {
        ordrumbox_core::json::parse(&format!(r#"{{"freq":1,"min":{min},"max":{max},"type":"sine"}}"#))
            .unwrap()
            .as_object()
            .cloned()
    };
    let ticks = ordrumbox_core::steps::TICK;
    let lengths = |track: &Track| {
        let l = strip_lfo(0, track, 0, ticks).unwrap();
        [l.volume.len(), l.pan.len(), l.cutoff.len(), l.q.len()]
    };
    let n = ticks as usize;
    assert_eq!(lengths(&Track { volume_lfo: lfo(0.0, 1.0), ..Track::default() }), [n, 0, 0, 0]);
    assert_eq!(lengths(&Track { pan_lfo: lfo(-1.0, 1.0), ..Track::default() }), [0, n, 0, 0]);
    assert_eq!(lengths(&Track { filter_cutoff_lfo: lfo(0.0, 1.0), ..Track::default() }), [0, 0, n, 0]);
    assert_eq!(lengths(&Track { filter_q_lfo: lfo(0.0, 1.0), ..Track::default() }), [0, 0, 0, n]);
    let silent = Track { volume_lfo: lfo(0.0, 1.0), ..Track::default() };
    assert!(strip_lfo(0, &silent, 0, ticks).unwrap().silenced().is_none(), "a silent track gets no volume LFO");
}

#[test]
fn the_sends_and_the_delay_swing_between_the_ends_of_their_lfos() {
    let lfo = ordrumbox_core::json::parse(r#"{"sync":"1/1","min":0.2,"max":1}"#).unwrap().as_object().cloned();
    let mut track = Track {
        echo_send: 0.5,
        echo_send_lfo: lfo.clone(),
        reverb_send_lfo: lfo.clone(),
        delay_mix_lfo: lfo.clone(),
        delay_feedback_lfo: lfo,
        ..Track::default()
    };
    let half_cycle = 2 * ordrumbox_core::steps::TICK as usize;
    let at = |track: &Track, tick: usize| {
        let mut settings = strip_settings(track, 120.0);
        strip_lfo(0, track, 0, 4 * ordrumbox_core::steps::TICK).unwrap().apply(tick, &mut settings);
        [settings.echo_send, settings.reverb_send, settings.delay_mix, settings.delay_feedback]
    };
    assert_eq!(at(&track, 0), [0.2; 4], "in place of the track's own");
    assert_eq!(at(&track, half_cycle), [1.0, 1.0, 1.0, 0.95], "the feedback at its highest");
    track.delay_type = DelayType::Slap;
    assert_eq!(at(&track, half_cycle)[3], 0.0, "a slap is one echo");
}

/// A track setting the strip plays as one of its parameters: the key,
/// the parameter, and the factor from the track's unit to the strip's.
type Mapped = (&'static str, fn(&StripSettings) -> f32, f64);

/// The settings `strip_settings` bounds with `guarded`: the strip's range
/// is the clamp, so it must be the one an edit clamps to.
const GUARDED: [Mapped; 12] = [
    ("pan", |s| s.pan, 1.0),
    ("filterCutoff", |s| s.cutoff, 1.0),
    ("filterQ", |s| s.q, 1.0),
    ("eqLowDb", |s| s.eq_low_db, 1.0),
    ("eqMidDb", |s| s.eq_mid_db, 1.0),
    ("eqMidHz", |s| s.eq_mid_hz, 1.0),
    ("eqHighDb", |s| s.eq_high_db, 1.0),
    ("saturationBias", |s| s.saturation_bias, 1.0),
    ("saturationTone", |s| s.saturation_tone, 1.0),
    ("saturationSplitHz", |s| s.saturation_split_hz, 1.0),
    ("saturationBlend", |s| s.saturation_blend, 1.0),
    ("saturationOutputDb", |s| s.saturation_output_db, 1.0),
];

/// The other settings played as one parameter: what an edit allows must
/// fit in the strip's range (the volume's goes higher, for its LFO).
const WITHIN: [Mapped; 13] = [
    ("volume", |s| s.volume, 1.0),
    ("compMix", |s| s.comp_mix, 1.0),
    ("compThresholdDb", |s| s.comp_threshold_db, 1.0),
    ("compRatio", |s| s.comp_ratio, 1.0),
    ("compAttackMs", |s| s.comp_attack_seconds, 0.001),
    ("compReleaseMs", |s| s.comp_release_seconds, 0.001),
    ("duckAmount", |s| s.duck_amount, 1.0),
    ("duckReleaseMs", |s| s.duck_release_seconds, 0.001),
    ("delayFeedback", |s| s.delay_feedback, 1.0),
    ("delayMix", |s| s.delay_mix, 1.0),
    ("reverbMix", |s| s.reverb_mix, 1.0),
    ("bitcrush", |s| s.crush, 1.0),
    ("hardClip", |s| s.clip, 1.0),
];

/// The range of `key` an edit clamps to, in the strip's unit.
fn track_range(key: &str, factor: f64) -> (f32, f32) {
    let (min, max) = Track::value_range(key).unwrap_or_else(|| panic!("{key} has no range"));
    ((min * factor) as f32, (max * factor) as f32)
}

fn strip_range(field: fn(&StripSettings) -> f32) -> (f32, f32) {
    (field(&StripSettings::MIN), field(&StripSettings::MAX))
}

#[test]
fn a_guarded_setting_has_the_range_of_its_edit() {
    for (key, field, factor) in GUARDED {
        assert_eq!(track_range(key, factor), strip_range(field), "{key}");
    }
}

#[test]
fn what_an_edit_allows_the_strip_plays() {
    for (key, field, factor) in WITHIN {
        let ((min, max), (strip_min, strip_max)) = (track_range(key, factor), strip_range(field));
        assert!(strip_min <= min && max <= strip_max, "{key}: {min}..{max} outside {strip_min}..{strip_max}");
    }
}
