use ordrumbox_core::json;

use super::*;
use crate::kit::KitSample;

fn synths(keys: &[&str]) -> SynthPresets {
    let entries: Vec<String> = keys.iter().map(|key| format!("\"{key}\":{{}}")).collect();
    SynthPresets::from_json(&json::parse(&format!("{{{}}}", entries.join(","))).unwrap()).unwrap()
}

/// The keys of the samples offered to a track named `name`, of kits holding `keys`.
fn offered(name: &str, keys: &[&str]) -> Vec<String> {
    let sample = |(i, key): (usize, &&str)| BankSample {
        kit: "k".into(),
        sample: KitSample { key: Some((*key).into()), path: format!("{i}.wav"), ..KitSample::default() },
        buffer: ordrumbox_dsp::SampleBuffer::mono(vec![0.5], 8000).into(),
    };
    let bank = SampleBank::from_samples(keys.iter().enumerate().map(sample).collect());
    let key = |i: usize| bank.get(i).unwrap().sample.key.clone().unwrap();
    samples_for_track(name, &bank).into_iter().map(key).collect()
}

#[test]
fn a_track_is_offered_its_instrument_then_its_kind_when_they_are_few() {
    assert_eq!(offered("KICK", &["SNARE", "KICK", "BASS", "KICK"]), ["KICK", "KICK"], "never another kind");
    assert_eq!(offered("CLAVES", &["MARACAS", "SNARE", "CLAVES"]), ["CLAVES", "MARACAS"]);
    let many = [&["CLAVES"; FEW_SAMPLES][..], &["MARACAS"]].concat();
    assert_eq!(offered("CLAVES", &many), ["CLAVES"; FEW_SAMPLES]);
    assert_eq!(offered("LO_TOM", &["HI_TOM", "TOM"]), ["HI_TOM", "TOM"], "its variants");
    assert!(offered("", &["KICK"]).is_empty());
}

#[test]
fn a_track_gets_the_preset_of_its_name() {
    let presets = synths(&["BASS0", "SN", "TOM", "KICK_SYNTH", "SNARE_SYNTH", "CLAP_SYNTH", "CHH_SYNTH"]);
    let mut first = |_: usize| 0;
    for (name, want) in [("KICK", "KICK_SYNTH"), ("SNARE", "SNARE_SYNTH"), ("CLAP", "CLAP_SYNTH"), ("CHH", "CHH_SYNTH")]
    {
        assert_eq!(synth_for(name, &presets, &mut first).as_deref(), Some(want));
    }
}

#[test]
fn a_numbered_preset_plays_the_track_of_its_name() {
    let presets = synths(&["TOM", "BELL1", "BASS0", "BASS1"]);
    let (mut first, mut last) = (|_: usize| 0, |n: usize| n - 1);
    assert_eq!(synth_for("BASS", &presets, &mut first).as_deref(), Some("BASS0"));
    assert_eq!(synth_for("BASS", &presets, &mut last).as_deref(), Some("BASS1"));
}

#[test]
fn a_style_named_preset_plays_the_track_of_its_instrument() {
    let presets = synths(&["BASS_ACID", "BASS_FM", "HI_TOM", "PIANO"]);
    let (mut first, mut last) = (|_: usize| 0, |n: usize| n - 1);
    assert_eq!(synth_for("BASS", &presets, &mut first).as_deref(), Some("BASS_ACID"));
    assert_eq!(synth_for("BASS", &presets, &mut last).as_deref(), Some("BASS_FM"));
    assert_eq!(preset_match_key("HI_TOM"), "HI_TOM");
    assert_eq!(preset_match_key("HI_TOM_SYNTH"), "HI_TOM");
    assert_eq!(preset_match_key("SOME_THING"), "SOME_THING");
}

#[test]
fn a_substitute_names_what_it_stands_for() {
    assert_eq!(substitute_for("Conga", Some("TOM")).as_deref(), Some("CONGAS"));
    assert_eq!(substitute_for("Conga", Some("CONGAS")), None);
    assert_eq!(substitute_for("CONGAS", Some("HI_CONGAS")), None);
    assert_eq!(substitute_for("HI_TOM", Some("TOM")), None);
    assert_eq!(substitute_for("KICK", Some("kick")), None);
}

#[test]
fn a_melodic_track_without_its_sample_plays_its_preset() {
    let presets = synths(&["SYNTHPAD_WARM", "PERC_SYNTH"]);
    let bank = SampleBank::default();
    let track = |name: &str| Track { name: name.to_owned(), ..Track::default() };
    let mut first = |_: usize| 0;
    let pad = assign_track(&track("Pad"), &bank, "real", &presets, &mut first);
    assert_eq!(pad, synth("SYNTHPAD_WARM".into()));
    // A percussion track waits for a sample.
    assert_eq!(assign_track(&track("Perc"), &bank, "real", &presets, &mut first), TrackSound::None);
    assert!(is_melodic("Bass") && is_melodic("Bell") && !is_melodic("Kick") && !is_melodic("Loop"));
}

#[test]
fn a_sound_the_kit_lacks_comes_from_its_preset_before_another_kit() {
    let sample = |kit: &str, key: &str| BankSample {
        kit: kit.to_owned(),
        sample: crate::kit::KitSample {
            key: Some(key.to_owned()),
            path: format!("{kit}/{key}.wav"),
            ..Default::default()
        },
        buffer: ordrumbox_dsp::SampleBuffer::mono(vec![0.0], 44_100).into(),
    };
    let bank = SampleBank::from_samples(vec![sample("a", "KICK"), sample("b", "KICK"), sample("b", "TOM")]);
    let presets = synths(&["KICK_SYNTH"]);
    let track = |name: &str| Track { name: name.to_owned(), ..Track::default() };
    let mut first = |_: usize| 0;
    assert_eq!(assign_track(&track("KICK"), &bank, "a", &presets, &mut first), TrackSound::Sample(0));
    assert_eq!(
        assign_track(&track("KICK"), &bank, "c", &presets, &mut first),
        TrackSound::Synth { key: "KICK_SYNTH".into(), sample: Some(0) }
    );
    // No preset of its name: the sample of another kit.
    assert_eq!(assign_track(&track("TOM"), &bank, "a", &presets, &mut first), TrackSound::Sample(2));
}

#[test]
fn a_substitute_in_the_kit_comes_before_another_kits_sample() {
    let sample = |(kit, key): (&str, &str)| BankSample {
        kit: kit.to_owned(),
        sample: KitSample { key: Some(key.to_owned()), path: format!("{kit}/{key}.wav"), ..KitSample::default() },
        buffer: ordrumbox_dsp::SampleBuffer::mono(vec![0.0], 44_100).into(),
    };
    let sounds =
        [("a", "TOM"), ("a", "CLAP"), ("b", "CONGAS"), ("b", "KICK"), ("b", "GUITAR"), ("c", "HI_TOM"), ("c", "BASS")];
    let bank = SampleBank::from_samples(sounds.map(sample).into());
    let played = |name: &str, kit: &str| {
        let track = Track { name: name.to_owned(), ..Track::default() };
        match assign_track(&track, &bank, kit, &synths(&[]), &mut |_| 0) {
            TrackSound::Sample(i) => bank.samples()[i].sample.path.clone(),
            sound => format!("{sound:?}"),
        }
    };
    assert_eq!(played("CONGAS", "a"), "a/TOM.wav");
    assert_eq!(played("CONGAS", "b"), "b/CONGAS.wav", "its own sample first");
    assert_eq!(played("KICK", "a"), "b/KICK.wav", "a clap is no substitute for a kick");
    assert_eq!(played("GUITAR", "c"), "c/BASS.wav");
    assert_eq!(played("BASS", "a"), "c/BASS.wav", "a tom does not stand in for a melodic track");
}

#[test]
fn a_synth_track_keeps_its_sample_for_the_random_wave() {
    let sample = |kit: &str, key: &str| BankSample {
        kit: kit.to_owned(),
        sample: crate::kit::KitSample {
            key: Some(key.to_owned()),
            path: format!("{kit}/{key}.wav"),
            ..Default::default()
        },
        buffer: ordrumbox_dsp::SampleBuffer::mono(vec![0.0], 44_100).into(),
    };
    let bank = SampleBank::from_samples(vec![sample("a", "KICK"), sample("a", "SNARE"), sample("b", "SNARE")]);
    let presets = synths(&["BASS_FM"]);
    let synth_track = |name: &str| Track {
        name: name.to_owned(),
        use_synth: true,
        synth_preset: Some("BASS_FM".into()),
        ..Track::default()
    };
    // Auto-assigned: its instrument in the kit.
    let auto = assign_track(&synth_track("SNARE"), &bank, "a", &presets, &mut |_| 0);
    assert_eq!(auto, TrackSound::Synth { key: "BASS_FM".into(), sample: Some(1) });
    // Its own sample, whatever its name.
    let own = Track { auto_assign: false, sample_path: Some("b/SNARE.wav".into()), ..synth_track("KICK") };
    assert_eq!(track_sample(&own, &bank, "a"), Some(2));
    // A sample the bank lacks: back to its instrument.
    let lost = Track { sample_path: Some("gone.wav".into()), ..own };
    assert_eq!(track_sample(&lost, &bank, "a"), Some(0));
    assert_eq!(track_sample(&lost, &bank, ""), None);
    // Its instrument in another kit, and no sample of another instrument.
    assert_eq!(track_sample(&synth_track("SNARE"), &bank, "c"), Some(1));
    assert_eq!(track_sample(&synth_track("ZZZ"), &bank, "a"), None);
}

#[test]
fn a_name_nothing_matches_gets_no_preset() {
    let mut first = |_: usize| 0;
    assert_eq!(synth_for("KICK", &synths(&[]), &mut first), None);
    assert_eq!(synth_for("ZZZ", &synths(&["PIANO"]), &mut first), None);
}

#[test]
fn a_track_takes_a_sample_named_by_another_name_of_its_substitute() {
    let sample = |key: &str| BankSample {
        kit: "k".into(),
        sample: KitSample { key: Some(key.into()), path: format!("{key}.wav"), ..KitSample::default() },
        buffer: ordrumbox_dsp::SampleBuffer::mono(vec![0.5], 8000).into(),
    };
    // An organ is played by a piano, which a "Rhode" is too.
    let bank = SampleBank::from_samples(vec![sample("ZZZ"), sample("ZZRHODEZZ")]);
    assert_eq!(AutoAssign::new(&bank, "k", &mut |_| 0).sample_matching("ORGAN"), Some(1));
    assert_eq!(AutoAssign::new(&bank, "k", &mut |_| 0).sample_matching("BASS"), None);
}
