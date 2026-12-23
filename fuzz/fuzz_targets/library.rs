//! Any text as a library or project file: refused or loaded, never a panic,
//! the pass of each of its patterns stays within its bound, and what was
//! loaded is saved as a file that loads the same.

#![no_main]

use libfuzzer_sys::fuzz_target;
use ordrumbox_core::pattern_engine::MAX_PASS_HITS;
use ordrumbox_core::{Library, Rng, Scales, expand_hits};

fuzz_target!(|text: &str| {
    let Ok((library, _)) = Library::parse(text) else { return };
    for pattern in &library.patterns {
        let hits = expand_hits(pattern, 0, &mut Rng::new(0), &Scales::default());
        // The variation adds three hits at most to each it varies.
        assert!(hits.values().map(Vec::len).sum::<usize>() <= 4 * MAX_PASS_HITS, "a pass past its bound");
    }
    let saved = library.to_file_text();
    let (reloaded, _) = Library::parse(&saved).expect("a save parses");
    assert_eq!(reloaded.to_file_text(), saved, "a second save changes the file");
});
