//! Sample, kit and synth preset files that are cut, mistyped or hold values
//! of another type or out of range: each is refused or read, never a panic,
//! and a preset that was read plays samples that are numbers, however large
//! the number it holds.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::panic::catch_unwind;
use std::sync::Arc;

use ordrumbox_core::json::{self, Object, Value};
use ordrumbox_core::{Library, Rng, Scales};
use ordrumbox_engine::offline::{self, RenderSetup};
use ordrumbox_engine::{SampleBank, SynthPresets, kits_from_json, wav};
use ordrumbox_test_support::{fixture_bytes, fixture_text};

#[path = "../../ordrumbox-core/tests/hostile/mod.rs"]
mod hostile;
use hostile::damages;

/// The bytes put in place of each byte of a WAV file's first chunks.
const HOSTILE_BYTES: [u8; 4] = [0x00, 0x01, 0x7f, 0xff];
/// The start of kick.wav damaged byte by byte: its `RIFF`, `fmt ` and `data` headers.
const HEADER_BYTES: usize = 64;
/// Random damages of the headers: four bytes of the first [`HEADER_BYTES`] each.
const RANDOM_CASES: usize = 2000;
/// The bytes of the headers of the smallest WAV file: `RIFF` (12), `fmt ` (24), `data` (8).
const MIN_HEADER_BYTES: usize = 44;

#[test]
fn a_damaged_wav_file_is_decoded_or_refused_never_a_panic() {
    let bytes = fixture_bytes(env!("CARGO_MANIFEST_DIR"), "kick.wav");
    let mut damaged: Vec<Vec<u8>> = (0..HEADER_BYTES).map(|n| bytes[..n].to_vec()).collect();
    // Cut in its samples, on and off a frame.
    damaged.extend((HEADER_BYTES..bytes.len()).step_by(997).map(|n| bytes[..n].to_vec()));
    for at in 0..HEADER_BYTES {
        for value in HOSTILE_BYTES {
            let mut copy = bytes.clone();
            copy[at] = value;
            damaged.push(copy);
        }
    }
    let mut rng = Rng::new(7);
    for _ in 0..RANDOM_CASES {
        let mut copy = bytes.clone();
        for _ in 0..4 {
            let at = rng.below(HEADER_BYTES as u64) as usize;
            copy[at] = rng.next_u64() as u8;
        }
        damaged.push(copy);
    }
    let (mut decoded, mut refused) = (0, 0);
    for (case, file) in damaged.iter().enumerate() {
        match catch_unwind(|| wav::decode(file).map(|buffer| buffer.frames())) {
            Ok(Ok(frames)) => {
                // A frame takes a byte at least, after the headers.
                let data_bytes = file.len().saturating_sub(MIN_HEADER_BYTES);
                assert!(frames <= data_bytes, "case {case}: {frames} frames out of {data_bytes} bytes of data");
                decoded += 1;
            }
            Ok(Err(_)) => refused += 1,
            Err(_) => panic!("case {case} panics: {:?}", &file[..file.len().min(HEADER_BYTES)]),
        }
    }
    assert!(decoded > 100 && refused > 100, "{decoded} decoded, {refused} refused");
}

#[test]
fn damaged_kits_are_read_or_refused_never_a_panic() {
    let kits = json::parse(
        r#"[{"name":"a","info":"i","samples":[
               {"displayName":"KICK","key":"KICK","path":"a/kick.wav","peakDb":-3,"rootMidi":31,"decay":5000},
               {"key":"SNARE","path":"a/snare.wav","gain":0.5}]},
            {"name":"web","instruments":[{"key":"CHH","url":"b/chh.wav","display_name":"hat","tune":2}]}]"#,
    )
    .unwrap();
    let silence = wav::encode(&[0.0; 8], &[0.0; 8], 8000).unwrap();
    for (what, damaged) in damages(&kits) {
        let outcome = catch_unwind(|| {
            if let Ok((kits, _)) = kits_from_json(&damaged) {
                // What was read loads its samples and is saved.
                let (bank, errors) = SampleBank::load(&kits, |_| Ok(silence.clone()));
                assert!(errors.is_empty(), "{errors:?}");
                assert_eq!(bank.samples().len(), kits.iter().map(|kit| kit.samples.len()).sum::<usize>());
                assert!(!ordrumbox_engine::kits_to_json(&kits).to_json().is_empty());
            }
        });
        assert!(outcome.is_ok(), "kits: {what} panics");
    }
}

#[test]
fn a_damaged_synth_preset_plays_numbers_or_is_refused_never_a_panic() {
    let presets = json::parse(&fixture_text(env!("CARGO_MANIFEST_DIR"), "generated_sounds.json")).unwrap();
    let (library, _) = Library::parse(
        r#"{"patterns":[{"bpm":120,"beatCount":1,"tracks":[
            {"name":"BASS","useSynth":true,"synthPreset":"P","notes":[{},{"step":2,"pitch":7}]}]}]}"#,
    )
    .unwrap();
    let (mut failures, mut played) = (Vec::new(), 0);
    // A bass, a drum, a bell.
    for key in ["BASS0", "SN", "BELL1"] {
        let preset = presets.get(key).unwrap_or_else(|| panic!("no preset {key}"));
        for (what, damaged) in damages(preset) {
            let mut file = Object::new();
            file.insert("P", damaged);
            let outcome = catch_unwind(|| {
                let Ok(synths) = SynthPresets::from_json(&Value::Object(file)) else { return None };
                let setup = RenderSetup {
                    bank: Arc::new(SampleBank::default()),
                    scales: Scales::default(),
                    synths,
                    kit: String::new(),
                    sample_rate: 8000,
                    seed: 1,
                    master: Default::default(),
                    returns: Default::default(),
                    is_binaural: false,
                };
                let (left, right) = offline::render_pattern(&library, 0, 1, &setup, None).expect("a pattern");
                Some(left.iter().chain(&right).all(|sample| sample.is_finite()))
            });
            match outcome {
                Ok(None) => {}
                Ok(Some(true)) => played += 1,
                Ok(Some(false)) => failures.push(format!("{key}: {what} plays a sample that is not a number")),
                Err(_) => failures.push(format!("{key}: {what} panics")),
            }
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
    assert!(played > 100, "only {played} damaged presets read: the test plays nothing");
}

#[test]
fn a_kit_setting_out_of_its_knob_s_range_is_brought_within_it() {
    let kits = json::parse(
        r#"[{"name":"a","samples":[{"key":"KICK","path":"a/kick.wav","gainDb":1000,"decay":1,"transpose":-3}]}]"#,
    )
    .unwrap();
    let (kits, issues) = kits_from_json(&kits).unwrap();
    let sample = &kits[0].samples[0];
    assert_eq!((sample.gain_db, sample.decay_ms, sample.transpose), (6.0, Some(20.0), -3.0));
    let said: Vec<String> = issues.iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            "[0].samples[0].gainDb: not from -24 to 6 (1000), 6 used",
            "[0].samples[0].decay: not from 20 to 5000 (1), 20 used"
        ]
    );
}
