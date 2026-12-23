//! Any text as a library or project file: refused or loaded, never a panic,
//! and what was loaded is saved as a file that loads the same.

#![no_main]

use libfuzzer_sys::fuzz_target;
use ordrumbox_core::Library;

fuzz_target!(|text: &str| {
    let Ok((library, _)) = Library::parse(text) else { return };
    let saved = library.to_file_text();
    let (reloaded, _) = Library::parse(&saved).expect("a save parses");
    assert_eq!(reloaded.to_file_text(), saved, "a second save changes the file");
});
