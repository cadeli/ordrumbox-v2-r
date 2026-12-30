//! The list in the title band of the track editor: the track it edits, among
//! the pattern's (the song's, in song mode), each with the sound it plays.

use super::{Session, Workspace};
use crate::editors::Choice;
use crate::panel::Id;
use ordrumbox_core::Track;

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
        let shown = tracks.get(t).map_or("", |track| track.name.as_str());
        let name = self.missing_instrument().unwrap_or(shown);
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
        song.map_or_else(Vec::new, |song| song.instruments(&self.editor.library().patterns))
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
            self.song_panel.pin_pattern();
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

    /// The instrument (the track's name) to find again in another pattern of
    /// the song: the selected track's, else the one the pattern shown lacks,
    /// else that of the track the view shows as edited.
    pub(super) fn current_instrument(&self) -> Option<String> {
        let name_of = |t: usize| self.track(t).map(|track| track.name.clone());
        self.focus_track()
            .and_then(name_of)
            .or_else(|| self.selection.missing_instrument.clone())
            .or_else(|| self.edited_track().and_then(name_of))
    }

    /// In song mode, the instrument selected that the pattern shown, one of
    /// the song's, lacks: the track and note editors are greyed out, for their
    /// edits not to go to another one.
    pub(super) fn missing_instrument(&self) -> Option<&str> {
        let name = self.selection.missing_instrument.as_deref()?;
        let song = self.song().filter(|_| self.is_song_mode())?;
        let pattern = self.pattern()?;
        let is_missing = self.focus_track().is_none()
            && position_of(&pattern.tracks, name).is_none()
            && song.clips.iter().any(|clip| clip.pattern_id == pattern.id);
        is_missing.then_some(name)
    }

    /// The track of instrument `name` selected in the pattern shown; kept for
    /// a later pattern when this one has none.
    pub(super) fn select_instrument(&mut self, name: String) {
        match self.pattern().and_then(|pattern| position_of(&pattern.tracks, &name)) {
            Some(t) => self.select_track(t),
            None => self.selection.missing_instrument = Some(name),
        }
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
