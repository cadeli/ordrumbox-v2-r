//! The edits the editors' widgets make: a track's settings, sound, loop,
//! LFOs and filter, the note editor's note, a kit sample's knobs, and the
//! sounds assigned to a pattern's tracks. Each one is an undo step named by
//! its control.

use std::path::Path;
use std::time::Instant;

use ordrumbox_core::SetField;
use ordrumbox_core::json::Value;
use ordrumbox_engine::kit::edit::SampleField;
use ordrumbox_logic::UndoStep;

use super::session_chrome::EditorPane;
use super::session_panel::{NoteTarget, history_label};
use super::session_selection::DetachedNote;
use super::{Session, session_instrument_menu};
use crate::editors::{self, ArpChange};
use crate::file_request::FileTarget;
use crate::menu_action::InstrumentAction;
use crate::panel::{Dropdown, Id};

impl Session {
    /// View > Track editor.
    pub fn toggle_track_editor(&mut self) {
        if self.is_jam_open() {
            return self.say("the list and the pads take the track editor's place on the stage");
        }
        if self.is_pedals_open() {
            return self.say("the pedals take the track editor's place: their knobs are its FX tab");
        }
        self.chrome.panes.toggle(self.track_editor_pane());
        self.chrome.widgets.focus = None;
        self.chrome.widgets.close_dropdown();
    }

    /// View > Note editor.
    pub fn toggle_note_editor(&mut self) {
        if !self.edits_notes() {
            return self.say("the note editor goes under the grid, Orbit and the piano roll");
        }
        self.chrome.panes.toggle(EditorPane::Note);
        self.chrome.widgets.focus = None;
        self.chrome.widgets.close_dropdown();
    }

    // ─── What the widgets do ─────────────────────────────────────────────────

    /// Settings of track `t` updated, one step of history named `description`.
    pub(super) fn update_track(&mut self, t: usize, updates: &[(&str, Value)], description: &str, undo: UndoStep) {
        if self.editor.update_track(self.pattern_index, t, updates, Some(description), undo) {
            self.edited();
        }
    }

    /// A row's label clicked.
    pub(super) fn select_row(&mut self, id: Id) {
        if let Id::Generation(key) | Id::Compose(key) | Id::Loop(key) | Id::Fx(key) | Id::Row(key) = id {
            self.editors.selected_prop = Some(key);
        }
    }

    /// Setting `field` of the kit sample track `t` plays set to `value`.
    pub(super) fn set_track_sample_value(&mut self, t: usize, field: SampleField, value: f64) {
        if let Some((kit, sample)) = self.track_kit_sample(t) {
            self.set_kit_sample_value(kit, sample, field, value);
        }
    }

    /// A loop setting of track `t` set to `value` (the loop length held to the track's length).
    pub(super) fn loop_slider(&mut self, t: usize, key: &'static str, value: f64) {
        let Some(track) = self.track(t) else { return };
        let description = format!("{} on {}", history_label(Id::Loop(key)), track.name);
        let max_steps = f64::from(track.whole_loop_steps());
        match key {
            "stepsPerBeat" => {
                if self.editor.set_steps_per_beat(self.pattern_index, t, value, UndoStep::Joined) {
                    self.edited();
                    self.clamp_selection();
                }
            }
            "loopLength" => {
                self.update_track(t, &[(key, Value::Number(value.min(max_steps)))], &description, UndoStep::Joined)
            }
            _ => self.update_track(t, &[(key, Value::Number(value))], &description, UndoStep::Joined),
        }
    }

    pub(super) fn note_value(&mut self, t: usize, key: &'static str, value: f64) {
        let Some(note) = self.shown_note(t) else { return };
        let scales = &self.generators.scales;
        let (updates, what) = if key == "arpRange" {
            let range = value.max(0.0) as usize;
            (
                vec![(
                    "arp",
                    editors::arp_value(&note, scales, ArpChange { range: Some(range), ..ArpChange::default() }),
                )],
                "arp".to_owned(),
            )
        } else if key == "arpOctaves" {
            let octaves = value.max(1.0) as usize;
            (
                vec![(
                    "arp",
                    editors::arp_value(&note, scales, ArpChange { octaves: Some(octaves), ..ArpChange::default() }),
                )],
                "arp octaves".to_owned(),
            )
        } else {
            (vec![(key, Value::Number(value))], history_label(Id::NoteFader(key)))
        };
        let description = format!("Edit note {what} on {}", self.track_name(t));
        self.update_note(t, &updates, &description, UndoStep::Joined);
    }

    /// `cmd.updateNote` on the note editor's note (a detached default note
    /// is changed in place, without history).
    pub(super) fn update_note(&mut self, t: usize, updates: &[(&str, Value)], description: &str, undo: UndoStep) {
        match self.note_target(t) {
            NoteTarget::Note(n) => {
                if self.editor.update_note(self.pattern_index, t, n, updates, Some(description), undo) {
                    self.edited();
                }
            }
            NoteTarget::Detached => {
                let mut note = self.shown_note(t).unwrap_or_default();
                for (key, value) in updates {
                    match note.set_field(key, value) {
                        SetField::Set => {}
                        SetField::WrongType => self.message = format!("note {key}: wrong type ({value}), not set"),
                        SetField::Unknown => self.message = format!("note {key}: no such setting, not set"),
                    }
                }
                self.selection.detached = Some(DetachedNote { track: t, note });
            }
            NoteTarget::Empty { .. } => {}
        }
    }

    pub(super) fn set_kit_value(&mut self, field: SampleField, value: f64) {
        let Some(sample) = self.kit_editor.sample() else { return };
        self.set_kit_sample_value(self.kit_index, sample, field, value);
    }

    /// The reverse or loop switch of a sample turned over.
    pub(super) fn toggle_sample_switch(&mut self, kit: usize, sample: usize, field: SampleField) {
        let Some(on) = self.kits.sample(kit, sample).map(|s| s.switches()).and_then(|switches| switches.get(field))
        else {
            return;
        };
        self.set_kit_sample_value(kit, sample, field, if on { 0.0 } else { 1.0 });
    }

    /// A kit knob: the kit changes now, the player and the disk shortly after.
    pub(super) fn set_kit_sample_value(&mut self, kit: usize, sample: usize, field: SampleField, value: f64) {
        if let Some(message) = self.kits.sample_mut(kit, sample).and_then(|s| s.set_value(field, value)) {
            self.not_undoable(&message);
            self.saving.kits.touch();
        }
    }

    /// Apply waiting kit knob edits when due; when they will be.
    pub(super) fn flush_kits(&mut self) -> Option<Instant> {
        if let Err(next) = self.saving.kits.ready() {
            return next;
        }
        let message = self.message.clone();
        self.kits_changed(message);
        None
    }

    /// The Sound tab's instrument menus under `rect` (`current` is the
    /// track's instrument): the categories of the instruments that have samples.
    pub(super) fn instrument_menu(&mut self, current: &str, rect: crate::rect::Rect) {
        let sampled = self.sampled_instruments();
        let lines = session_instrument_menu::category_lines_where(|id| sampled.contains(id));
        let title = format!("Instrument: {current}");
        let search = session_instrument_menu::instrument_lines_where(|id| sampled.contains(id));
        let menu = Dropdown::menu(Id::InstrumentMenu, rect.x, rect.bottom(), title, lines).with_search(search, None);
        self.chrome.widgets.open_dropdown(menu);
    }

    /// A line of the Sound tab's instrument menus, picked in `menu`: a
    /// category opens its instruments beside it, an instrument is the track's.
    pub(super) fn instrument_menu_pick(&mut self, action: InstrumentAction, menu: Dropdown) {
        match action {
            InstrumentAction::Category(index) => {
                let sampled = self.sampled_instruments();
                self.category_submenu(Id::InstrumentMenu, index, menu, |id| sampled.contains(id));
            }
            InstrumentAction::Instrument(id) => self.select(Id::Instrument, &id),
            InstrumentAction::FreeName => {}
        }
    }

    /// `value`, chosen in select `id`, as a `T`. The select offers only such
    /// values: one that does not read is said, and changes nothing.
    pub(super) fn offered<T: std::str::FromStr<Err: std::fmt::Display>>(&mut self, id: Id, value: &str) -> Option<T> {
        // The error is said: `ok` only drops what is said.
        value.parse().map_err(|e| self.message = format!("{}: {value}: {e}", history_label(id))).ok()
    }

    /// The load button's file: the track's sample replaced.
    pub(super) fn replace_track_sample(&mut self, target: &FileTarget, path: &Path) {
        if *target == FileTarget::Whole {
            self.message = "this track plays no sample of the kits".into();
            return;
        }
        let replaced = self.target_sample(target).and_then(|(kit, sample)| self.kits.replace_sample(kit, sample, path));
        match replaced {
            Ok(message) => {
                self.track_analysis.borrow_mut().clear();
                self.kits_changed(message);
            }
            Err(e) => self.message = e,
        }
    }
}
