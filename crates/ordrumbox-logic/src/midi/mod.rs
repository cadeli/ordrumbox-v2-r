//! Standard MIDI Files:
//! reading them, patterns from them, a pattern to one.

use ordrumbox_core::names::normalize_name;

mod export;
mod import;
pub mod smf;

pub use export::{PPQN, SIGNATURE, export};
pub use import::{Imported, import};

/// The extensions of a MIDI file, lowercase, without the dot.
pub const EXTENSIONS: [&str; 2] = ["mid", "midi"];

/// `extension` (without the dot, any case) is one of a MIDI file.
#[must_use]
pub fn is_midi_extension(extension: &str) -> bool {
    EXTENSIONS.iter().any(|e| extension.eq_ignore_ascii_case(e))
}

/// Root note of the first sample whose key the track name contains.
fn root_note(roots: &[(String, f64)], name: &str) -> Option<f64> {
    let upper = normalize_name(name);
    roots.iter().find(|(key, _)| upper.contains(&key.to_uppercase())).map(|(_, root)| *root)
}
