//! The stems export: each track of a pattern or a song as a WAV file of its
//! own, in a folder made for them.

use std::path::Path;
use std::time::Instant;

use ordrumbox_core::Library;
use ordrumbox_core::wording::count_label;
use ordrumbox_engine::offline::{self, Stereo};
use ordrumbox_engine::{Mode, wav};

use super::Session;
use super::session_files::{NOTHING_TO_EXPORT, NOTHING_TO_RENDER, check_render_size, on_pattern};
use super::session_types::PlayMode;
use crate::store;

/// The name of the stem of track `index` (from 0): its position, then its name.
fn stem_file_name(index: usize, track_name: &str) -> String {
    let name = store::safe_name(track_name);
    format!("{:02}-{}.wav", index + 1, if name.is_empty() { "track" } else { &name })
}

/// The name of each track played at its position: the first pattern played
/// that has a track there gives it.
fn track_names(library: &Library, mode: Mode) -> Vec<String> {
    let played: Vec<_> = match mode {
        Mode::Pattern(p) => library.patterns.get(p).into_iter().collect(),
        Mode::Song(s) => library
            .songs
            .get(s)
            .into_iter()
            .flat_map(|song| &song.clips)
            .filter_map(|c| library.patterns.iter().find(|p| p.id == c.pattern_id))
            .collect(),
    };
    let count = played.iter().map(|p| p.tracks.len()).max().unwrap_or(0);
    (0..count)
        .map(|i| played.iter().find_map(|p| p.tracks.get(i)).map(|t| t.name.clone()).unwrap_or_default())
        .collect()
}

/// A stem whose samples all stay under this is silent (a track with no
/// sound in it), and is not written.
const SILENCE: f32 = 1e-6;

impl Session {
    /// The selected pattern or song (`mode`) as stems in the folder at `dir`.
    pub(super) fn export_stems(&mut self, mode: PlayMode, dir: &Path) {
        let mode = self.mode_of(mode);
        self.message = self.write_stems(mode, dir).unwrap_or_else(|e| e);
    }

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
                    return Err("no song in the library".into());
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
        let names = track_names(library, mode);
        let audible = |(left, right): &Stereo| left.iter().chain(right).any(|s| s.abs() > SILENCE);
        let mut written = 0;
        for (index, stem) in stems.iter().enumerate().filter(|(_, stem)| audible(stem)) {
            let path = dir.join(stem_file_name(index, names.get(index).map_or("", String::as_str)));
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
