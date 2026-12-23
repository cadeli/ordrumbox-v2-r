//! Any bytes as a WAV file: decoded or refused, never a panic, never more
//! frames than the file has bytes, and only samples that are finite numbers.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(buffer) = ordrumbox_engine::wav::decode(bytes) {
        assert!(buffer.frames() <= bytes.len(), "{} frames out of {} bytes", buffer.frames(), bytes.len());
        let mut samples = buffer.left().iter().chain(buffer.right().unwrap_or_default());
        assert!(samples.all(|s| s.is_finite()), "a sample is not a finite number");
    }
});
