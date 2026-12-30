use super::power::{IMPLICIT_GAIN, LFO_ON_HZ};
use super::*;

#[test]
fn the_number_keys_are_the_master_s_and_the_borrowed_ones() {
    let shown: Vec<&str> = MASTER_KEYS.iter().copied().chain(BORROWED_FIELDS.iter().map(|(_, path)| *path)).collect();
    for key in NUMBER_KEYS {
        assert!(shown.contains(&key), "{key}");
    }
}

#[test]
fn a_wave_shape_is_two_cycles_of_it() {
    let square = wave_shape("square", 9);
    assert_eq!(square, [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, -1.0]);
    let saw = wave_shape("sawtooth", 5);
    assert_eq!(saw, [-1.0, 0.0, -1.0, 0.0, 1.0]);
    assert!(wave_shape("random", 48).iter().all(|v| (-1.0..=1.0).contains(v)));
}

#[test]
fn a_card_of_any_name_has_a_label() {
    assert_eq!(group_label("vco12"), "VCO12");
    assert_eq!(group_label("vcox"), "vcox");
    // A key read from a file, whose third byte falls inside a character.
    assert_eq!(group_label("ééé"), "ééé");
    assert_eq!(group_label("vé"), "vé");
}

#[test]
fn touching_a_control_switches_on_what_it_needs() {
    let mut d = defaults();
    assert_eq!(implicit_enable(&mut d, "vco2.wave"), ["vco2.gain", "bypassVco2"]);
    assert_eq!(number(&d, "vco2.gain"), Some(0.5));
    assert!(implicit_enable(&mut d, "vco2.wave").is_empty());
    // An LFO touched with nowhere to go is routed to the filter, on the first free line.
    assert_eq!(
        implicit_enable(&mut d, "lfo.freq"),
        ["bypassLfo1", "matrix.source1", "matrix.target1", "matrix.amount1"]
    );
    assert_eq!(text(&d, "matrix.source1"), Some("lfo1"));
    assert_eq!(text(&d, "matrix.target1"), Some("filter.freq"));
    assert!(implicit_enable(&mut d, "lfo.wave").is_empty());
    assert_eq!(
        implicit_enable(&mut d, "lfo2.sync"),
        ["bypassLfo2", "matrix.source2", "matrix.target2", "matrix.amount2"]
    );
    assert_eq!(implicit_enable(&mut d, "fm.algo"), ["fm.amount", "bypassFm"]);
    assert_eq!(implicit_enable(&mut d, "noise.filterQ"), ["noise.mix", "bypassNoise"]);
    assert_eq!(
        implicit_enable(&mut d, "modEnvelope.decay"),
        ["bypassModEnv", "matrix.source3", "matrix.target3", "matrix.amount3"]
    );
    assert_eq!(text(&d, "matrix.target3"), Some("filter.open"));
    assert!(implicit_enable(&mut d, "vco1.wave").is_empty());
}

#[test]
fn a_card_s_power_keeps_or_gives_what_makes_it_heard() {
    let mut d = defaults();
    for control in ["vco2.wave", "lfo2.sync", "fm.algo"] {
        implicit_enable(&mut d, control);
    }
    // Power: an oscillator keeps its gain, under its flag.
    toggle_card(&mut d, "vco2");
    assert!(bypassed(&d, "vco2"));
    assert_eq!((number(&d, "vco2.gain"), d.get("bypassVco2")), (Some(0.5), Some(&Value::Bool(true))));
    toggle_card(&mut d, "vco2");
    assert!(!bypassed(&d, "vco2"));
    // Silent, an oscillator is off unless it modulates; turned on, it gets a gain.
    assert!(bypassed(&d, "vco3"));
    set(&mut d, "fm.algo", Value::from(1.0));
    assert!(!bypassed(&d, "vco3"), "VCO3 modulates VCO1");
    set(&mut d, "fm.algo", Value::from(0.0));
    toggle_card(&mut d, "vco3");
    assert_eq!(number(&d, "vco3.gain"), Some(IMPLICIT_GAIN));
    // An LFO at 0 Hz is off; turned on, it moves.
    assert!(bypassed(&d, "lfo2"));
    set(&mut d, "lfo2.sync", Value::from("1/4"));
    assert!(!bypassed(&d, "lfo2"), "synced, it moves");
    set(&mut d, "lfo2.sync", Value::from(crate::synth_preset::SYNC_OFF));
    toggle_card(&mut d, "lfo2");
    assert_eq!((bypassed(&d, "lfo2"), number(&d, "lfo2.freq")), (false, Some(LFO_ON_HZ)));
    toggle_card(&mut d, "envelope");
    assert!(bypassed(&d, "envelope"));
    toggle_card(&mut d, "envelope");
    assert!(!bypassed(&d, "envelope"));
    assert_eq!(d.get("_resetEnv"), None, "nothing written that nothing reads");
    // Left by earlier versions, it goes when the preset is opened.
    d.insert("_resetEnv", Value::Bool(true));
    hydrate(&mut d);
    assert_eq!(d.get("_resetEnv"), None);
}

#[test]
fn the_defaults_play_as_a_preset_without_them() {
    assert_eq!(number(&defaults(), "masterVolume"), Some(crate::synth_preset::MASTER_VOLUME_DEFAULT));
}

#[test]
fn the_sub_and_the_filter_env_amount_show_in_other_cards() {
    let d = defaults();
    let groups = groups(&d);
    assert!(!groups.iter().any(|g| g == "subGain"), "{groups:?}");
    let mut stray = d.clone();
    stray.insert("profile", Value::from("bass"));
    stray.insert("extra", Value::Object(Object::new()));
    let stray_groups = super::groups(&stray);
    assert!(!stray_groups.iter().any(|g| g == "profile"), "a text makes no card");
    assert_eq!(stray_groups.last().map(String::as_str), Some("extra"), "an object of fields does");
    // The filter envelope's card has its stages; its amount stays in the filter's.
    let filter_env = fields(&d, "filterEnv");
    assert_eq!(filter_env.first().map(String::as_str), Some("filterEnv.attack"), "{filter_env:?}");
    assert!(!filter_env.iter().any(|f| f == "filterEnv.filterEnvelopeAmount"));
    assert_eq!(fields(&d, "master"), ["masterVolume"]);
    assert_eq!(fields(&d, "vco1").last().map(String::as_str), Some("vco1.width"));
    assert_eq!(fields(&d, "sub"), ["sub.octave", "sub.direct", "subGain", "vco1.subWave"]);
    assert_eq!(fields(&d, "filter").last().map(String::as_str), Some("filterEnv.filterEnvelopeAmount"));
    assert_eq!(borrowing_card("subGain"), Some("sub"));
}

#[test]
fn the_scope_shows_the_sync_and_the_ring() {
    let mut d = defaults();
    set(&mut d, "vco2.gain", Value::from(0.5));
    set(&mut d, "vco2.detune", Value::from(50.0));
    let plain = scope(&d, 0.0, 120.0);
    set(&mut d, "vco2.sync", Value::from("vco1"));
    let synced = scope(&d, 0.0, 120.0);
    assert_ne!(synced, plain);
    set(&mut d, "vco2.ring", Value::from(1.0));
    assert_ne!(scope(&d, 0.0, 120.0), synced);
}

#[test]
fn the_scope_plays_the_fm_and_the_drive_as_the_voice_does() {
    let mut d = defaults();
    for (path, value) in [("fm.amount", 0.5), ("vco2.gain", 0.5), ("vco3.gain", 0.5)] {
        set(&mut d, path, Value::from(value));
    }
    let at = |d: &mut Object, path: &str, value: f64| {
        set(d, path, Value::from(value));
        scope(d, 0.0, 120.0)
    };
    // An algorithm between two is rounded to the nearer, not cut down.
    let (rounded, three, two) = (at(&mut d, "fm.algo", 2.6), at(&mut d, "fm.algo", 3.0), at(&mut d, "fm.algo", 2.0));
    assert_eq!(rounded, three);
    assert_ne!(rounded, two);
    // The drive stops at full, as the voice's does.
    let (full, beyond) = (at(&mut d, "filter.drive", 1.0), at(&mut d, "filter.drive", 5.0));
    assert_eq!(beyond, full);
    assert_ne!(at(&mut d, "filter.drive", 0.5), full);
}

#[test]
fn a_new_preset_name_is_free_and_a_deleted_one_selects_a_neighbour() {
    assert_eq!(free_preset_name(NEW_PRESET, &["a"]), "new_preset");
    assert_eq!(free_preset_name(NEW_PRESET, &["new_preset", "new_preset_1"]), "new_preset_2");
    assert_eq!(free_preset_name("bass_copy", &["bass", "bass_copy"]), "bass_copy_1");
    let keys = ["a", "b", "c"];
    assert_eq!(after_delete(&keys, "b"), Some("c"));
    assert_eq!(after_delete(&keys, "c"), Some("b"));
    assert_eq!(after_delete(&keys, "a"), Some("b"));
}

#[test]
fn the_scope_and_the_envelopes_plot_what_plays() {
    let mut d = defaults();
    let wave = scope(&d, 0.0, 120.0);
    assert_eq!(wave.len(), SCOPE_POINTS);
    assert!((wave.iter().fold(0.0f64, |m, s| m.max(s.abs())) - 0.8).abs() < 1e-9);
    set(&mut d, "fm.amount", Value::from(0.5));
    set(&mut d, "vco2.gain", Value::from(0.5));
    assert_ne!(scope(&d, 0.0, 120.0), wave);
    let plot = envelope(&d, "envelope");
    assert_eq!(plot.total_seconds, 0.5);
    assert_eq!(plot.corners[2], (0.12, 1.0), "the envelope's decay to its sustain");
    let mod_env = envelope(&d, "modEnvelope").corners;
    assert_eq!(mod_env[2], (0.12, 0.0), "the mod envelope's sustain");
    let filter_env = envelope(&d, "filterEnv").corners;
    let attack = extra_value(&d, "filterEnv.attack").expect("a stage");
    assert_eq!(filter_env[1], (attack, 1.0), "unset, a stage of the filter envelope plays as its default");
}

#[test]
fn the_scope_shows_the_phases_and_the_sub() {
    let mut d = defaults();
    for (path, value) in [("vco1.wave", "sawtooth"), ("vco2.wave", "sawtooth")] {
        set(&mut d, path, Value::from(value));
    }
    set(&mut d, "vco2.gain", Value::from(1.0));
    let plain = scope(&d, 0.0, 120.0);
    set(&mut d, "phase.vco2", Value::from(0.5));
    let apart = scope(&d, 0.0, 120.0);
    assert_ne!(apart, plain, "half a cycle apart, two saws are one an octave up");
    set(&mut d, "subGain", Value::from(1.0));
    let below = scope(&d, 0.0, 120.0);
    set(&mut d, "sub.octave", Value::from(0.0));
    let level = scope(&d, 0.0, 120.0);
    assert!(apart != below && below != level);
    set(&mut d, "filter.drive", Value::from(1.0));
    let driven = scope(&d, 0.0, 120.0);
    set(&mut d, "sub.direct", Value::from(true));
    assert_ne!(scope(&d, 0.0, 120.0), driven, "past the drive");
}

#[test]
fn a_control_has_a_short_name_and_a_card_shows_only_what_it_knows() {
    let labels = ["fm.algo", "sub.octave", "lfo.retrigger", "noise.filterFreq", "masterVolume", "vco1.gain"];
    assert_eq!(labels.map(field_label), ["Algo", "Octave", "Retrig", "Cutoff", "Volume", "Gain"]);
    let named = |path| find_meta(path).and_then(|meta| meta.label);
    assert_eq!([FM_ALGORITHM, SUB_OCTAVE].map(named), [Some("Algo"), Some("Octave")]);
    let mut d = defaults();
    let known = fields(&d, "vco1");
    set(&mut d, "vco1.savedByAnother", Value::from(1.0));
    assert_eq!(fields(&d, "vco1"), known);
    assert!(MATRIX_AMOUNTS.iter().all(|meta| (meta.min, meta.max) == (-1.0, 1.0)), "either way");
}

/// Whether `a` and `b` are the same picture, rounding aside.
fn is_same_plot(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
}

#[test]
fn a_wave_is_pictured_from_its_start() {
    assert!(is_same_plot(&wave_shape("sine", 9), &[0.0, 1.0, 0.0, -1.0, 0.0, 1.0, 0.0, -1.0, 0.0]));
    assert!(is_same_plot(&wave_shape("triangle", 9), &[1.0, 0.0, -1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 1.0]));
    // Folded, a sine still crosses 0 with the sine, and turns over halfway.
    let fold = wave_shape("fold", 33);
    assert!(fold.iter().step_by(8).all(|v| v.abs() < 1e-9), "{fold:?}");
    assert!((fold[2] + fold[10]).abs() < 1e-9 && fold[2].abs() > 0.1, "{fold:?}");
}

#[test]
fn the_scope_adds_the_oscillators_and_the_sub_at_their_gains() {
    let mut d = defaults();
    for (path, value) in [
        ("vco1.gain", 0.5),
        ("vco2.gain", 0.25),
        ("vco3.gain", 0.125),
        ("vco1.octave", 0.0),
        ("vco2.octave", 1.0),
        ("vco3.octave", 2.0),
        ("vco1.detune", 0.0),
        ("vco2.detune", 0.0),
        ("vco3.detune", 0.0),
        ("phase.vco1", 0.25),
        ("subGain", 0.75),
        ("sub.octave", -1.0),
        ("filter.drive", 0.0),
        ("masterVolume", 1.0),
    ] {
        set(&mut d, path, Value::from(value));
    }
    for path in ["vco1.wave", "vco2.wave", "vco3.wave"] {
        set(&mut d, path, Value::from("sine"));
    }
    d.insert("bypassVco2", Value::Bool(false));
    d.insert("bypassVco3", Value::Bool(false));
    let sine = |cycles: f64| (std::f64::consts::TAU * cycles).sin();
    let sum = |i: usize| {
        let x = 4.0 * (i + 1) as f64 / SCOPE_POINTS as f64;
        0.5 * sine(x + 0.25) + 0.25 * sine(2.0 * x) + 0.125 * sine(4.0 * x) + 0.75 * sine(x / 2.0)
    };
    let wave: Vec<f64> = (0..SCOPE_POINTS).map(sum).collect();
    let loudest = wave.iter().fold(0.0f64, |peak, v| peak.max(v.abs()));
    let expected: Vec<f64> = wave.iter().map(|v| v / loudest).collect();
    assert!(is_same_plot(&scope(&d, 0.0, 120.0), &expected));
}

#[test]
fn the_scope_draws_a_random_value_for_each_cycle_synced_or_not() {
    let mut d = defaults();
    for (path, value) in [("vco1.gain", 0.0), ("vco2.gain", 1.0), ("vco2.detune", 0.0), ("vco2.octave", 0.0)] {
        set(&mut d, path, Value::from(value));
    }
    set(&mut d, "vco2.wave", Value::from("random"));
    d.insert("bypassVco2", Value::Bool(false));
    let held = [0.0, 1.0, 2.0, 3.0].map(ordrumbox_dsp::lfo::sample_and_hold);
    for sync in ["off", "vco1"] {
        set(&mut d, "vco2.sync", Value::from(sync));
        let plot = scope(&d, 0.0, 120.0);
        // The middle of each cycle, on the scale of the first.
        let scale = plot[128] / held[0];
        let middles = [0, 1, 2, 3].map(|cycle| plot[256 * cycle + 128] / scale);
        assert!(is_same_plot(&middles, &held), "{sync}: {middles:?} for {held:?}");
    }
}
