//! The pattern grid's edits: notes added, selected, moved and deleted, the
//! cursor, the tracks added, removed and compacted, the pattern's length,
//! new patterns and their removal, and copy and paste.

use super::Session;
use super::session_labels::beat_label;
use super::session_selection::{Clipboard, CopyScope, NoteFocus};
use super::session_types::Move;
use crate::track_state::TrackState;
use crate::view::{self, Spot};
use ordrumbox_core::Note;
use ordrumbox_core::Switch;
use ordrumbox_core::track::DEFAULT_STEPS_PER_BEAT;
use ordrumbox_core::wording::count_label;
use ordrumbox_engine::kit::Kit;
use ordrumbox_logic::Nudge;
use ordrumbox_logic::block::StepAt;

/// The name of the track Ctrl+T adds, and the instrument the track editor
/// offers when the kit has no sampled one.
pub(super) const DEFAULT_TRACK_NAME: &str = "KICK";
/// The tracks of a new pattern when the kit used names no instrument.
const DEFAULT_TRACK_NAMES: [&str; 8] = ["KICK", "SNARE", "CHH", "OHH", "CYM", "HTOM", "LTOM", "CLAP"];

impl Session {
    pub(super) fn audition(&mut self, t: usize, note: Option<usize>) {
        if let Some(controller) = self.playback.controller_mut() {
            controller.preview(self.editor.library(), self.pattern_index, t, note);
        }
    }

    pub fn audition_row(&mut self, t: usize) {
        if self.track(t).is_some() {
            self.audition(t, None);
        }
    }

    pub fn click(&mut self, spot: Spot) {
        if let Some(t) = spot.row_track() {
            self.select_track(t);
        }
        match spot {
            Spot::Mute(t) => self.switch_track(t, Switch::Mute),
            Spot::Solo(t) => self.switch_track(t, Switch::Solo),
            Spot::Auto(t) => self.toggle_track_state(Some(t), TrackState::Auto),
            Spot::Lock(t) => self.toggle_track_state(Some(t), TrackState::Locked),
            Spot::Name(t) => self.audition(t, None),
            Spot::Row(_) => {}
            Spot::Cell { track, beat, step } => {
                self.selection.drop_grid_zone();
                self.select_or_add(StepAt { track, beat, step });
            }
            Spot::AddTrack => self.add_track_menu_at_button(),
        }
    }

    /// The cursor on track `t` and the note editor following the track. A
    /// cursor already on the track keeps its step, its selection and the note
    /// editor as they are: a switch or the volume of the track edited leaves them.
    pub(super) fn select_track(&mut self, t: usize) {
        if self.track(t).is_none() || self.selection.cursor.is_some_and(|c| c.track == t) {
            return;
        }
        let beat = self.selection.cursor.map_or(0, |c| c.beat);
        self.selection.put_cursor(StepAt { track: t, beat, step: 0 });
        self.selection.note_focus = Some(NoteFocus::Track(t));
    }

    /// A click without a pointer on a step: its first note is selected and
    /// heard, an empty step gets one.
    fn select_or_add(&mut self, at: StepAt) {
        let Some(track) = self.track(at.track) else { return };
        match view::step_notes(track, at.beat, at.step).first() {
            Some(&n) => {
                self.select_cell(at, Some(n));
                self.audition(at.track, Some(n));
            }
            None => self.grid_add_note(at),
        }
    }

    /// Shift+click on a grid cell: the cursor goes there and the step's note
    /// is selected for the note editor, and heard; nothing is added or deleted.
    pub fn select_step_note(&mut self, t: usize, beat: i32, step: i32) {
        let Some(track) = self.track(t) else { return };
        let at_step = track.notes.iter().position(|n| n.is_at(beat, step));
        self.select_cell(StepAt { track: t, beat, step }, at_step);
        if let Some(n) = at_step {
            self.audition(t, Some(n));
        }
    }

    pub fn enter(&mut self) {
        let Some(c) =
            self.selection.cursor.or_else(|| self.pattern().filter(|p| !p.tracks.is_empty()).map(|_| StepAt::FIRST))
        else {
            return;
        };
        self.selection.cursor = Some(c);
        // As in the piano roll: delete the selected note of the step, else select or add.
        match self.selected_at(c) {
            Some(n) => self.grid_delete_note(c.track, n),
            None => self.select_or_add(c),
        }
    }

    /// The selected note, when it is on step `c`.
    fn selected_at(&self, c: StepAt) -> Option<usize> {
        let (_, n) = self.selection.selected.filter(|&(t, _)| t == c.track)?;
        let note = self.track(c.track)?.notes.get(n)?;
        note.is_at(c.beat, c.step).then_some(n)
    }

    pub fn move_cursor(&mut self, direction: Move) {
        let Some(pattern) = self.editor.library().patterns.get(self.pattern_index) else { return };
        let tracks = pattern.tracks.len();
        if tracks == 0 {
            return;
        }
        let beats = pattern.beat_count();
        let Some(mut c) = self.selection.cursor else {
            self.selection.cursor = Some(StepAt::FIRST);
            return;
        };
        // From here on the cursor's track is one of the pattern's.
        c.track = c.track.min(tracks - 1);
        let steps_per_beat = pattern.tracks[c.track].steps_per_beat();
        match direction {
            Move::Right => {
                c.step += 1;
                if c.step >= steps_per_beat {
                    c.step = 0;
                    c.beat = (c.beat + 1) % beats;
                }
            }
            Move::Left => {
                c.step -= 1;
                if c.step < 0 {
                    c.step = steps_per_beat - 1;
                    c.beat = (c.beat - 1).rem_euclid(beats);
                }
            }
            Move::Up => c.track = c.track.saturating_sub(1),
            Move::Down => c.track = (c.track + 1).min(tracks - 1),
        }
        let steps_per_beat = pattern.tracks[c.track].steps_per_beat();
        c.step = c.step.min(steps_per_beat - 1);
        let note = pattern.tracks[c.track].notes.iter().position(|n| n.is_at(c.beat, c.step));
        self.selection.zone_anchor = None;
        self.select_cell(c, note);
        if let Some(n) = note {
            self.audition(c.track, Some(n));
        }
    }

    /// Shift+arrows on the selected note: ↑↓ pitch, ←→ one step in time.
    pub fn nudge(&mut self, direction: Move) {
        let Some((t, n)) = self.selection.selected else {
            self.message = "select a note first".into();
            return;
        };
        let nudge = match direction {
            Move::Up => Nudge::PitchUp,
            Move::Down => Nudge::PitchDown,
            Move::Right => Nudge::Later,
            Move::Left => Nudge::Earlier,
        };
        if self.editor.nudge_note(self.pattern_index, t, n, nudge) {
            self.edited();
            let place = self.track(t).and_then(|track| track.notes.get(n)).map(|note| (note.beat, note.step));
            if let Some((beat, step)) = place {
                // The cursor follows the note: Delete and Enter still take it.
                self.select_cell(StepAt { track: t, beat, step }, Some(n));
            }
            if let Some(note) = self.track(t).and_then(|track| track.notes.get(n)) {
                self.message = match direction {
                    Move::Up | Move::Down => format!("pitch {}", note.pitch),
                    _ => {
                        let name = self.track_name(t);
                        format!("{name} at {}", beat_label(note.beat, note.step))
                    }
                };
            }
            self.audition(t, Some(n));
        }
    }

    /// Pattern > Compact tracks (the tools panel's button): every track
    /// shortened to its shortest loop, when its notes repeat one.
    pub fn compact_tracks(&mut self) {
        self.undoable(Self::compact_tracks_now);
    }

    fn compact_tracks_now(&mut self) {
        let count = self.editor.compact_pattern(self.pattern_index);
        if count == 0 {
            self.message = "no track repeats a shorter loop".into();
            return;
        }
        self.selection.selected = None;
        self.clamp_selection();
        self.edited();
        self.message = format!("compacted {}", count_label(count, "track"));
    }

    /// Pattern > Clear pattern: every track's notes removed, the tracks and
    /// their attributes kept.
    pub fn clear_pattern(&mut self) {
        self.undoable(Self::clear_pattern_now);
    }

    fn clear_pattern_now(&mut self) {
        if !self.pattern().is_some_and(|p| p.tracks.iter().any(|t| !t.notes.is_empty())) {
            self.message = "no notes to clear".into();
            return;
        }
        self.editor.clear_pattern(self.pattern_index);
        self.selection.selected = None;
        self.clamp_selection();
        self.edited();
        self.message = "cleared notes".into();
    }

    /// Delete: the zone's notes, else the selected note, else the cursor
    /// step's.
    pub fn delete_selection(&mut self) {
        let selected = self.selection.cursor.and_then(|c| Some((c.track, self.selected_at(c)?)));
        match selected.filter(|_| !self.piano_roll_open() && self.selection.zone.is_none()) {
            Some((t, n)) => self.grid_delete_note(t, n),
            None => self.delete_step(),
        }
    }

    /// Clear the zone, else the cursor step (Ctrl+Z undoes it).
    pub fn delete_step(&mut self) {
        if self.piano_roll_open() {
            self.roll_delete();
        } else if let Some(zone) = self.selection.zone {
            self.delete_zone(&zone);
        } else if self.selection.cursor.is_some() {
            self.undoable(Self::delete_step_now);
        }
    }

    /// L: accent the notes of the cursor step, or take their accent off.
    pub fn toggle_accent(&mut self) {
        let Some(c) = self.selection.cursor else { return };
        let name = self.track_name(c.track);
        let at = beat_label(c.beat, c.step);
        match self.editor.toggle_accent(self.pattern_index, c.track, c.beat, c.step) {
            Some(accent) => {
                self.edited();
                self.message = format!("{} on {name} at {at}", if accent { "accent" } else { "no accent" });
            }
            None => self.message = format!("no note to accent on {name} at {at}"),
        }
    }

    /// How many notes step `c` holds.
    pub(super) fn step_note_count(&self, c: StepAt) -> usize {
        self.track(c.track).map_or(0, |track| track.notes.iter().filter(|n| n.is_at(c.beat, c.step)).count())
    }

    fn delete_step_now(&mut self) {
        let Some(c) = self.selection.cursor else { return };
        let count = self.step_note_count(c);
        let name = self.track_name(c.track);
        if self.editor.delete_step(self.pattern_index, c.track, c.beat, c.step) {
            self.edited();
            self.message =
                format!("deleted {} on {name} at {}", count_label(count, "note"), beat_label(c.beat, c.step));
        }
        self.selection.selected = None;
    }

    pub fn deselect(&mut self) {
        self.selection.clear();
    }

    /// The track the cursor is on, else the selected note's.
    pub(super) fn focus_track(&self) -> Option<usize> {
        self.selection.focus_track().filter(|&t| self.track(t).is_some())
    }

    pub fn toggle_row(&mut self, t: usize, key: &str) {
        if self.track(t).is_some() && self.editor.toggle_track(self.pattern_index, t, key) {
            self.edited();
        }
    }

    pub fn change_length(&mut self, delta: i32) {
        let Some(beats) = self.pattern().map(|p| p.beat_count()) else { return };
        self.set_length(beats + delta);
    }

    pub fn next_grid(&mut self) {
        let Some(t) = self.edited_track() else { return };
        if self.editor.next_steps_per_beat(self.pattern_index, t) {
            self.edited();
            self.clamp_selection();
        }
    }

    pub fn shorten_loop(&mut self) {
        let Some(t) = self.edited_track() else { return };
        if self.editor.shorten_loop(self.pattern_index, t) {
            self.edited();
        }
    }

    /// Ctrl+T: a new track named [`DEFAULT_TRACK_NAME`] (the menus and the
    /// button let the user choose the instrument: `session_grid.rs`).
    pub fn add_track(&mut self) {
        self.add_track_named(DEFAULT_TRACK_NAME);
    }

    /// A new track named `name`, the cursor on it.
    pub fn add_track_named(&mut self, name: &str) {
        if self.pattern().is_none() {
            return;
        }
        match self.editor.add_track(self.pattern_index, name, DEFAULT_STEPS_PER_BEAT) {
            Ok(t) => {
                self.selection.put_cursor(StepAt { track: t, beat: 0, step: 0 });
                self.edited();
            }
            Err(e) => self.message = e,
        }
    }

    /// Remove the track shown as edited, never the last one.
    pub fn remove_track(&mut self) {
        let Some(t) = self.edited_track() else { return };
        match self.editor.can_remove_track(self.pattern_index) {
            Ok(()) => self.undoable(|s| s.remove_track_now(t)),
            Err(e) => self.message = format!("cannot delete the track: {e}"),
        }
    }

    fn remove_track_now(&mut self, t: usize) {
        match self.editor.remove_track(self.pattern_index, t) {
            Ok(()) => {
                self.abandon_holds();
                self.selection.track_removed(t);
                self.edited();
                self.clamp_selection();
                self.message = "track deleted".into();
            }
            Err(e) => self.message = format!("cannot delete the track: {e}"),
        }
    }

    pub(super) fn clear_track_now(&mut self, t: usize) {
        let Some(name) = self.track(t).map(|track| track.name.clone()) else { return };
        if self.editor.clear_track(self.pattern_index, t) {
            self.selection.selected = None;
            self.edited();
            self.message = format!("cleared notes on \"{name}\"");
        }
    }

    /// Ctrl+N: a new pattern with a track for each instrument of the kit
    /// used (the usual drum tracks when the kit has none).
    pub fn new_pattern(&mut self) {
        let names: Vec<String> = match self.kit().map(Kit::track_names) {
            Some(names) if !names.is_empty() => names.into_iter().map(str::to_owned).collect(),
            _ => DEFAULT_TRACK_NAMES.map(str::to_owned).to_vec(),
        };
        let name = self.editor.new_pattern_name();
        let added = self.editor.try_batch(&format!("Add pattern \"{name}\""), |editor| {
            let p = editor.add_pattern(Some(&name));
            for track in &names {
                editor.add_track(p, track, DEFAULT_STEPS_PER_BEAT)?;
            }
            Ok::<_, String>(p)
        });
        match added {
            Ok(p) => {
                self.set_shown_pattern(p);
                self.edited();
            }
            Err(e) => self.message = format!("no new pattern: {e}"),
        }
    }

    pub fn duplicate_pattern(&mut self) {
        if let Some(index) = self.editor.duplicate_pattern(self.pattern_index) {
            self.set_shown_pattern(index);
            self.edited();
        }
    }

    /// Pattern > Delete pattern: the pattern shown and its clips, said.
    pub(super) fn remove_pattern(&mut self) {
        self.undoable(|s| match s.remove_pattern_with_clips(s.pattern_index) {
            Ok((name, clips)) => {
                s.edited();
                let clips = match clips {
                    0 => String::new(),
                    1 => " and its clip in the songs".to_owned(),
                    n => format!(" and its {n} clips in the songs"),
                };
                s.message = format!("deleted the pattern \"{name}\"{clips}");
            }
            Err(message) => s.message = message,
        });
    }

    /// Remove pattern `p` and its clips of every song, in one undo
    /// step; the pattern shown or playing stays the same one when it is
    /// another. Its name and the clips removed.
    pub(super) fn remove_pattern_with_clips(&mut self, p: usize) -> Result<(String, usize), String> {
        let library = self.editor.library();
        if library.patterns.len() <= 1 {
            return Err("The last pattern of the library stays".into());
        }
        let Some(id) = library.patterns.get(p).map(|pattern| pattern.id.clone()) else {
            return Err(format!("No pattern {}", p + 1));
        };
        let (name, songs) = (self.pattern_label(&id), library.songs.len());
        let clips = self.editor.try_batch(&format!("Delete pattern \"{name}\""), |editor| {
            let mut clips = 0;
            for s in 0..songs {
                clips += editor.remove_pattern_clips(&id, Some(s))?.len();
            }
            if !editor.remove_pattern(p) {
                return Err("the pattern was not deleted".to_owned());
            }
            Ok(clips)
        })?;
        if self.pattern_index > p {
            self.pattern_index -= 1;
        }
        if let Some(controller) = self.playback.controller_mut() {
            controller.remove_pattern(p);
        }
        self.clamp_selection();
        Ok((name, clips))
    }

    /// Ctrl+C: the notes of the zone, else of the cursor step (with Shift,
    /// or no cursor: the track).
    pub fn copy(&mut self, scope: CopyScope) {
        if scope == CopyScope::Step && self.piano_roll_open() {
            return self.roll_copy();
        }
        if scope == CopyScope::Step
            && let Some(zone) = self.selection.zone
        {
            return self.copy_zone(&zone);
        }
        let t = if scope == CopyScope::Track { self.edited_track() } else { self.focus_track() };
        let Some(source) = t.and_then(|t| self.track(t)).cloned() else { return };
        let name = source.name.clone();
        if scope == CopyScope::Track || self.selection.cursor.is_none() {
            self.message = format!("copied track \"{name}\" ({})", count_label(source.notes.len(), "note"));
            self.selection.clipboard = Some(Clipboard::Track(Box::new(source)));
        } else if let Some(c) = self.selection.cursor {
            let notes: Vec<Note> = source.notes.iter().filter(|n| n.is_at(c.beat, c.step)).cloned().collect();
            if notes.is_empty() {
                self.message = format!("no note to copy on {name} at {}", beat_label(c.beat, c.step));
                return;
            }
            self.message =
                format!("copied {} on {name} at {}", count_label(notes.len(), "note"), beat_label(c.beat, c.step));
            self.selection.clipboard = Some(Clipboard::Step(notes));
        }
    }

    /// Ctrl+V: the copied step or zone at the cursor, or the copied track
    /// after the focused one (with Shift, only a track).
    pub fn paste(&mut self, scope: CopyScope) {
        let p = self.pattern_index;
        match self.selection.clipboard.clone() {
            None => self.message = "clipboard is empty".into(),
            Some(Clipboard::Track(track)) => {
                let after = self.edited_track().map(|t| t + 1);
                match self.editor.paste_track(p, after, &track) {
                    Ok(t) => {
                        self.selection.put_cursor(StepAt { track: t, beat: 0, step: 0 });
                        self.edited();
                    }
                    Err(e) => self.message = e,
                }
            }
            Some(Clipboard::Step(_) | Clipboard::Block(_) | Clipboard::Roll(_)) if scope == CopyScope::Track => {
                self.message = "no track copied".into();
            }
            Some(Clipboard::Roll(block)) if self.piano_roll_open() => self.roll_paste(&block),
            Some(Clipboard::Roll(_)) => self.message = "notes copied in the piano roll paste in the piano roll".into(),
            Some(Clipboard::Step(_) | Clipboard::Block(_)) if self.piano_roll_open() => {
                self.message = "notes copied in the grid paste in the grid".into();
            }
            Some(Clipboard::Block(block)) => self.paste_block(&block),
            Some(Clipboard::Step(notes)) => {
                let c = self.selection.cursor.unwrap_or(StepAt::FIRST);
                if self.editor.paste_step_notes(p, c.track, c.beat, c.step, &notes) {
                    self.selection.put_cursor(c);
                    self.edited();
                }
            }
        }
    }

    /// The pattern `beats` long (1 to [`ordrumbox_core::steps::MAX_BEAT_COUNT`], else refused with a message).
    pub(super) fn set_length(&mut self, beats: i32) {
        let outcome = self.editor.set_pattern_beat_count(self.pattern_index, beats);
        if self.edit_outcome(outcome) {
            self.clamp_selection();
        }
    }

    /// Remove every note of track `t`.
    pub(super) fn clear_track(&mut self, t: usize) {
        let Some(track) = self.track(t) else { return };
        if track.notes.is_empty() {
            self.message = "no notes to clear".into();
        } else {
            self.undoable(|s| s.clear_track_now(t));
        }
    }
}
