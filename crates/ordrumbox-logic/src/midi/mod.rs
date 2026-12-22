//! Standard MIDI Files:
//! reading them, patterns from them, a pattern or a song to one.

use ordrumbox_core::names::normalize_name;

mod export;
mod import;
pub mod smf;
mod song_export;

pub use export::{PPQN, SIGNATURE, export};
pub use import::{Imported, import};
pub use song_export::export_song;

/// The extensions of a MIDI file, lowercase, without the dot.
pub const EXTENSIONS: [&str; 2] = ["mid", "midi"];

/// `extension` (without the dot, any case) is one of a MIDI file.
#[must_use]
pub fn is_midi_extension(extension: &str) -> bool {
    EXTENSIONS.iter().any(|e| extension.eq_ignore_ascii_case(e))
}

/// The root notes of the samples (key, MIDI note), keys normalized as
/// `root_note` normalizes a track's name ([`normalize_name`]).
struct Roots(Vec<(String, f64)>);

impl Roots {
    fn new(roots: &[(String, f64)]) -> Self {
        Self(roots.iter().map(|(key, root)| (normalize_name(key), *root)).collect())
    }

    /// Root note of the first sample whose key the track name contains.
    fn root_note(&self, name: &str) -> Option<f64> {
        let upper = normalize_name(name);
        self.0.iter().find(|(key, _)| upper.contains(key.as_str())).map(|(_, root)| *root)
    }
}
