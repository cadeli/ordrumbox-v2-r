//! The stems export: each track of a pattern or a song as a WAV file of its
//! own (in a song, each instrument), in a folder made for them.

use std::path::Path;
use std::time::Instant;

use ordrumbox_core::wording::count_label;
use ordrumbox_engine::offline::{self, Stereo};
use ordrumbox_engine::{Mode, wav};

use super::Session;
use super::session_files::{NO_SONG, NOTHING_TO_EXPORT, NOTHING_TO_RENDER, check_render_size, on_pattern};
use ordrumbox_system::store;

/// The name of the stem of track `index` (from 0): its position, then its name.
fn stem_file_name(index: usize, track_name: &str) -> String {
    let name = store::safe_name(track_name);
    format!("{:02}-{}.wav", index + 1, if name.is_empty() { "track" } else { &name })
}

/// A stem whose samples all stay under this is silent (a track with no
/// sound in it), and is not written.
const SILENCE: f32 = 1e-6;

impl Session {
    /// What `mode` plays as one WAV per track in the folder `dir`, before the
    /// master bus; the tracks that stay silent are left out. What was written.
    pub(super) fn write_stems(&self, mode: Mode, dir: &Path) -> Result<String, String> {
        let setup = self.render.as_ref().ok_or(NOTHING_TO_RENDER)?;
        let library = self.editor.library();
        check_render_size(offline::stems_bytes(library, mode, setup.sample_rate))?;
        let started = Instant::now();
        let stems = match mode {
            Mode::Song(index) => {
                if library.songs.get(index).is_none() {
                    return Err(NO_SONG.into());
                }
                offline::render_song_stems(library, index, setup)
            }
            Mode::Pattern(p) => self.with_auto_loops(setup.seed, |next_lines| {
                offline::render_pattern_stems(library, p, setup, Some(&mut on_pattern(next_lines)))
            }),
        };
        let why = match mode {
            Mode::Song(_) => "no playable clip",
            Mode::Pattern(_) => "the pattern plays nothing",
        };
        let stems = stems.ok_or_else(|| format!("{NOTHING_TO_EXPORT} ({why})"))?;
        let names = offline::stem_names(library, mode).unwrap_or_default();
        let audible = |(left, right): &Stereo| left.iter().chain(right).any(|s| s.abs() > SILENCE);
        let mut written = 0;
        for (index, stem) in stems.iter().enumerate().filter(|(_, stem)| audible(stem)) {
            let path = dir.join(stem_file_name(index, names.get(index).copied().unwrap_or_default()));
            let bytes = wav::encode(&stem.0, &stem.1, setup.sample_rate)
                .map_err(|e| store::failed("not exported", &path, e))?;
            store::write_atomic(&path, bytes).map_err(|e| store::failed("not exported", &path, e))?;
            written += 1;
        }
        if written == 0 {
            return Err(format!("{NOTHING_TO_EXPORT} (every track is silent)"));
        }
        Ok(format!(
            "exported {} to {} (in {:.1} s)",
            count_label(written, "stem"),
            dir.display(),
            started.elapsed().as_secs_f64()
        ))
    }
}
