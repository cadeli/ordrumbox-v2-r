//! Any bytes as a WAV file: decoded or refused, never a panic, and never more
//! frames than the file has bytes.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(buffer) = ordrumbox_engine::wav::decode(bytes) {
        assert!(buffer.frames() <= bytes.len(), "{} frames out of {} bytes", buffer.frames(), bytes.len());
    }
});
