
use super::*;
use crate::json;

#[test]
fn step_count_reads_the_clamped_steps_per_beat_and_beats() {
    let track = Track::new("KICK", 4, 4);
    assert_eq!(track.step_count(), 16);
    let damaged = Track { steps_per_beat: 0, beat_count: -2, ..track };
    assert_eq!(damaged.step_count(), 1);
}

fn load(text: &str) -> (Track, Vec<Issue>) {
    let mut issues = Vec::new();
    let track = Track::from_json(&json::parse(text).unwrap(), "t", &mut issues).unwrap();
    (track, issues)
}

#[test]
fn an_unknown_filter_or_delay_type_is_reported_and_the_default_kept() {
    let (track, issues) = load(r#"{"filterType":"lopass","delayType":"pingpong"}"#);
    assert_eq!((track.filter_type, track.delay_type), (FilterType::Allpass, DelayType::PingPong));
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].at, "t.filterType");
    assert!(issues[0].message.starts_with(r#"unknown name ("lopass"), default kept; one of allpass, lowpass"#));
    assert_eq!(load(r#"{"filterType":"notch"}"#).0.to_json().get("filterType"), Some(&Value::from("notch")));
}

#[test]
fn the_old_toolbar_auto_flag_is_auto_mode_and_is_not_written() {
    let (track, issues) = load(r#"{"_toolbarAuto":true}"#);
    assert!(issues.is_empty() && track.auto_mode);
    assert_eq!(track.to_json().get("_toolbarAuto"), None);
    assert!(!load(r#"{"autoMode":false,"_toolbarAuto":false}"#).0.auto_mode);
}

#[test]
fn the_web_no_sample_is_no_sample() {
    assert_eq!(load(r#"{"sampleId":"NOT_DEFINED"}"#).0.sample_path, None);
    assert_eq!(load(r#"{"samplePath":""}"#).0.sample_path, None);
    assert_eq!(load(r#"{"samplePath":"real/kick.wav"}"#).0.sample_path.as_deref(), Some("real/kick.wav"));
    assert_eq!(load(r#"{"sampleId":"NOT_DEFINED"}"#).0.to_json().get("samplePath"), None);
}

#[test]
fn a_new_bass_track_is_mono() {
    assert!(Track::new("BASS", 4, 4).mono);
    assert!(Track::new("Synth Bass", 4, 4).mono);
    assert!(!Track::new("KICK", 4, 4).mono);
    assert!(!load(r#"{"name":"BASS"}"#).0.mono, "a loaded track keeps its own setting");
}

#[test]
fn a_damaged_lfo_is_reported() {
    let (_, issues) = load(r#"{"panLfo":{"freq":"fast","type":"sinus"},"volumeLfo":{"type":2,"min":0.2}}"#);
    assert_eq!(
        issues,
        [
            Issue::new("t.panLfo.freq", r#"not a number ("fast"), 1 played"#),
            Issue::new(
                "t.panLfo.type",
                r#"unknown waveform ("sinus"), sine played; one of sine, triangle, sawtooth, square, random"#
            ),
        ]
    );
}

#[test]
fn a_choke_group_is_read_written_and_bounded() {
    let (track, issues) = load(r#"{"name":"OHH","chokeGroup":2}"#);
    assert_eq!((track.choke(), issues.len()), (Some(2), 0));
    assert_eq!(track.to_json().as_object().and_then(|o| o.get("chokeGroup").cloned()), Some(Value::Number(2.0)));
    assert_eq!(Track::default().to_json().as_object().and_then(|o| o.get("chokeGroup").cloned()), None);
    let (track, issues) = load(r#"{"name":"OHH","chokeGroup":9}"#);
    assert_eq!(track.choke(), None);
    assert_eq!(issues, [Issue::new("t.chokeGroup", "past 8 (9), default kept")]);
    assert_eq!(Track { choke_group: Some(0), ..Track::default() }.choke(), None);
    assert_eq!(Track::value_range("chokeGroup"), Some((1.0, 8.0)));
}

#[test]
fn an_old_swing_is_read_as_a_groove() {
    let (track, issues) = load(r#"{"name":"HAT","swingResolution":2,"swingAmount":0.3}"#);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!((track.groove.clone(), track.groove_amount), (Some(Groove::swing(2)), 0.3));
    assert!(track.extra.is_empty(), "no key kept as unknown");
    assert_eq!(
        track.to_json().to_json(),
        r#"{"name":"HAT","groove":{"timing":[0,1]},"grooveAmount":0.3}"#,
        "written as a groove only"
    );
    let (track, _) = load(r#"{"name":"HAT","swingResolution":3,"groove":{"timing":[0,0.5]},"grooveAmount":0.3}"#);
    assert_eq!(track.groove.and_then(|g| g.swing_resolution()), None, "the groove written wins over the old grid");
    let (track, _) = load(r#"{"name":"HAT","swingResolution":1,"swingAmount":0.3}"#);
    assert_eq!(track.groove, None, "a straight swing plays the pattern's groove");
    let (_, issues) = load(r#"{"swingResolution":"two"}"#);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].at, "t.swingResolution");
}

#[test]
fn pan_comes_from_the_name_only_when_missing() {
    assert_eq!(load(r#"{"name":"SNARE"}"#).0.pan, 0.3);
    assert_eq!(load(r#"{"name":"SNARE","pan":0}"#).0.pan, 0.0);
    assert_eq!(load(r#"{"name":"SNARE","pan":"left"}"#).0.pan, 0.3);
}

#[test]
fn pan_is_saved_when_it_differs_from_the_name() {
    let saved = |text: &str| load(text).0.to_json().get("pan").cloned();
    assert_eq!(saved(r#"{"name":"KICK","pan":0}"#), None);
    assert_eq!(saved(r#"{"name":"SNARE"}"#), Some(Value::Number(0.3)));
    assert_eq!(saved(r#"{"name":"SNARE","pan":0}"#), Some(Value::Number(0.0)));
}

#[test]
fn synth_tracks_do_not_auto_assign() {
    let (track, _) = load(r#"{"useSoftSynth":true,"useAutoAssignSound":true}"#);
    assert!(!track.auto_assign);
}

#[test]
fn keeps_unknown_keys_and_reports_wrong_types() {
    let (track, issues) = load(r#"{"name":"X","custom":[1],"mono":"yes","loopAtStep":null}"#);
    assert_eq!(track.extra.get("custom"), Some(&json::parse("[1]").unwrap()));
    assert!(!track.mono);
    assert_eq!(track.loop_steps, None);
    assert_eq!(issues, [Issue::new("t.mono", "wrong type (\"yes\"), default kept")]);
    assert_eq!(track.to_json().to_json(), r#"{"name":"X","custom":[1]}"#);
}

#[test]
fn folds_steps_with_the_track_grid() {
    let (track, _) = load(r#"{"stepsPerBeat":3,"notes":[{"beatStep":7}]}"#);
    assert_eq!((track.notes[0].beat, track.notes[0].step), (2, 1));
}

#[test]
fn reads_the_web_key_names() {
    let (track, issues) =
        load(r#"{"name":"KICK","velocity":0.5,"delayDepth":0.3,"prob_pitch":10,"sat":false,"synthSoundKey":"B1"}"#);
    assert!(issues.is_empty());
    assert_eq!((track.volume, track.delay_mix, track.auto_pitch_chance), (0.5, 0.3, Chance::new(0.1)));
    assert!(!track.saturation_on);
    assert_eq!(
        track.to_json().to_json(),
        r#"{"name":"KICK","volume":0.5,"autoPitchChance":10,"delayMix":0.3,"saturationOn":false,"synthPreset":"B1"}"#
    );
    assert!(Track::is_setting("prob_pitch") && Track::is_setting("autoPitchChance"));
    assert!(Track::is_setting("auto_variation") && !Track::is_setting("scaleName"));
    assert_eq!(Track::value_range("delayDepth"), Some((0.0, 1.0)));
}

#[test]
fn a_setting_given_twice_is_reported() {
    let (track, issues) = load(r#"{"name":"KICK","volume":0.5,"velocity":0.8}"#);
    assert_eq!(track.volume, 0.8);
    assert_eq!(issues, [Issue::new("t.velocity", "same setting as an earlier key (volume), this value used")]);
}

#[test]
fn rounds_mix_parameters() {
    let (track, _) = load(r#"{"name":"KICK","velocity":0.876,"filterFreq":1234.567,"filterQ":0.707}"#);
    assert_eq!(track.to_json().to_json(), r#"{"name":"KICK","volume":0.88,"filterCutoff":1234.57}"#);
}

#[test]
fn a_setting_given_twice_says_which_value_stays() {
    let (track, issues) = load(r#"{"name":"KICK","volume":0.5,"velocity":"x"}"#);
    assert_eq!(track.volume, 0.5);
    let said: Vec<&str> = issues.iter().map(|i| i.message.as_str()).collect();
    assert_eq!(said[1..], ["same setting as an earlier key (volume), the earlier value kept"]);
    // The first one unread: the second is the setting's only value.
    let (track, issues) = load(r#"{"name":"KICK","volume":"x","velocity":0.8}"#);
    assert_eq!((track.volume, issues.len()), (0.8, 1));
}

#[test]
fn a_loop_of_no_step_is_the_whole_track() {
    let mut track = Track::new("KICK", 4, 4);
    for (loop_steps, played) in [(None, 16), (Some(6), 6), (Some(0), 16), (Some(-2), 16)] {
        track.loop_steps = loop_steps;
        assert_eq!(track.loop_step_count(), played, "{loop_steps:?}");
    }
}
