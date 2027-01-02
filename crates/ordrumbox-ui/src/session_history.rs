//! The edits' undo steps and the library's saving.

use super::Session;
use crate::{done_message, menu};
use ordrumbox_system::store;
use std::time::Instant;

impl Session {
    /// What an edit of the library came to: marked edited when it changed
    /// something, its refusal said; whether it changed something.
    pub(super) fn edit_outcome(&mut self, outcome: Result<bool, String>) -> bool {
        match outcome {
            Ok(changed) => {
                if changed {
                    self.edited();
                }
                changed
            }
            Err(e) => {
                self.message = e;
                false
            }
        }
    }

    /// After an edit: remember to save, show what happened.
    pub(super) fn edited(&mut self) {
        self.saving.library.touch();
        self.refresh_synths();
        self.follow_kit();
        if let Some(description) = self.editor.history().next_undo() {
            let done = done_message::done(description);
            self.say_edit(done);
        }
    }

    /// Keep the pattern, cursor and selection inside the (changed) library.
    pub(super) fn clamp_selection(&mut self) {
        let count = self.editor.library().patterns.len();
        self.pattern_index = self.pattern_index.min(count.saturating_sub(1));
        let pattern = self.editor.library().patterns.get(self.pattern_index);
        self.selection.clamp(pattern);
    }

    /// Ctrl+Z: the last edit undone, and said.
    pub fn undo(&mut self) {
        let popup = self.lfo_popup_track();
        let shown = self.shown_place();
        self.message = match self.editor.undo() {
            Some(description) => {
                self.forget_project_file(&description);
                format!("undone: {}", done_message::lowered(&description))
            }
            None => "nothing to undo".into(),
        };
        self.after_history(shown.as_ref());
        self.keep_lfo_popup(popup);
    }

    /// Ctrl+Y: the last edit undone made again, and said.
    pub fn redo(&mut self) {
        let popup = self.lfo_popup_track();
        let shown = self.shown_place();
        self.message = match self.editor.redo() {
            Some(description) => {
                self.forget_project_file(&description);
                format!("redone: {}", done_message::lowered(&description))
            }
            None => "nothing to redo".into(),
        };
        self.after_history(shown.as_ref());
        self.keep_lfo_popup(popup);
    }

    /// The id of the pattern shown, and how many tracks it has.
    pub(super) fn shown_place(&self) -> Option<(String, usize)> {
        self.pattern().map(|p| (p.id.clone(), p.tracks.len()))
    }

    /// After an undo or a redo: the pattern `shown` before stays shown where
    /// it moved to (a pattern moved, added or removed), else the one shown
    /// before it (a new pattern undone); what was held or open
    /// is dropped, and the zones when its tracks are not the same.
    pub(super) fn after_history(&mut self, shown: Option<&(String, usize)>) {
        self.restore_output();
        self.drop_targets();
        if let Some((id, _)) = shown
            && let Some(index) = self.editor.library().pattern_index(id).or_else(|| self.pattern_before())
        {
            self.pattern_index = index;
        }
        self.selection.selected = None;
        if self.shown_place().as_ref() != shown {
            self.selection.drop_zones();
        }
        self.clamp_selection();
        if self.playback.follow_song(&self.editor) {
            self.message += " (it played: stopped)";
        }
        self.saving.library.touch();
        self.refresh_synths();
        self.follow_kit();
    }

    /// File > Save: the library written now.
    pub fn save(&mut self) {
        if self.saving.library_path.is_none() {
            self.message = "not saved: no library file (see the messages below)".into();
            return;
        }
        if self.write_library() {
            self.message = "library saved".into();
        }
    }

    /// The library written to its file, without a word when it is (the menu
    /// bar shows it saved); whether it was. A failure is the message.
    pub(super) fn write_library(&mut self) -> bool {
        let Some(path) = self.saving.library_path.clone() else { return false };
        match store::save(&path, self.editor.library()) {
            Ok(()) => {
                self.saving.library_saved(self.library_revision());
                true
            }
            Err(e) => {
                self.saving.library_failed();
                self.save_failed(store::failed("library not saved", &path, e));
                false
            }
        }
    }

    /// Where the library's edits stand, as the menu bar shows it.
    #[must_use]
    pub(crate) fn library_state(&self) -> menu::LibraryState {
        self.saving.library_state(self.library_revision())
    }

    /// The window's title: the project's name, its state when edits are not
    /// safe on disk, and the program (`Name • modified — orDrumbox 2.1`).
    #[must_use]
    pub fn window_title(&self) -> String {
        let name = self.project_name();
        let program = format!("orDrumbox {}", crate::version::BUILD);
        match self.library_state().title_mark() {
            Some(mark) => format!("{name} • {mark} — {program}"),
            None => format!("{name} — {program}"),
        }
    }

    /// The library written when it changed since it was last.
    pub fn save_if_changed(&mut self) {
        if self.saving.is_library_unsaved(self.library_revision()) {
            self.write_library();
        }
    }

    /// A write that failed: shown, and kept for [`Self::save_at_exit`].
    pub(super) fn save_failed(&mut self, message: String) {
        self.saving.note_failure(message.clone());
        self.message = message;
    }

    /// The kits written to their file; a failure is told and tried again later.
    pub(super) fn write_kits(&mut self) -> Result<(), String> {
        self.saving.kits_file.clear();
        let written = self.kits.save();
        if let Err(e) = &written {
            self.saving.kits_file.retry_later();
            self.save_failed(e.clone());
        }
        written
    }

    /// The kits written again, when a write that failed is due; when the next try is.
    fn retry_kits_file(&mut self) -> Option<Instant> {
        if let Err(next) = self.saving.kits_file.ready() {
            return next;
        }
        if self.write_kits().is_ok() {
            self.message = "kits saved".into();
        }
        self.saving.kits_file.due_at()
    }

    /// Write now what waits to be written (library, kits, synth presets,
    /// master) and where the user is, before the user's files are copied or
    /// moved, or the session loaded again. `Err` when the library or the
    /// kits are in no file up to the last edit: what follows would lose them.
    pub(super) fn write_pending(&mut self) -> Result<(), String> {
        self.write_all();
        let is_written =
            !self.saving.is_library_unsaved(self.library_revision()) && !self.saving.kits_file.is_pending();
        if is_written { Ok(()) } else { Err(self.saving.take_failures().join("; ")) }
    }

    /// Write everything that waits, due or not; what fails is kept in the failures.
    fn write_all(&mut self) {
        // Those from before are tried again here: only what still fails counts.
        self.saving.take_failures();
        self.saving.expire_all();
        self.flush_kits();
        self.retry_kits_file();
        self.flush_output();
        self.save_if_changed();
        self.save_resume();
    }

    /// Write what waits to be written and where the user is, before the
    /// program ends; the writes that failed, which no message would show then.
    pub fn save_at_exit(&mut self) -> Result<(), String> {
        self.write_all();
        let failures = self.saving.take_failures();
        if failures.is_empty() { Ok(()) } else { Err(failures.join("\n")) }
    }

    /// Save what is due (the library, kit knob edits); when the next save is.
    pub fn autosave(&mut self) -> Option<Instant> {
        let due = [self.flush_kits(), self.retry_kits_file(), self.flush_output(), self.autosave_library()];
        due.into_iter().flatten().min()
    }

    pub(super) fn autosave_library(&mut self) -> Option<Instant> {
        if let Err(next) = self.saving.library_ready(self.library_revision()) {
            return next;
        }
        self.write_library();
        self.saving.library.due_at()
    }
}
