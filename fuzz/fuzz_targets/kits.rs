//! Any text as a kits file and as a synth presets file: refused or read,
//! never a panic, and what was read can be saved.

#![no_main]

use libfuzzer_sys::fuzz_target;
use ordrumbox_core::json;
use ordrumbox_engine::{SynthPresets, kits_from_json, kits_to_json};

fuzz_target!(|text: &str| {
    let Ok(value) = json::parse(text) else { return };
    if let Ok((kits, _)) = kits_from_json(&value) {
        json::parse(&kits_to_json(&kits).to_json()).expect("saved kits parse");
    }
    if let Ok(presets) = SynthPresets::from_json(&value) {
        json::parse(&presets.to_json().to_json()).expect("saved presets parse");
    }
});
