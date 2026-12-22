//! The list in the title band of the track editor: the track it edits, among
//! the pattern's (the song's, in song mode), each with the sound it plays.

use super::{Session, Workspace};
use crate::editors::Choice;
use crate::panel::Id;
use ordrumbox_core::Track;
use ordrumbox_core::automation::song_instruments;

impl Session {
    /// The tracks to choose from, each with what it plays, track `t`
    /// selected: those of the pattern shown, by index; in song mode the
    /// instruments of every pattern the song places, by name.
    pub(super) fn track_choice(&self, t: usize) -> Choice {
        let tracks = self.pattern().map_or(&[][..], |pattern| pattern.tracks.as_slice());
        let mut names = self.song_track_names();
        if names.is_empty() {
            let values = (0..tracks.len()).map(|i| i.to_string()).collect();
            let labels = (0..tracks.len()).map(|i| self.track_with_sound(self.pattern_index, i)).collect();
            return Choice { values, labels, selected: t };
        }
        let name = tracks.get(t).map_or("", |track| track.name.as_str());
        if !names.iter().any(|other| other == name) {
            // The song does not place the pattern shown: its track is shown all the same.
            names.insert(0, name.to_owned());
        }
        let line = |name: &String| {
            let place = self.named_track(name);
            place.map_or_else(|| name.clone(), |(p, t)| self.track_with_sound(p, t))
        };
        let labels = names.iter().map(line).collect();
        Choice::labelled(names, labels, name)
    }

    /// The track the song mode's list shows for `name`: the one of the
    /// pattern shown, else the first along the song.
    fn named_track(&self, name: &str) -> Option<(usize, usize)> {
        let shown = self.pattern().and_then(|pattern| position_of(&pattern.tracks, name));
        shown.map(|t| (self.pattern_index, t)).or_else(|| self.song_track(name))
    }

    /// The instruments of the song in song mode; none in pattern mode.
    fn song_track_names(&self) -> Vec<String> {
        let song = self.song().filter(|_| self.is_song_mode());
        song.map_or_else(Vec::new, |song| song_instruments(song, &self.editor.library().patterns))
    }

    /// The track list set to `value`, one of [`Session::track_choice`]'s: the
    /// track editor edits that track. One the pattern shown lacks shows the
    /// first pattern of the song that has it.
    pub(super) fn set_edited_track(&mut self, value: &str) {
        if self.song_track_names().is_empty() {
            if let Some(t) = self.offered(Id::TrackList, value) {
                self.show_track(t);
            }
            return;
        }
        let Some((p, t)) = self.named_track(value) else { return };
        if p != self.pattern_index {
            self.show_pattern(p);
            // The song playing would take the view back to its own pattern.
            self.song_panel.is_pattern_pinned = true;
        }
        self.show_track(t);
    }

    /// The first track named `name` along the song: its pattern, its index.
    fn song_track(&self, name: &str) -> Option<(usize, usize)> {
        let patterns = &self.editor.library().patterns;
        let mut clips: Vec<_> = self.song()?.clips.iter().collect();
        clips.sort_by_key(|clip| clip.start_measure);
        clips.into_iter().find_map(|clip| {
            let p = patterns.iter().position(|pattern| pattern.id == clip.pattern_id)?;
            Some((p, position_of(&patterns[p].tracks, name)?))
        })
    }

    /// Track `t` of the pattern shown is the one edited, in the piano roll too.
    fn show_track(&mut self, t: usize) {
        if self.workspace == Workspace::PianoRoll { self.select_roll_track(t) } else { self.select_track(t) }
    }
}

/// The index of the track named `name` among `tracks`.
fn position_of(tracks: &[Track], name: &str) -> Option<usize> {
    tracks.iter().position(|track| track.name == name)
}

#[cfg(test)]
#[path = "session_track_list/tests.rs"]
mod tests;
