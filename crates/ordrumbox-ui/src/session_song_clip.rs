//! The clips selected in the song panel and what the keys do with them: a
//! click selects one (drawn with an outline), Shift+click adds or removes
//! one, Ctrl+A takes all; DELETE removes them, Ctrl+D repeats them right
//! after themselves (the copies then selected), Ctrl+C, Ctrl+X and Ctrl+V
//! copy, cut and paste them under the pointer, Escape lets them go. A clip is
//! known by its pattern and its first measure, so that an edit, an undo or
//! another song never leaves another clip selected in its place.

use ordrumbox_core::SongClip;
use ordrumbox_core::song::shown_measure;
use ordrumbox_core::wording::count_label;

use super::Session;
use crate::command::Command;
use crate::song_view::SongSpot;

impl Session {
    /// The indices of the clips selected in the song shown that are still
    /// there, in the song's order.
    pub(super) fn selected_clips(&self) -> Vec<usize> {
        let Some(song) = self.song() else { return Vec::new() };
        let mut wanted: Vec<&(String, u32)> = self.song_panel.selected_clips().iter().collect();
        song.clips
            .iter()
            .enumerate()
            .filter(|(_, clip)| {
                // Each key takes one clip: twins are selected one by one.
                let at = wanted.iter().position(|(id, start)| *id == clip.pattern_id && *start == clip.start_measure);
                at.map(|at| wanted.swap_remove(at)).is_some()
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// The clips at `indices` of the song shown selected, and no other.
    pub(super) fn select_clips(&mut self, indices: &[usize]) {
        let keys = indices.iter().filter_map(|&c| self.song()?.clips.get(c)).map(clip_key).collect();
        self.song_panel.select_clips(keys);
    }

    /// Clip `clip` selected alone.
    pub(super) fn select_clip(&mut self, clip: usize) {
        self.select_clips(&[clip]);
    }

    /// Shift+click on clip `clip`: added to the selection, or taken out.
    pub(super) fn toggle_clip(&mut self, clip: usize) {
        let mut selected = self.selected_clips();
        match selected.iter().position(|&c| c == clip) {
            Some(at) => {
                selected.remove(at);
            }
            None => selected.push(clip),
        }
        self.select_clips(&selected);
    }

    /// Clip `clip` is one of several selected.
    pub(super) fn is_in_selected_group(&self, clip: usize) -> bool {
        let selected = self.selected_clips();
        selected.len() > 1 && selected.contains(&clip)
    }

    /// Nothing selected; whether something was.
    pub fn clear_clip_selection(&mut self) -> bool {
        let had_one = !self.selected_clips().is_empty();
        self.song_panel.clear_selected_clips();
        had_one
    }

    /// A command of the Edit menu that acts on clips while the song panel is
    /// shown; whether it was one.
    pub(super) fn run_clip_command(&mut self, command: Command) -> bool {
        match command {
            Command::SelectAll => {
                let count = self.song().map_or(0, |song| song.clips.len());
                self.select_clips(&(0..count).collect::<Vec<_>>());
                self.message = format!("{} selected", count_label(count, "clip"));
            }
            Command::Deselect => {
                self.clear_clip_selection();
            }
            Command::CopyStep => {
                self.copy_selected_clips();
            }
            Command::Cut => {
                if self.copy_selected_clips() {
                    self.remove_selected_clips();
                }
            }
            Command::Paste => self.paste_clips(),
            Command::ClearStep => {
                if !self.remove_selected_clips() {
                    self.message = "no clip selected".into();
                }
            }
            // The notes of the pattern are not shown: nothing hidden is edited.
            Command::CopyTrack
            | Command::PasteTrack
            | Command::ToggleAccent
            | Command::Quantize
            | Command::Humanize => {
                self.message = "that edits a pattern's notes: F5 shows the grid".into();
            }
            _ => return false,
        }
        true
    }

    /// DELETE: the clips selected removed, one undo step; whether there was one.
    pub fn remove_selected_clips(&mut self) -> bool {
        match self.selected_clips().as_slice() {
            [] => return false,
            &[one] => self.undoable(|s| s.remove_clip(one)),
            many => {
                let many = many.to_vec();
                self.undoable(|s| {
                    s.editor.remove_song_clips(None, &many);
                    s.song_edit_result(Ok(format!("deleted {}", count_label(many.len(), "clip"))));
                });
            }
        }
        self.song_panel.clear_selected_clips();
        true
    }

    /// Ctrl+D: the clips selected repeated right after themselves; whether
    /// there was one.
    pub fn repeat_selected_clips(&mut self) -> bool {
        match self.selected_clips().as_slice() {
            [] => return false,
            &[one] => self.repeat_clip(one),
            many => {
                let block = self.clips_at(many);
                // The block again from the first whole measure where it has ended.
                let Some(first) = block.iter().map(|clip| clip.start_measure).min() else { return false };
                let end = block.iter().map(SongClip::end_measure).fold(0.0, f64::max);
                self.add_clips(&block, end.ceil().min(f64::from(u32::MAX)) as u32 - first, "repeated");
            }
        }
        true
    }

    /// Clip `clip` repeated right after itself (its menu's Next, Ctrl+D), the
    /// copy selected, so that Ctrl+D again goes on.
    pub(super) fn repeat_clip(&mut self, clip: usize) {
        let Some(pattern_id) = self.song().and_then(|song| song.clips.get(clip)).map(|c| c.pattern_id.clone()) else {
            return;
        };
        let label = self.pattern_label(&pattern_id);
        let repeated = self.editor.repeat_song_clip(clip, None);
        if let Ok(copy) = &repeated {
            self.song_panel.select_clips(vec![clip_key(copy)]);
        }
        let result =
            repeated.map(|copy| format!("\"{label}\" repeated at measure {}", shown_measure(copy.start_measure)));
        self.song_edit_result(result);
    }

    /// The clips selected kept, their starts counted from the first one's;
    /// whether there was one.
    fn copy_selected_clips(&mut self) -> bool {
        let mut block = self.clips_at(&self.selected_clips());
        let Some(first) = block.iter().map(|clip| clip.start_measure).min() else {
            self.message = "no clip selected".into();
            return false;
        };
        for clip in &mut block {
            clip.start_measure -= first;
        }
        self.message = format!("{} copied", count_label(block.len(), "clip"));
        self.song_panel.copy_clips(block);
        true
    }

    /// Ctrl+V: the clips copied placed from the measure under the pointer
    /// (the room past the song's end too), else the cursor's, and selected.
    fn paste_clips(&mut self) {
        self.paste_clips_at(self.pointed_measure().unwrap_or_else(|| self.playhead_measure()));
    }

    /// The clips copied, put from measure `at` on.
    pub(super) fn paste_clips_at(&mut self, at: u32) {
        let block = self.song_panel.clipboard().to_vec();
        if block.is_empty() {
            self.message = "no clip copied".into();
            return;
        }
        self.add_clips(&block, at, "pasted");
    }

    /// The measure of the grid under the pointer, if it is over it.
    fn pointed_measure(&self) -> Option<u32> {
        let layout = self.song_layout(self.chrome.panel_size);
        let (x, y) = self.chrome.widgets.pointer;
        let first = self.song_scroll(&layout, self.song_grid_rows()).0;
        match self.song_spot_at(self.chrome.panel_size, x, y)? {
            SongSpot::Cell { measure, .. } | SongSpot::Ruler(measure) => Some(measure),
            SongSpot::Clip(_) | SongSpot::ClipEnd(_) => Some(layout.measure_at(x, first)),
            _ => None,
        }
    }

    /// `block` added `offset` measures on, as one undo step, then selected.
    fn add_clips(&mut self, block: &[SongClip], offset: u32, verb: &str) {
        let patterns = self.editor.library();
        let copies: Vec<SongClip> = block
            .iter()
            .filter(|clip| patterns.pattern(&clip.pattern_id).is_some())
            .map(|clip| SongClip { start_measure: clip.start_measure.saturating_add(offset), ..clip.clone() })
            .collect();
        match self.editor.add_song_clips(None, &copies) {
            Ok(true) => {}
            Ok(false) => {
                self.message = "no clip to add: their patterns are gone".into();
                return;
            }
            Err(e) => {
                self.message = e;
                return;
            }
        }
        self.song_panel.select_clips(copies.iter().map(clip_key).collect());
        self.song_edit_result(Ok(format!("{} {verb}", count_label(copies.len(), "clip"))));
    }

    /// The clips at `indices` of the song shown.
    fn clips_at(&self, indices: &[usize]) -> Vec<SongClip> {
        indices.iter().filter_map(|&c| self.song()?.clips.get(c)).cloned().collect()
    }
}

/// What a clip is known by: its pattern and its first measure.
fn clip_key(clip: &SongClip) -> (String, u32) {
    (clip.pattern_id.clone(), clip.start_measure)
}

#[cfg(test)]
#[path = "session_song_clip/tests.rs"]
mod tests;
