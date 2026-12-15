//! The naming rules of the editor: a track's name is its own in its pattern,
//! a pattern's in the library, so that a name finds one of them (the MCP
//! tools find both by name), a song's among the songs; and a pattern has
//! room for so many tracks.

use super::Editor;
use ordrumbox_core::names::{normalize_name, same_name};
use ordrumbox_core::track::MAX_TRACKS;
use ordrumbox_core::{Pattern, Track};
use std::iter;

impl Editor {
    /// `Ok` when pattern `p` can take `count` more tracks ([`MAX_TRACKS`]),
    /// else the message that says why not.
    pub fn room_for_tracks(&self, p: usize, count: usize) -> Result<(), String> {
        let track_count = self.library.patterns.get(p).ok_or("No such pattern")?.tracks.len();
        if track_count.saturating_add(count) > MAX_TRACKS {
            return Err(format!("a pattern holds at most {MAX_TRACKS} tracks"));
        }
        Ok(())
    }

    /// `Ok` when pattern `p` can lose a track: it keeps its last one; else
    /// the message that says why not.
    pub fn can_remove_track(&self, p: usize) -> Result<(), String> {
        let track_count = self.library.patterns.get(p).ok_or("No such pattern")?.tracks.len();
        if track_count <= 1 {
            return Err("the last track of a pattern stays".into());
        }
        Ok(())
    }

    /// `name` as the name of a track of pattern `p`, normalized: refused
    /// when empty or another track's (`renamed`, the track that takes it).
    pub fn free_track_name(&self, p: usize, name: &str, renamed: Option<usize>) -> Result<String, String> {
        let pattern = self.library.patterns.get(p).ok_or("No such pattern")?;
        let name = normalize_name(name);
        if name.is_empty() {
            return Err("a track name cannot be empty".into());
        }
        if is_track_name_taken(&pattern.tracks, &name, renamed) {
            return Err(format!("\"{}\" has a track named {name} already", pattern.display_name()));
        }
        Ok(name)
    }

    /// `name` as the name of a pattern, trimmed: refused when empty, or
    /// another pattern's name or id (`renamed`, the pattern that takes it).
    pub fn free_pattern_name<'a>(&self, name: &'a str, renamed: Option<usize>) -> Result<&'a str, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a pattern name cannot be empty".into());
        }
        if is_pattern_name_taken(&self.library.patterns, name, renamed) {
            return Err(format!("The library has a pattern named \"{name}\" already"));
        }
        Ok(name)
    }

    /// `name` as the name of a song, trimmed: refused when empty, or another
    /// song's name, any case (`renamed`, the song that takes it), since a
    /// tool finds a song by its name.
    pub fn free_song_name<'a>(&self, name: &'a str, renamed: Option<usize>) -> Result<&'a str, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a song name cannot be empty".into());
        }
        let songs = self.library.songs.iter().enumerate();
        if songs.filter(|(s, _)| Some(*s) != renamed).any(|(_, song)| same_name(&song.name, name)) {
            return Err(format!("The library has a song named \"{name}\" already"));
        }
        Ok(name)
    }

    /// The name of a new pattern: the first free `NewPat_<n>`, from the
    /// pattern count up.
    #[must_use]
    pub fn new_pattern_name(&self) -> String {
        let patterns = &self.library.patterns;
        let names = (patterns.len()..).map(|n| format!("NewPat_{n}"));
        first_free(names, |name| is_pattern_name_taken(patterns, name, None))
    }

    /// `base`, else the first free `base 2`, `base 3`… among the patterns.
    pub(super) fn free_pattern_name_from(&self, base: &str) -> String {
        free_pattern_name_in(&self.library.patterns, base)
    }

    /// `base`, else the first free `base 2`, `base 3`… among the songs
    /// (trimmed, any case, as a song is found by its name).
    pub(super) fn free_song_name_from(&self, base: &str) -> String {
        first_free(numbered(base), |name| self.library.songs.iter().any(|song| same_name(&song.name, name)))
    }
}

/// `base`, else the first free `base 2`, `base 3`… among `patterns`.
pub(super) fn free_pattern_name_in(patterns: &[Pattern], base: &str) -> String {
    first_free(numbered(base), |name| is_pattern_name_taken(patterns, name, None))
}

/// `base`, else the first free `base 2`, `base 3`… among `tracks`.
pub(super) fn free_track_name_from(tracks: &[Track], base: &str) -> String {
    first_free(numbered(base), |name| is_track_name_taken(tracks, name, None))
}

/// `base`, `base 2`, `base 3`…
fn numbered(base: &str) -> impl Iterator<Item = String> {
    iter::once(base.to_owned()).chain((2..).map(move |n| format!("{base} {n}")))
}

/// The first of `names` that `is_taken` refuses not.
fn first_free(mut names: impl Iterator<Item = String>, is_taken: impl Fn(&str) -> bool) -> String {
    names.find(|name| !is_taken(name)).unwrap_or_default()
}

/// Whether a track of `tracks` but `except` is named `name` (trimmed, any case).
fn is_track_name_taken(tracks: &[Track], name: &str, except: Option<usize>) -> bool {
    tracks.iter().enumerate().any(|(t, track)| Some(t) != except && same_name(&track.name, name))
}

/// Whether a pattern of `patterns` but `except` is named `name` (trimmed,
/// any case) or has it as its id, which the tools look up first.
fn is_pattern_name_taken(patterns: &[Pattern], name: &str, except: Option<usize>) -> bool {
    patterns.iter().enumerate().any(|(p, pattern)| {
        Some(p) != except && (pattern.id == name || pattern.name.as_deref().is_some_and(|n| same_name(n, name)))
    })
}
