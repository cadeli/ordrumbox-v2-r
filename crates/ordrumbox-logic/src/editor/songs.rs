//! The song commands: clips placed and
//! removed, songs added, removed and selected, each edit one undo
//! step.
//!
//! Clips reference a pattern by its id; the placement commands take an id or
//! a name and report what they could not do. Every clip edit moves the song's loop onto the end of
//! its last clip, so the grid and the playback never show
//! or play measures nothing is placed on.

use super::Editor;
use super::UndoStep;
use crate::history::Change;
use ordrumbox_core::ids::{slugify, unique_id};
use ordrumbox_core::json::Value;
use ordrumbox_core::names::same_name;
use ordrumbox_core::song::shown_measure;
use ordrumbox_core::{Library, Pattern};
use std::collections::HashSet;

/// What [`Editor::set_song_settings`] sets on a song, each when given (what
/// is `None` stays).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SongSettings<'a> {
    pub description: Option<&'a str>,
    /// The tempo, brought inside the tempo bounds.
    pub bpm: Option<f64>,
    /// The loop length; 0: the song loops at the end of its last clip.
    pub loop_measures: Option<f64>,
}

impl SongSettings<'_> {
    /// Whether it sets nothing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.description.is_none() && self.bpm.is_none() && self.loop_measures.is_none()
    }
}

use ordrumbox_core::song::{DEFAULT_BPM, clamp_bpm, measures_for_pattern};
use ordrumbox_core::{Song, SongClip};

mod automation;
mod clips;
mod import;
mod rows;
mod sections;

pub use import::ImportedSong;

/// The loop length after a clip edit: the end of the last clip, none
/// without clips.
fn follow_content(song: &mut Song) {
    let measures = song.content_measures();
    song.loop_measures = (measures > 0.0).then_some(measures);
}

/// An id for a new song named `name`, made from it, that none of `songs` has.
fn free_song_id(songs: &[Song], name: &str) -> String {
    let mut taken: HashSet<String> = songs.iter().map(|s| s.id.clone()).collect();
    unique_id(&slugify(name), Song::ID_FALLBACK, &mut taken)
}

/// The undo step of `clip` added to a song.
fn add_description(clip: &SongClip) -> String {
    format!("Add \"{}\" at measure {}", clip.pattern_id, shown_measure(clip.start_measure))
}

/// The undo step of `clip` moved to measure `start`.
fn move_description(clip: &SongClip, start: u32) -> String {
    format!("Move \"{}\" to measure {}", clip.pattern_id, shown_measure(start))
}

impl Editor {
    /// The song the song panel edits.
    pub fn selected_song(&self) -> usize {
        self.selected_song
    }

    /// Select song `index`, clamped to the list (not an
    /// undo step); the index selected.
    pub fn set_selected_song(&mut self, index: usize) -> usize {
        self.selected_song = index.min(self.library.songs.len().saturating_sub(1));
        self.selected_song
    }

    /// Set a field of the library header (the project's
    /// `name`, `description`), one undo step. Whether it changed.
    pub fn set_library_info(&mut self, key: &str, value: &str) -> bool {
        if self.library.info.get(key).and_then(Value::as_str) == Some(value) {
            return false;
        }
        let before = self.library.info.clone();
        self.library.info.insert(key, Value::from(value));
        let desc = match key {
            "name" => format!("Rename project → \"{value}\""),
            "description" => "Project description".to_owned(),
            _ => format!("Project {key}"),
        };
        self.record(desc, Change::Info { before, after: self.library.info.clone() }, None);
        self.revision += 1;
        true
    }

    /// Song `song`, else the selected one, if it exists.
    fn song_index(&self, song: Option<usize>) -> Option<usize> {
        let index = song.unwrap_or(self.selected_song);
        (index < self.library.songs.len()).then_some(index)
    }

    /// The song to edit, or what to tell the user.
    fn require_song(&self, song: Option<usize>) -> Result<usize, String> {
        self.song_index(song).ok_or_else(|| "No song to edit — create a song first".to_owned())
    }

    /// A pattern by id, else by name (trimmed, any case).
    fn pattern_by_ref(&self, reference: &str) -> Option<&Pattern> {
        let needle = reference.trim();
        if needle.is_empty() {
            return None;
        }
        let patterns = &self.library.patterns;
        patterns
            .iter()
            .find(|p| p.id == needle)
            .or_else(|| patterns.iter().find(|p| p.name.as_deref().is_some_and(|name| same_name(name, needle))))
    }

    /// Run `edit` on the songs and record it when it changed
    /// something; `select`: the song undo and redo select.
    fn edit_songs<R>(
        &mut self,
        desc: String,
        select: Option<(usize, usize)>,
        edit: impl FnOnce(&mut Vec<Song>) -> R,
    ) -> R {
        self.edit_songs_coalesced(desc, select, None, edit)
    }

    /// [`Self::edit_songs`], a run of edits under `coalesce` being one step.
    fn edit_songs_coalesced<R>(
        &mut self,
        desc: String,
        select: Option<(usize, usize)>,
        coalesce: Option<String>,
        edit: impl FnOnce(&mut Vec<Song>) -> R,
    ) -> R {
        let before = self.library.songs.clone();
        let result = edit(&mut self.library.songs);
        if self.library.songs != before {
            let change = Change::Songs { before, after: self.library.songs.clone(), select };
            self.record(desc, change, coalesce);
            self.revision += 1;
        }
        result
    }

    // ─── Clips ───────────────────────────────────────────────────────────────

    /// Place `clip` in song `song` (else the selected one): a length
    /// of 0 or less is 1. Whether there was a song.
    pub fn add_song_clip(&mut self, song: Option<usize>, clip: SongClip) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        if clip.pattern_id.is_empty() {
            return false;
        }
        let length_measures = if clip.length_measures > 0.0 { clip.length_measures } else { 1.0 };
        let clip = SongClip { length_measures, ..clip };
        let desc = add_description(&clip);
        self.edit_songs(desc, None, |songs| {
            songs[s].clips.push(clip);
            follow_content(&mut songs[s]);
        });
        true
    }

    /// Remove the clips at `indices` (out of range ones ignored) in one undo
    /// step; whether one was removed.
    pub fn remove_song_clips(&mut self, song: Option<usize>, indices: &[usize]) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let clips = &self.library.songs[s].clips;
        let mut targets: Vec<usize> = indices.iter().copied().filter(|&i| i < clips.len()).collect();
        targets.sort_unstable_by(|a, b| b.cmp(a));
        targets.dedup();
        let desc = match targets.as_slice() {
            [] => return false,
            [one] => format!("Remove clip \"{}\"", clips[*one].pattern_id),
            many => format!("Remove {} clips", many.len()),
        };
        self.edit_songs(desc, None, |songs| {
            for &i in &targets {
                songs[s].clips.remove(i);
            }
            follow_content(&mut songs[s]);
        });
        true
    }

    /// Move clip `index` to start at measure `start`; whether it moved.
    pub fn move_song_clip(&mut self, song: Option<usize>, index: usize, start: u32) -> bool {
        let Some(s) = self.song_index(song) else { return false };
        let Some(clip) = self.library.songs[s].clips.get(index) else { return false };
        if clip.start_measure == start {
            return false;
        }
        let desc = move_description(clip, start);
        self.edit_songs(desc, None, |songs| {
            songs[s].clips[index].start_measure = start;
            follow_content(&mut songs[s]);
        });
        true
    }

    /// Place a pattern (an id or a name) at `start` (0-based measure), for
    /// `length_measures` measures, else the pattern's own length; the clip added.
    pub fn add_pattern_at_measure(
        &mut self,
        reference: &str,
        start: u32,
        length_measures: Option<f64>,
        song: Option<usize>,
    ) -> Result<SongClip, String> {
        let s = self.require_song(song)?;
        let Some(pattern) = self.pattern_by_ref(reference) else {
            return Err(format!("No pattern named \"{}\" in the library", reference.trim()));
        };
        let duration = match length_measures {
            Some(count) if count.is_finite() && count > 0.0 => count,
            _ => measures_for_pattern(pattern.beat_count),
        };
        let clip = SongClip {
            pattern_id: pattern.id.clone(),
            start_measure: start,
            length_measures: duration,
            offset_measures: 0.0,
        };
        self.add_song_clip(Some(s), clip.clone());
        Ok(clip)
    }

    /// Repeat the first clip starting at `start` as [`Self::repeat_song_clip`] does; the clip added.
    pub fn repeat_pattern_at_measure(&mut self, start: u32, song: Option<usize>) -> Result<SongClip, String> {
        let s = self.require_song(song)?;
        let Some(c) = self.library.songs[s].clips.iter().position(|c| c.start_measure == start) else {
            return Err(format!("No clip at measure {}", shown_measure(start)));
        };
        self.repeat_song_clip(c, Some(s))
    }

    /// Repeat clip `c` of song `song` (else the selected one) right after
    /// itself, as long as it is: at the first whole measure where it has
    /// ended, since a clip starts on a measure (a clip of half a measure
    /// leaves half a measure of silence). The clip added.
    pub fn repeat_song_clip(&mut self, c: usize, song: Option<usize>) -> Result<SongClip, String> {
        let s = self.require_song(song)?;
        let Some(clip) = self.library.songs[s].clips.get(c).cloned() else {
            return Err(format!("No clip {}", c + 1));
        };
        let next = clip.end_measure().ceil().min(f64::from(u32::MAX)) as u32;
        self.add_pattern_at_measure(&clip.pattern_id, next, Some(clip.length_measures), Some(s))
    }

    /// Remove every clip starting at `start`, in one undo step; the clips removed.
    pub fn remove_pattern_at_measure(&mut self, start: u32, song: Option<usize>) -> Result<Vec<SongClip>, String> {
        let s = self.require_song(song)?;
        let clips = &self.library.songs[s].clips;
        let indices: Vec<usize> =
            clips.iter().enumerate().filter(|(_, c)| c.start_measure == start).map(|(i, _)| i).collect();
        if indices.is_empty() {
            return Err(format!("No clip at measure {}", shown_measure(start)));
        }
        let removed = indices.iter().map(|&i| clips[i].clone()).collect();
        self.remove_song_clips(Some(s), &indices);
        Ok(removed)
    }

    /// Remove every clip of a pattern (an id or a name; an id the library no
    /// longer knows too, for an orphaned row), in one undo step; the clips removed.
    pub fn remove_pattern_clips(&mut self, reference: &str, song: Option<usize>) -> Result<Vec<SongClip>, String> {
        let s = self.require_song(song)?;
        let id = match self.pattern_by_ref(reference) {
            Some(pattern) => pattern.id.clone(),
            None => reference.trim().to_owned(),
        };
        if id.is_empty() {
            return Err("No pattern given to remove".to_owned());
        }
        let clips = &self.library.songs[s].clips;
        let indices: Vec<usize> =
            clips.iter().enumerate().filter(|(_, c)| c.pattern_id == id).map(|(i, _)| i).collect();
        let removed = indices.iter().map(|&i| clips[i].clone()).collect();
        self.remove_song_clips(Some(s), &indices);
        Ok(removed)
    }

    // ─── Songs ────────────────────────────────────────────────────────

    /// Append an empty song named `name` (trimmed; empty: "Untitled")
    /// with a unique id, and select it; its index.
    pub fn add_song(&mut self, name: &str) -> usize {
        let name = match name.trim() {
            "" => "Untitled",
            name => name,
        };
        let song = Song {
            id: free_song_id(&self.library.songs, name),
            name: name.to_owned(),
            description: String::new(),
            bpm: DEFAULT_BPM,
            loop_measures: None,
            clips: Vec::new(),
            row_order: Vec::new(),
            muted_rows: Vec::new(),
            solo_rows: Vec::new(),
            automations: Vec::new(),
        };
        let index = self.library.songs.len();
        let previous = self.selected_song.min(index.saturating_sub(1));
        let desc = format!("Add song \"{name}\"");
        self.edit_songs(desc, Some((previous, index)), |songs| songs.push(song));
        self.selected_song = index;
        index
    }

    /// Rename song `song`, else the selected one (trimmed; an empty
    /// name keeps the old one). Its id stays. Whether the name changed.
    pub fn rename_song(&mut self, song: Option<usize>, name: &str) -> Result<bool, String> {
        let s = self.require_song(song)?;
        let name = name.trim();
        if name.is_empty() || self.library.songs[s].name == name {
            return Ok(false);
        }
        let desc = format!("Rename song → \"{name}\"");
        self.edit_songs(desc, None, |songs| name.clone_into(&mut songs[s].name));
        Ok(true)
    }

    /// The `settings` given set on song `song`, else the selected one.
    pub fn set_song_settings(&mut self, song: Option<usize>, settings: SongSettings<'_>) -> Result<(), String> {
        let SongSettings { description, bpm, loop_measures } = settings;
        let s = self.require_song(song)?;
        let desc = format!("Set \"{}\"", self.library.songs[s].name);
        self.edit_songs(desc, None, |songs| {
            let song = &mut songs[s];
            if let Some(bpm) = bpm.and_then(clamp_bpm) {
                song.bpm = bpm;
            }
            if let Some(description) = description {
                description.clone_into(&mut song.description);
            }
            if let Some(count) = loop_measures.filter(|c| c.is_finite()) {
                song.loop_measures = (count > 0.0).then_some(count);
            }
        });
        Ok(())
    }

    /// The tempo of song `s` (brought inside the tempo bounds; not a
    /// number: unchanged); joined (`undo`), a run of changes is one step.
    /// Whether it changed.
    pub fn set_song_bpm(&mut self, s: usize, bpm: f64, undo: UndoStep) -> bool {
        let Some(song) = self.library.songs.get(s) else { return false };
        let Some(bpm) = clamp_bpm(bpm).filter(|bpm| *bpm != song.bpm) else { return false };
        let desc = format!("Set \"{}\" BPM → {}", song.name, bpm);
        let coalesce = undo.join_key(|| format!("song:{s}:bpm"));
        self.edit_songs_coalesced(desc, None, coalesce, |songs| songs[s].bpm = bpm);
        true
    }

    /// Replace the whole library (a project opened or
    /// imported), song `selected_song` selected (clamped); one undo step.
    pub fn load_library(&mut self, library: Library, selected_song: usize) {
        self.replace_library(library, selected_song, "Open project");
    }

    /// The same, the undo step described as `description`. A library
    /// without synth presets of its own (a project file) keeps those there were.
    pub fn replace_library(&mut self, mut library: Library, selected_song: usize, description: &str) {
        if library.synths.is_none() {
            library.synths.clone_from(&self.library.synths);
        }
        let previous = self.selected_song;
        let before = Box::new(std::mem::replace(&mut self.library, library));
        self.set_selected_song(selected_song);
        let change =
            Change::Library { before, after: Box::new(self.library.clone()), select: (previous, self.selected_song) };
        self.record(description.to_owned(), change, None);
        self.revision += 1;
    }

    /// Remove song `index` (else the selected one). The selected song stays
    /// selected when it is another; when it is the one removed, the one
    /// after it is (the last when it was the last). Whether one was removed.
    pub fn remove_song(&mut self, index: Option<usize>) -> bool {
        let index = index.unwrap_or(self.selected_song);
        let Some(song) = self.library.songs.get(index) else { return false };
        let desc = format!("Remove song \"{}\"", song.name);
        let after = if index < self.selected_song {
            self.selected_song - 1
        } else {
            self.selected_song.min(self.library.songs.len().saturating_sub(2))
        };
        self.edit_songs(desc, Some((index, after)), |songs| songs.remove(index));
        self.selected_song = after;
        true
    }
}
