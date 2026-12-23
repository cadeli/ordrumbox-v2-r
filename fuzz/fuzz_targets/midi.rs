//! Any bytes as a MIDI file: imported or refused, never a panic.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(imported) = ordrumbox_logic::midi::import("fuzz.mid", bytes, &[]) {
        assert!(!imported.message.is_empty(), "an import says what it read");
    }
});
