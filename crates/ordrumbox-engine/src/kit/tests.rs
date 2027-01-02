use super::*;
use ordrumbox_core::json;

#[test]
fn a_voice_plays_the_sample_at_its_tune_gain_and_decay() {
    let sample = KitSample { transpose: 12.0, gain_db: -6.0, decay_ms: Some(250.0), ..KitSample::default() };
    let start = sample.voice_start(3, 1.5, 0.5, 0.2);
    assert_eq!((start.sample, start.track, start.pan, start.delay_frames), (3, 0, 0.0, 0));
    assert!((start.ratio - 3.0).abs() < 1e-12, "an octave up, times 1.5: {}", start.ratio);
    assert!((f64::from(start.peak) - 0.5 * db_to_gain(-6.0)).abs() < 1e-6);
    assert_eq!((start.decay_seconds, start.length_seconds), (0.25, 0.2));
}

#[test]
fn a_sample_value_of_the_wrong_type_takes_its_default_and_is_said() {
    let text = r#"[{"name":"k","samples":[{"path":"a.wav","decay":"abc","loop":"yes","gainDb":2}]},{"name":"e"}]"#;
    let (kits, issues) = kits_from_json(&json::parse(text).unwrap()).unwrap();
    let sample = &kits[0].samples[0];
    assert_eq!((sample.decay_ms, sample.looping, sample.gain_db), (None, false, 2.0));
    let at: Vec<&str> = issues.iter().map(|i| i.at.as_str()).collect();
    assert_eq!(at, ["[0].samples[0].decay", "[0].samples[0].loop", "[1].samples"]);
}

#[test]
fn what_is_skipped_is_told() {
    let value = json::parse(r#"[{"name":"a","samples":[{"key":"k"},{"path":"a.wav"}]},{"samples":[]}]"#).unwrap();
    let (kits, issues) = kits_from_json(&value).unwrap();
    assert_eq!((kits.len(), kits[0].samples.len()), (1, 1));
    let at: Vec<_> = issues.iter().map(|i| i.at.as_str()).collect();
    assert_eq!(at, ["[0].samples[0]", "[1]"]);
    assert_eq!(kits_from_json(&json::parse("{}").unwrap()), Err("not an array of kits".to_owned()));
}

#[test]
fn a_kit_names_each_of_its_instruments_once() {
    let sample = |key: Option<&str>| KitSample { key: key.map(str::to_owned), ..KitSample::default() };
    let keys = [Some("KICK"), Some("SNARE"), Some("KICK"), None, Some("CHH")];
    let kit = Kit { samples: keys.map(sample).to_vec(), ..Kit::default() };
    assert_eq!(kit.track_names(), ["KICK", "SNARE", "CHH"]);
}

#[test]
fn kits_and_samples_load() {
    let kits = kits_from_json(
            &json::parse(
                r#"[{"name":"a","instruments":[{"key":"KICK","url":"a/k.wav","decay":5000},{"key":"SNARE","url":"a/s.wav"}]},
                    {"name":"b","instruments":[{"key":"KICK","url":"b/k.wav"},{"key":"CHH","url":"b/h.wav"},{"key":"LO_TOM","url":"b/t.wav"}]},
                    {"instruments":[]}]"#,
            )
            .unwrap(),
        ).unwrap().0;
    assert_eq!(kits.len(), 2);
    assert_eq!(kits[0].samples[1].used_decay_ms(), DEFAULT_DECAY_MS);
    assert_eq!(kits[0].samples[0].decay_ms, Some(5000.0));
    let silence = crate::wav::tests::wav(1, 1, 8_000, 16, &[0, 0]);
    let (bank, errors) = SampleBank::load(&kits, |_| Ok(silence.clone()));
    assert!(errors.is_empty());
    assert_eq!(bank.find_path("b/h.wav"), Some(3));
    assert_eq!(bank.samples()[3].kit, "b");
}

#[test]
fn load_reports_unreadable_files() {
    let kits = vec![Kit {
        name: "x".into(),
        samples: vec![KitSample {
            key: Some("K".into()),
            display_name: "k".into(),
            path: "x.wav".into(),
            decay_ms: Some(1.0),
            ..Default::default()
        }],
        ..Kit::default()
    }];
    let (bank, errors) = SampleBank::load(&kits, |_| Ok(b"garbage".to_vec()));
    assert!(bank.samples().is_empty());
    assert_eq!(errors, ["x.wav: not a RIFF/WAVE file"]);
}

#[test]
fn kit_files_round_trip() {
    let text = r#"[{"name":"real","infos":" kit","instruments":[{"display_name":"kick","key":"KICK","url":"real/kick.wav","peakDb":-3,"rootMidi":72,"decay":5000,"x":1},{"display_name":"s","key":"SNARE","url":"s.wav","gainDb":-2.5,"tune":1}]}]"#;
    let kits = kits_from_json(&json::parse(text).unwrap()).unwrap().0;
    // Read under the web version's keys, written under the current ones.
    let current = [
        ("display_name", "displayName"),
        ("infos", "info"),
        ("instruments", "samples"),
        ("url", "path"),
        ("tune", "transpose"),
    ]
    .iter()
    .fold(text.to_owned(), |text, (old, new)| text.replace(&format!("\"{old}\""), &format!("\"{new}\"")));
    assert_eq!(kits_to_json(&kits).to_json(), current);
    assert_eq!(kits_from_json(&kits_to_json(&kits)).unwrap().0, kits);
    assert_eq!(
        kits[0].to_mapping_json().to_json(),
        concat!(
            r#"{"name":"real","samples":[{"displayName":"kick","key":"KICK","path":"real/kick.wav","peakDb":-3,"#,
            r#""rootMidi":72,"decay":5000,"start":0,"end":null,"reverse":false,"loop":false,"loopStart":null,"#,
            r#""loopEnd":null,"attack":null,"hold":0,"gate":false,"gainDb":0,"transpose":0},"#,
            r#"{"displayName":"s","key":"SNARE","path":"s.wav","peakDb":null,"rootMidi":null,"decay":null,"#,
            r#""start":0,"end":null,"reverse":false,"loop":false,"loopStart":null,"loopEnd":null,"attack":null,"#,
            r#""hold":0,"gate":false,"gainDb":-2.5,"transpose":1}]}"#
        )
    );
    let (restored, _) = Kit::from_mapping_json(&kits[0].to_mapping_json()).unwrap();
    assert_eq!(restored.samples[0].decay_ms, Some(5000.0));
    assert_eq!(restored.samples[1].gain_db, -2.5);
    let missing = json::parse(r#"{"name":"n","instruments":[{"url":"a.wav"}]}"#).unwrap();
    assert_eq!(Kit::from_mapping_json(&missing), Err("No valid samples".into()));
    let unnamed = json::parse(r#"{"instruments":[{"url":"a.wav","key":"K"}]}"#).unwrap();
    assert_eq!(Kit::from_mapping_json(&unnamed), Err("Missing kit name or samples".into()));
    let defaults = json::parse(r#"{"name":"n","instruments":[{"url":"a.wav","key":"K"}]}"#).unwrap();
    assert_eq!(Kit::from_mapping_json(&defaults).unwrap().0.samples[0].display_name, "a.wav");
    let some =
        json::parse(r#"{"name":"n","samples":[{"path":"a.wav","key":"K"},{"path":"b.wav"},{"key":"S"}]}"#).unwrap();
    let (kit, issues) = Kit::from_mapping_json(&some).unwrap();
    assert_eq!(kit.samples.len(), 1);
    assert_eq!(
        issues,
        [
            Issue::new("samples[1]", "sample without a key: skipped"),
            Issue::new("samples[2]", "sample without a path: skipped")
        ]
    );
}

#[test]
fn playback_settings_round_trip_and_stay_out_of_the_file_when_default() {
    let plain = KitSample { path: "a.wav".into(), ..KitSample::default() };
    assert_eq!(plain.to_json().to_json(), r#"{"displayName":"","key":"NOT_FOUND","path":"a.wav"}"#);
    assert_eq!(plain.shape(), SampleShape::default());
    let shaped = KitSample {
        start_ms: 20.0,
        end_ms: Some(300.0),
        reverse: true,
        looping: true,
        loop_start_ms: Some(100.0),
        loop_end_ms: Some(250.0),
        attack_ms: Some(1.0),
        hold_ms: 50.0,
        gated: true,
        ..plain
    };
    let back = KitSample::from_json(&shaped.to_json(), "", &mut Vec::new()).unwrap();
    assert_eq!(back, shaped);
    let shape = back.shape();
    assert_eq!(
        (shape.start_seconds, shape.end_seconds, shape.attack_seconds, shape.hold_seconds),
        (0.02, Some(0.3), 0.001, 0.05)
    );
    assert!(shape.reverse && shape.looping);
    assert_eq!((shape.loop_start_seconds, shape.loop_end_seconds), (Some(0.1), Some(0.25)));
    assert!(back.extra.get("loop").is_none(), "known keys are not kept as extra ones");
}
