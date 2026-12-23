//! What the tests that play the demo library share: a real sample
//! (kick.wav), kits that play it for every drum of the demo, and one synth
//! preset.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "a test: a failed expectation fails the test")]
#![allow(dead_code, reason = "each test file uses what it needs of this module")]

use ordrumbox_core::json::{self, Object, Value};
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::kit::{BankSample, KitSample};
use ordrumbox_engine::{SynthPresets, wav};
use ordrumbox_test_support::{fixture_bytes, fixture_text};

/// The drums of the demo library.
pub const KEYS: [&str; 8] = ["KICK", "SNARE", "TOM", "CLAP", "COWBELL", "CHH", "OHH", "CRASH"];

/// The audio of kick.wav.
pub fn kick() -> SampleBuffer {
    wav::decode(&fixture_bytes(env!("CARGO_MANIFEST_DIR"), "kick.wav")).expect("decodes")
}

/// Kit `kit`: every drum of the demo, played by `buffer`.
pub fn drum_kit(kit: &str, buffer: &SampleBuffer) -> Vec<BankSample> {
    let sample = |key: &str| BankSample {
        kit: kit.into(),
        sample: KitSample {
            key: Some(key.into()),
            display_name: key.to_lowercase(),
            path: format!("{kit}/{key}.wav"),
            decay_ms: Some(5000.0),
            ..Default::default()
        },
        buffer: buffer.clone().into(),
    };
    KEYS.into_iter().map(sample).collect()
}

/// The preset `BASS0` of `generated_sounds.json`.
pub fn synths() -> SynthPresets {
    let presets = json::parse(&fixture_text(env!("CARGO_MANIFEST_DIR"), "generated_sounds.json")).expect("parses");
    let preset = presets.get("BASS0").cloned().expect("a preset");
    let mut presets = Object::new();
    presets.insert("BASS0", preset);
    SynthPresets::from_json(&Value::Object(presets)).unwrap()
}
