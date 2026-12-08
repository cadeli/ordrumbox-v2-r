//! The text entries of the window: which text each widget opens for
//! editing (a name, a description, tags), and what a confirmed one changes.

use super::Session;
use crate::panel::Id;
use crate::song_button::SongButton;

impl Session {
    /// The text entry of `id` (a song, pattern or track name, a description).
    pub(super) fn text_entry(&mut self, id: Id) {
        let (title, text) = match id {
            Id::ProjectName => ("Project name:", self.project_name()),
            Id::ProjectDescription => ("Project description:", self.info("description")),
            Id::SongDescription => {
                let Some(song) = self.song() else { return };
                ("Song description:", song.description.clone())
            }
            Id::SongPattern(p) => {
                let Some(pattern) = self.editor.library().patterns.get(p) else { return };
                ("Pattern name:", pattern.display_name().to_owned())
            }
            Id::PatternDescription => {
                let Some(pattern) = self.pattern() else { return };
                ("Pattern description:", pattern.description.clone())
            }
            Id::TrackName(t) => {
                let Some(track) = self.track(t) else { return };
                ("Rename track:", track.name.clone())
            }
            _ => return,
        };
        self.show_entry(id, None, title.into(), text);
    }

    /// A text entry confirmed.
    pub(super) fn commit_text(&mut self, id: Id, text: &str) {
        let text = text.trim();
        match id {
            // An empty name keeps the old one.
            Id::ProjectName if !text.is_empty() => {
                if self.editor.set_library_info("name", text) {
                    self.edited();
                }
            }
            Id::ProjectDescription => {
                if self.editor.set_library_info("description", text) {
                    self.edited();
                }
            }
            Id::SongDescription => self.commit_song_description(text),
            Id::LaneValue(lane, step) => self.commit_lane_value(lane, step, text),
            Id::SongPattern(p) => match self.editor.rename_pattern(p, text) {
                Ok(true) => self.edited(),
                Ok(false) => {}
                Err(e) => self.message = e,
            },
            Id::PatternTags => self.commit_pattern_tags(text),
            Id::SynthTags => self.commit_synth_tags(text),
            Id::PatternDescription => {
                let changed = self.pattern().is_some_and(|p| p.description != text);
                if changed && self.editor.set_pattern_description(self.pattern_index, text) {
                    self.edited();
                }
            }
            Id::TrackName(t) => match self.editor.change_track_name(self.pattern_index, t, text) {
                Ok(true) => {
                    self.edited();
                    let name = self.track(t).map(|track| track.name.clone()).unwrap_or_default();
                    self.message = format!("Renamed track to \"{name}\"");
                }
                Ok(false) => {}
                Err(e) => self.message = e,
            },
            Id::SongButton(SongButton::New) => self.add_song(text),
            Id::SongButton(SongButton::Rename) => match self.editor.rename_song(None, text) {
                Ok(true) => self.edited(),
                Ok(false) => {}
                Err(e) => self.message = e,
            },
            Id::KitText(key) => self.commit_kit_text(key, text),
            _ => {}
        }
    }
}
