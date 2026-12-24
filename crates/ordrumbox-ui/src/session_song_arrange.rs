//! The song panel's arrangement: the buttons of its ARRANGE card, the
//! measures inserted, deleted and repeated with their clips and automation, a
//! clip split, the clips moved by the keys, a row muted or soloed, and the
//! song copied and described.

use ordrumbox_core::Switch;
use ordrumbox_core::automation::STEPS_PER_MEASURE;
use ordrumbox_core::song::shown_measure;
use ordrumbox_engine::Mode;
use ordrumbox_logic::editor::SongSettings;

use super::Session;
use super::session_song_zoom::ZOOM_STEP;
use super::session_types::Workspace;
use crate::command::Command;
use crate::menu_action::LoopTarget;
use crate::song_button::SongButton;

/// Measures of a loop made without clips selected, from the playhead.
const NEW_LOOP_MEASURES: u32 = 4;

impl Session {
    /// A button of the ARRANGE card.
    pub(super) fn arrange_button(&mut self, button: SongButton) {
        match button {
            SongButton::Loop => self.toggle_loop(LoopTarget::Song),
            SongButton::ClearLoop => self.clear_loop(LoopTarget::Song),
            SongButton::Rewind => self.rewind(),
            SongButton::Follow => self.toggle_follow(),
            SongButton::ZoomOut => self.zoom_song(1.0 / ZOOM_STEP),
            SongButton::ZoomIn => self.zoom_song(ZOOM_STEP),
            SongButton::Fit => self.fit_song_zoom(),
            SongButton::ResumeAutomation => self.resume_automation(),
            SongButton::ExportWav => self.run(Command::ExportSongWav),
            SongButton::ExportStems => self.run(Command::ExportSongStems),
            SongButton::ExportMidi => self.run(Command::ExportSongMidi),
            SongButton::InsertMeasure => self.insert_measure(self.playhead_measure()),
            SongButton::DeleteMeasure => {
                let measure = self.playhead_measure();
                self.delete_measures(measure, measure + 1);
            }
            SongButton::SwapParts => self.swap_song_parts(),
            SongButton::Break => self.add_song_break(),
            SongButton::Finish => self.build_song_finish(),
            SongButton::New | SongButton::Duplicate | SongButton::Rename | SongButton::Delete => {}
        }
    }

    /// FOLLOW: the view turns its pages with the playhead, or stays.
    fn toggle_follow(&mut self) {
        if self.song_panel.is_scroll_free() {
            self.song_panel.follow_playhead();
            self.message = "the view follows the playhead".into();
            return;
        }
        // It stays on the page shown now.
        let layout = self.song_layout(self.chrome.panel_size);
        self.song_panel.set_scroll(self.song_scroll(&layout, self.song_grid_rows()));
        self.song_panel.free_scroll();
        self.message = "the view stays while the song plays".into();
    }

    /// The measures `factor` times as wide, the first one shown kept.
    fn zoom_song(&mut self, factor: f64) {
        if self.workspace == Workspace::Song {
            self.song_panel.set_zoom(self.song_panel.zoom().times(factor));
        }
    }

    /// LOOP or Ctrl+L without a loop: one over the clips selected, else over
    /// the measures from the playhead.
    pub(super) fn start_song_loop(&mut self) {
        let Some(song) = self.song().filter(|song| !song.clips.is_empty()) else {
            self.message = "no clip to loop".into();
            return;
        };
        let total = whole_measures(song.length_measures());
        let selected = self.selected_clips();
        let clips = || selected.iter().filter_map(|&c| song.clips.get(c));
        let (first, end) = match clips().map(|c| c.start_measure).min() {
            Some(first) => {
                let end = clips().map(|c| c.end_measure()).fold(0.0, f64::max);
                (first, whole_measures(end).min(total))
            }
            None => {
                let first = self.playhead_measure().min(total.saturating_sub(1));
                (first, first.saturating_add(NEW_LOOP_MEASURES).min(total))
            }
        };
        self.set_song_loop(first * STEPS_PER_MEASURE, end.max(first + 1) * STEPS_PER_MEASURE);
    }

    /// An empty measure inserted at `measure`.
    pub(super) fn insert_measure(&mut self, measure: u32) {
        let changed = self.editor.insert_song_measures(None, measure, 1);
        let message = format!("a measure inserted at {}", shown_measure(measure));
        self.arrange_result(changed, message, "nothing after the playhead to move");
    }

    /// Measures `first..end` deleted.
    pub(super) fn delete_measures(&mut self, first: u32, end: u32) {
        let changed = self.editor.delete_song_measures(None, first, end);
        let message = format!("deleted {}", measure_span(first, end));
        self.arrange_result(changed, message, "nothing there to delete");
    }

    /// Measures `first..end` repeated after themselves.
    pub(super) fn repeat_measures(&mut self, first: u32, end: u32) {
        let changed = self.editor.repeat_song_measures(None, first, end);
        let message = format!("repeated {}", measure_span(first, end));
        self.arrange_result(changed, message, "nothing there to repeat");
    }

    /// Clip `c` split at `measure`, its first part selected.
    pub(super) fn split_clip(&mut self, c: usize, measure: u32) {
        let changed = self.editor.split_song_clip(None, c, measure);
        if changed == Ok(true) {
            self.select_clip(c);
        }
        let message = format!("clip split at measure {}", shown_measure(measure));
        self.arrange_result(changed, message, "that measure is not inside the clip");
    }

    /// Alt+Left, Alt+Right: the clips selected moved `delta` measures,
    /// together; none before the song's first measure.
    pub fn nudge_selected_clips(&mut self, delta: i64) {
        let selected = self.selected_clips();
        let Some(song) = self.song() else { return };
        let starts = || selected.iter().filter_map(|&c| song.clips.get(c).map(|clip| (c, clip.start_measure)));
        let Some(lowest) = starts().map(|(_, start)| start).min() else {
            self.message = "no clip selected".into();
            return;
        };
        let delta = delta.max(-i64::from(lowest));
        // `delta` keeps the lowest start at 0 or more; a start past the last
        // measure stays where the editor's checks refuse it.
        let moved = |start: u32| u32::try_from(i64::from(start) + delta).unwrap_or(u32::MAX);
        let moves: Vec<(usize, u32)> = starts().map(|(c, start)| (c, moved(start))).collect();
        match self.editor.move_song_clips(None, &moves) {
            Ok(true) => {
                self.select_clips(&selected);
                let first = shown_measure(moved(lowest));
                self.song_edit_result(Ok(format!("moved to measure {first}")));
            }
            Ok(false) => self.message = "the first measure: no further".into(),
            Err(e) => self.message = e,
        }
    }

    /// The mute or the solo of the row of pattern `id` switched.
    pub(super) fn toggle_song_row(&mut self, id: &str, switch: Switch) {
        if !self.editor.toggle_song_row(None, id, switch) {
            return;
        }
        let is_on = self.song().is_some_and(|song| song.is_row_switched(id, switch));
        let name = self.pattern_label(id);
        let what = match (switch, is_on) {
            (Switch::Mute, true) => "muted",
            (Switch::Mute, false) => "plays again",
            (Switch::Solo, true) => "soloed",
            (Switch::Solo, false) => "no longer soloed",
        };
        self.song_edit_result(Ok(format!("row \"{name}\" {what}")));
    }

    /// DUP: a copy of the song shown, selected; a song playing goes on in it,
    /// from the start of the measure it plays.
    pub(super) fn duplicate_song(&mut self) {
        let playing = self.is_song_playing().then(|| self.playhead_measure());
        match self.editor.duplicate_song(None) {
            Ok(index) => {
                self.song_panel.scroll_to_start();
                if let Some(measure) = playing {
                    self.playback.play_from(&self.editor, Mode::Song(index), u64::from(measure));
                }
                let name = self.song().map(|song| song.name.clone()).unwrap_or_default();
                self.song_edit_result(Ok(format!("song \"{name}\" added")));
            }
            Err(message) => self.message = message,
        }
    }

    /// The description typed for the song shown.
    pub(super) fn commit_song_description(&mut self, text: &str) {
        if self.song().is_none_or(|song| song.description == text) {
            return;
        }
        match self.editor.set_song_settings(None, SongSettings { description: Some(text), ..SongSettings::default() }) {
            Ok(()) => self.edited(),
            Err(message) => self.message = message,
        }
    }

    /// What an arrangement edit gave: `done` and the edit taken into account
    /// when it `changed` the song, else `nothing`.
    fn arrange_result(&mut self, changed: Result<bool, String>, done: String, nothing: &str) {
        let result = changed.and_then(|changed| if changed { Ok(done) } else { Err(nothing.to_owned()) });
        self.song_edit_result(result);
    }
}

/// `measure 3`, `measures 3-6`: measures `first..end`.
pub(super) fn measure_span(first: u32, end: u32) -> String {
    let from = shown_measure(first);
    if end <= first + 1 { format!("measure {from}") } else { format!("measures {from}-{end}") }
}

/// The whole measures `length_measures` takes, a part of one counted whole.
fn whole_measures(length_measures: f64) -> u32 {
    // Song lengths are positive and far under `u32::MAX` measures: the cast
    // only drops what `ceil` left of the fraction.
    length_measures.ceil() as u32
}

#[cfg(test)]
#[path = "session_song_arrange/tests.rs"]
mod tests;
