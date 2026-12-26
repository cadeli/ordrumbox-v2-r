//! The edits the editors' widgets make: a track's settings, sound, loop,
//! LFOs and filter, the note editor's note, a kit sample's knobs, and the
//! sounds assigned to a pattern's tracks. Each one is an undo step named by
//! its control.

use super::session_chrome::EditorPane;
use super::session_selection::DetachedNote;
use ordrumbox_core::SoundChoice;
use ordrumbox_core::arp::ArpDirection;
use ordrumbox_core::groove::PICKED_GROOVE_AMOUNT;
use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::{Groove, SetField, Track};
use ordrumbox_logic::UndoStep;

use super::session_cartridge::{fx_switch, fx_type_updates};
use super::session_panel::{NoteTarget, history_label};
use super::{Session, session_instrument_menu};
use crate::command::Command;
use crate::editors::{self, ArpChange, KNOB_BAR};
use crate::file_request::{FileTarget, Purpose};
use crate::menu_action::InstrumentAction;
use crate::panel::{BreedControl, ChordControl, Dropdown, Id, JamControl, LfoParam};
use ordrumbox_engine::kit::edit::{SampleField, move_sample};
use std::path::Path;
use std::time::Instant;

impl Session {
    /// View > Track editor.
    pub fn toggle_track_editor(&mut self) {
        if self.is_jam_open() {
            return self.say("JAM shows no track editor: MIX, or another view, does");
        }
        self.chrome.panes.toggle(self.track_editor_pane());
        self.chrome.widgets.focus = None;
        self.chrome.widgets.close_dropdown();
    }

    /// View > Note editor.
    pub fn toggle_note_editor(&mut self) {
        if self.is_jam_open() {
            return self.say("JAM shows no note editor: the grid does");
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

    /// A knob or a slider set to `value`.
    pub(super) fn set_value(&mut self, id: Id, value: f64) {
        // The controls that do not act on the track in the editor.
        match id {
            Id::Bpm => return self.set_tempo(value),
            Id::Macro(key) => return self.set_macro(key, value),
            Id::PatternGrooveAmount => return self.set_pattern_groove_amount(value),
            Id::Master(key) => return self.set_master_value(key, value),
            Id::Returns(key) => return self.set_returns_value(key, value),
            Id::SynthField(fi) => return self.synth_value(fi, value),
            Id::Breed(_) => return self.set_strangeness(value),
            Id::Chord(_) => return self.set_chord_octave(value),
            Id::KitKnob(field) => return self.set_kit_value(field, value),
            Id::OrbitLoop(t) => return self.loop_slider(t, "loopLength", value),
            Id::MixerKnob(t, key) => return self.set_mixer_knob(t, key, value),
            Id::TrackVolume(t) => return self.set_track_control(t, ordrumbox_core::AutomationTarget::Volume, value),
            _ => {}
        }
        let Some(t) = self.editor_track() else { return };
        let name = self.track_name(t);
        // The track editor's controls a lane can set: the mixer's, lanes included.
        if let Id::KnobBar(key) | Id::Fx(key) | Id::Generation(key) | Id::Loop(key) = id
            && let Some(target) = ordrumbox_core::AutomationTarget::from_track_key(key)
        {
            return self.set_track_control(t, target, value);
        }
        match id {
            Id::KnobBar(key) => {
                let label = KNOB_BAR.iter().find(|(p, _)| p.key == key).map_or(key, |(p, _)| p.label);
                self.update_track(t, &[(key, Value::Number(value))], &format!("{label} on {name}"), UndoStep::Joined);
            }
            Id::Fx(key) | Id::Generation(key) | Id::Compose(key) => self.update_track(
                t,
                &[(key, Value::Number(value))],
                &format!("{} on {name}", history_label(id)),
                UndoStep::Joined,
            ),
            Id::Loop(key) => self.loop_slider(t, key, value),
            // The sample's settings, settings of the kit: not undoable.
            Id::SampleKnob(field) => self.set_track_sample_value(t, field, value),
            Id::Decay => self.set_track_sample_value(t, SampleField::Decay, value),
            Id::Lfo(i, param) => self.lfo_value(t, i, param, value),
            Id::NoteKnob(key) | Id::NoteFader(key) => self.note_value(t, key, value),
            Id::FrontKnob(path) => self.set_front_value(t, path, value),
            _ => {}
        }
    }

    /// Setting `field` of the kit sample track `t` plays set to `value`.
    fn set_track_sample_value(&mut self, t: usize, field: SampleField, value: f64) {
        if let Some((kit, sample)) = self.track_kit_sample(t) {
            self.set_kit_sample_value(kit, sample, field, value);
        }
    }

    /// A loop setting of track `t` set to `value` (the loop length held to the track's length).
    fn loop_slider(&mut self, t: usize, key: &'static str, value: f64) {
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

    /// The LFO object of target `i` (a default one first); `None` for no target.
    fn lfo_object(&self, t: usize, i: u8, kind: &str) -> Option<(Object, &'static editors::LfoTarget, bool)> {
        let target = editors::lfo_target(i)?;
        let current = self.track(t).and_then(|tr| tr.field(target.lfo_key)).and_then(|v| v.as_object().cloned());
        let created = current.is_none();
        let object = current.unwrap_or_else(|| {
            let mut o = Object::new();
            o.insert("type", Value::String(kind.to_owned()));
            o.insert("freq", Value::Number(1.0));
            o.insert("min", Value::Number(target.prop.min));
            o.insert("max", Value::Number(target.prop.max));
            o.insert("phase", Value::Number(0.0));
            o
        });
        Some((object, target, created))
    }

    fn lfo_value(&mut self, t: usize, i: u8, param: LfoParam, value: f64) {
        let Some((mut object, target, _)) = self.lfo_object(t, i, "sine") else { return };
        object.insert(param.key(), Value::Number(value));
        let description = format!("LFO {} on {}", param.key(), self.track_name(t));
        self.update_track(t, &[(target.lfo_key, Value::Object(object))], &description, UndoStep::Joined);
    }

    fn note_value(&mut self, t: usize, key: &'static str, value: f64) {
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
    fn update_note(&mut self, t: usize, updates: &[(&str, Value)], description: &str, undo: UndoStep) {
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

    fn set_kit_value(&mut self, field: SampleField, value: f64) {
        let Some(sample) = self.kit_editor.sample else { return };
        self.set_kit_sample_value(self.kit_index, sample, field, value);
    }

    /// The reverse or loop switch of a sample turned over.
    fn toggle_sample_switch(&mut self, kit: usize, sample: usize, field: SampleField) {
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
    pub(super) fn instrument_menu(&mut self, current: &str, rect: crate::panel::Rect) {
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

    /// A select whose value is not a track's or a note's setting: a list of
    /// the header, the song view, the piano roll, the synth or the kits.
    /// Whether `id` was one of them.
    fn select_shared(&mut self, id: Id, value: &str) -> bool {
        match id {
            Id::PatternList => {
                // Select that pattern.
                if let Some(index) = self.offered::<usize>(id, value)
                    && index < self.editor.library().patterns.len()
                {
                    self.show_pattern(index);
                }
            }
            Id::KitList => {
                if let Some(index) = self.offered(id, value) {
                    self.run(Command::Kit(index));
                }
            }
            Id::SongList => {
                if let Some(index) = self.offered(id, value) {
                    self.select_song(index);
                }
            }
            Id::StyleList => self.choose_style(value),
            Id::Jam(JamControl::Side) => self.select_stage_side(value),
            Id::PatternScale | Id::PatternKey => self.set_harmony(id, value),
            Id::PatternGroove => self.set_pattern_groove(value),
            Id::Beats => {
                if let Some(beats) = self.offered(id, value) {
                    self.set_length(beats);
                }
            }
            Id::TrackList => self.set_edited_track(value),
            Id::RollTrack => {
                if let Some(t) = self.offered(id, value) {
                    self.select_roll_track(t);
                }
            }
            Id::SynthPreset | Id::SynthField(_) | Id::SynthCards => self.synth_select(id, value),
            Id::Breed(BreedControl::Other) => self.set_other_parent(value),
            Id::Chord(ChordControl::Length) => self.set_chord_length(value),
            Id::LaneList => self.set_lane(value),
            Id::KitKit => {
                let target = self.kits.kits().iter().position(|k| k.name == value);
                if let (Some(sample), Some(target)) = (self.kit_editor.sample, target)
                    && let Some(message) = move_sample(self.kits.kits_mut(), self.kit_index, sample, target)
                {
                    self.kits_changed(message);
                }
            }
            Id::KitSampleInstrument(sample) => self.kit_set_instrument(sample, value),
            _ => return false,
        }
        true
    }

    /// A select set to `value`.
    pub(super) fn select(&mut self, id: Id, value: &str) {
        if self.select_shared(id, value) {
            return;
        }
        let Some(t) = self.editor_track() else { return };
        let name = self.track_name(t);
        match id {
            Id::TrackSelect(key) => {
                // An effect's type turns the effect on, as a wave turns its LFO on.
                let Some(track) = self.track(t) else { return };
                let updates = match editors::fx_of_type(key) {
                    Some(fx) => fx_type_updates(track, fx, value),
                    None if key == "groove" => match groove_updates(track, value) {
                        Some(updates) => updates,
                        None => return,
                    },
                    None if editors::NUMERIC_SELECTS.contains(&key) => {
                        vec![(key, Value::from(value).to_number().map_or(Value::Null, Value::Number))]
                    }
                    None => vec![(key, Value::String(value.to_owned()))],
                };
                self.update_track(t, &updates, &format!("{} on {name}", history_label(id)), UndoStep::Own);
            }
            Id::LfoType(i) => {
                let Some((mut object, target, _)) = self.lfo_object(t, i, value) else { return };
                object.insert("type", Value::String(value.to_owned()));
                let updates = [(target.lfo_key, Value::Object(object))];
                self.update_track(t, &updates, &format!("LFO type on {name}"), UndoStep::Own);
            }
            Id::Instrument => {
                // The instrument's first sample (the current kit's first).
                if let Some((_, url, _)) = self.samples_for(value).into_iter().next()
                    && self.editor.change_track_sound(self.pattern_index, t, &url)
                {
                    self.edited();
                }
            }
            Id::Sample => {
                if !value.is_empty() && self.editor.change_track_sound(self.pattern_index, t, value) {
                    self.edited();
                }
            }
            Id::Synth => self.pick_synth(t, value),
            Id::FrontWave => self.set_front_wave(t, value),
            Id::NoteSpin(key) => match value.parse::<f64>() {
                Ok(number) => self.note_value(t, key, number),
                Err(e) => self.message = format!("{}: {value}: {e}", history_label(id)),
            },
            Id::NoteSelect(key) => {
                let Some(note) = self.shown_note(t) else { return };
                let (field, arp) = if key == "arpScale" {
                    (
                        "arpScale",
                        editors::arp_value(
                            &note,
                            &self.generators.scales,
                            ArpChange { scale: Some(value), ..ArpChange::default() },
                        ),
                    )
                } else {
                    let direction = ArpDirection::from_name(value);
                    (
                        "arpDirection",
                        editors::arp_value(
                            &note,
                            &self.generators.scales,
                            ArpChange { direction, ..ArpChange::default() },
                        ),
                    )
                };
                let updates = [(field, Value::String(value.to_owned())), ("arp", arp)];
                self.update_note(t, &updates, &format!("Edit note {} on {name}", history_label(id)), UndoStep::Own);
            }
            _ => {}
        }
    }

    /// A button, LED, tab or row clicked.
    pub(super) fn activate(&mut self, id: Id) {
        match id {
            Id::Tab(i) => self.editors.tab = i,
            Id::GenerationTab(i) => self.editors.generation_tab = i,
            Id::GenerationAdvanced => self.editors.generation_advanced = !self.editors.generation_advanced,
            Id::Row(_) => self.select_row(id),
            Id::LoadSample => self.open_picker(Purpose::ReplaceTrackSample),
            Id::SongButton(button) => self.song_button(button),
            Id::Transport => self.toggle_play(),
            Id::Panic => self.panic(),
            Id::RecordAutomation => self.toggle_automation_recording(),
            Id::View(i) => self.show_view(i),
            Id::Mode(mode) => self.switch_mode(mode),
            Id::Master(_) | Id::MixerName(_) | Id::MixerToggle(..) | Id::MixerFx(..) => self.mixer_activate(id),
            Id::SynthButton(_) | Id::SynthPower(_) | Id::SynthField(_) => {
                self.synth_activate(id);
            }
            Id::Breed(control) => self.breed_activate(control),
            Id::SoundMap(control) => self.sound_map_activate(control),
            Id::Chord(control) => self.chord_activate(control),
            Id::Orbit(control) => self.orbit_activate(control),
            Id::Jam(control) => self.jam_activate(control),
            Id::Try(place) => self.go_back_to_try(place),
            Id::KeepTry => self.toggle_kept_try(),
            Id::GeneratePattern => self.run(Command::GeneratePattern),
            Id::AutoAll => self.run(Command::AutoAll),
            Id::Command(command) => self.run(command),
            // Played while the mouse or its key holds it (`session_perform_hold.rs`).
            Id::Stutter(_) => {}
            Id::SongDescription | Id::PatternDescription => self.text_entry(id),
            Id::PatternTags => self.pattern_tags_entry(),
            Id::KitText(key) => self.kit_text_entry(key),
            Id::KitAutoInstrument(sample) => self.kit_auto_instrument(sample),
            Id::KitToggle(field) => {
                if let Some(sample) = self.kit_editor.sample {
                    self.toggle_sample_switch(self.kit_index, sample, field);
                }
            }
            Id::SampleToggle(field) => {
                let place = self.editor_track().and_then(|t| self.track_kit_sample(t));
                if let Some((kit, sample)) = place {
                    self.toggle_sample_switch(kit, sample, field);
                }
            }
            // Only a title or a measurement, with a tooltip.
            Id::KitPlayedBy | Id::KitSampleFile => {}
            _ => {
                let Some(t) = self.editor_track() else { return };
                self.activate_on_track(t, id);
            }
        }
    }

    fn activate_on_track(&mut self, t: usize, id: Id) {
        let Some(track) = self.track(t).cloned() else { return };
        let name = &track.name;
        match id {
            Id::Regenerate => self.regenerate_track(t),
            Id::FxPower(i) => {
                let Some(fx) = editors::fx_def(i) else { return };
                let updates = fx_switch(&track, fx, &mut self.editors);
                if updates.is_empty() {
                    self.message = format!("the {} of {name} is flat: turn one of its knobs.", fx.label);
                    return;
                }
                self.update_track(t, &updates, &format!("Toggle {} on {name}", fx.label), UndoStep::Own);
            }
            Id::LfoPower(i) => {
                let Some((object, target, created)) = self.lfo_object(t, i, "sine") else { return };
                let value = if created { Value::Object(object) } else { Value::Null };
                self.update_track(
                    t,
                    &[(target.lfo_key, value)],
                    &format!("LFO {} on {name}", target.prop.label),
                    UndoStep::Own,
                );
            }
            Id::Toggle(key) => self.toggle_track_switch((t, &track), key, &format!("{} on {name}", history_label(id))),
            Id::SynthOn => self.toggle_synth_on(t),
            Id::SynthStep(step) => self.step_screen(t, Id::Synth, step),
            Id::TrackSelectStep(key, step) => self.step_screen(t, Id::TrackSelect(key), step),
            Id::LfoTypeStep(i, step) => self.step_screen(t, Id::LfoType(i), step),
            Id::AutoAssign => {
                // Auto sample back on: the synth goes and the sample is picked by name.
                let updates = if track.auto_assign {
                    SoundChoice::Sample(track.sample_path.clone()).updates()
                } else {
                    let mut updates = SoundChoice::AutoSample.updates();
                    updates.push(("synthPreset", Value::Null));
                    updates
                };
                self.update_track(t, &updates, &format!("Auto sample on {name}"), UndoStep::Own);
            }
            _ => {}
        }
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

/// The updates the groove select `name` makes to `track`: none of its own
/// for `Pattern`, else the preset's table, and an amount when the track had
/// none; `None` for a name that is no preset (`Custom`).
fn groove_updates(track: &Track, name: &str) -> Option<Vec<(&'static str, Value)>> {
    if name == editors::PATTERN_GROOVE {
        return Some(vec![("groove", Value::Null)]);
    }
    let groove = Groove::preset(name)?;
    let mut updates = vec![("groove", groove.to_json())];
    if track.groove_amount == 0.0 && !groove.is_straight() {
        updates.push(("grooveAmount", Value::Number(PICKED_GROOVE_AMOUNT)));
    }
    Some(updates)
}
