//! The piano roll's right-click menus: on the keyboard, clear the track or
//! write the next chord progression from a key; on the grid, add a chord
//! there.

use super::Session;
use super::session_chord_menu::{ADD_CHORD, plays_chords};
use super::session_labels::beat_label;
use crate::menu_action::RollAction;
use crate::panel::{Dropdown, Id, SUBMENU_MARK};
use crate::piano_roll::pitch_row;
use ordrumbox_core::midi_keys::{ROLL_LOWEST_KEY, key_name};
use ordrumbox_core::num;
use ordrumbox_core::wording::count_label;
use ordrumbox_logic::block::StepAt;
use ordrumbox_logic::composition::{self, Chord, Voicing};

impl Session {
    /// The keyboard: clear the track, or write the next progression from
    /// that key.
    pub(super) fn roll_key_menu(&mut self, t: usize, midi: i32, x: i32, y: i32) {
        let Some(track) = self.track(t) else { return };
        let progression = composition::progression(self.roll.progression_index);
        let title = format!("{} - {} {}", track.name, key_name(midi), progression.name);
        let tonic = self.roll_pitch(t, midi - ROLL_LOWEST_KEY);
        let lines = [
            (RollAction::Clear, "Clear notes".to_owned()),
            (RollAction::Sequence { tonic }, "Add sequence".to_owned()),
        ];
        self.chrome.widgets.open_dropdown(Dropdown::menu(Id::RollMenu, x, y, title, lines));
    }

    /// A cell: add or delete its note, add a chord on it.
    pub(super) fn roll_grid_menu(&mut self, t: usize, step: i64, row: i32, x: i32, y: i32) {
        let Some(track) = self.track(t) else { return };
        let (beat, beat_step) = self.roll_beat(t, step);
        let title = format!("{} @ {}.{}", track.name, beat + 1, beat_step + 1);
        let pitch = self.roll_pitch(t, row);
        let note = match self.roll_note_at(t, step, row) {
            None => (RollAction::AddNote { step, pitch }, "Add note".to_owned()),
            Some(n) => (RollAction::DeleteNote(n), "Delete note".to_owned()),
        };
        let chords = plays_chords(track)
            .then(|| (RollAction::ChordMenu { step, root: pitch }, format!("{ADD_CHORD}{SUBMENU_MARK}")));
        let lines = std::iter::once(note).chain(chords);
        self.chrome.widgets.open_dropdown(Dropdown::menu(Id::RollMenu, x, y, title, lines));
    }

    /// An action of a piano roll menu.
    pub(super) fn roll_menu_pick(&mut self, action: RollAction, menu: Dropdown) {
        let Some(t) = self.editor_track() else { return };
        let Some(name) = self.track(t).map(|track| track.name.clone()) else { return };
        match action {
            RollAction::AddNote { step, pitch } => {
                let row = pitch_row(self.track_transpose(t) + pitch);
                if let Some(n) = self.roll_add(t, step, row) {
                    self.audition(t, Some(n));
                    let (beat, beat_step) = self.roll_beat(t, step);
                    self.message =
                        format!("added note (pitch {}) on {name} at {}", num::text(pitch), beat_label(beat, beat_step));
                }
            }
            RollAction::DeleteNote(n) => {
                let Some(note) = self.track(t).and_then(|track| track.notes.get(n)).cloned() else { return };
                if self.roll_delete_note(t, n) {
                    self.message = format!("deleted note on {name} at {}", beat_label(note.beat, note.step));
                }
            }
            RollAction::ChordMenu { step, root } => {
                self.chord_submenu(menu, |chord| RollAction::AddChord { chord, step, root });
            }
            RollAction::AddChord { chord, step, root } => self.roll_chord(t, step, root, chord),
            RollAction::Clear => self.clear_track(t),
            RollAction::Sequence { tonic } => self.roll_sequence_from(t, tonic),
        }
    }

    /// Add `chord` from `root` on `step` of track `t`.
    pub(super) fn roll_chord(&mut self, t: usize, step: i64, root: f64, chord: Chord) {
        let (beat, beat_step) = self.roll_beat(t, step);
        self.write_chord(StepAt { track: t, beat, step: beat_step }, &Voicing::of(chord, root));
    }

    /// Replace the track's notes with the next progression from `tonic`,
    /// a chord per measure (one undo step).
    pub(super) fn roll_sequence_from(&mut self, t: usize, tonic: f64) {
        let progression = composition::progression(self.roll.progression_index);
        let count = self.editor.write_progression(self.pattern_index, t, progression, tonic);
        if count == 0 {
            return;
        }
        self.roll.progression_index += 1;
        self.edited();
        self.selection.selected = Some((t, 0));
        let row = pitch_row(self.track_transpose(t) + tonic);
        self.roll.cursor = Some((0, row));
        let name = self.track_name(t);
        self.message = format!(
            "Replaced with sequence \"{}\" ({}, 1 chord/measure) - {name}",
            progression.name,
            count_label(count, "note")
        );
    }
}
