//! What each control of the editors does once used: a knob set, a select
//! chosen, a button clicked, sent to the edit it is for (`session_panel_edit.rs`)
//! or to its own part of the session.

use ordrumbox_core::arp::ArpDirection;
use ordrumbox_core::json::Value;
use ordrumbox_core::{Groove, Note, Scales, SoundChoice};
use ordrumbox_engine::kit::edit::{SampleField, move_sample};
use ordrumbox_logic::UndoStep;

use super::Session;
use super::session_cartridge::fx_switch;
use super::session_panel::history_label;
use crate::command::Command;
use crate::editors::{self, ArpChange, KNOB_BAR, LfoView};
use crate::file_request::Purpose;
use crate::panel::{BreedControl, ChordControl, Id};

impl Session {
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
            Id::Lfo(i, param) => {
                self.update_lfo(t, i, (param.key(), Value::Number(value)), (param.key(), UndoStep::Joined));
            }
            Id::NoteKnob(key) | Id::NoteFader(key) => self.note_value(t, key, value),
            Id::FrontKnob(path) => self.set_front_value(t, path, value),
            _ => {}
        }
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
            Id::ModalControl(setting) => {
                if let Some(option) = self.offered(id, value) {
                    self.choose_form_setting(setting, option);
                }
            }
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
                if let (Some(sample), Some(target)) = (self.kit_editor.sample(), target)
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
                let Some(value) = selected_value(key, value) else { return };
                self.update_track(t, &[(key, value)], &format!("{} on {name}", history_label(id)), UndoStep::Own);
            }
            Id::LfoAdd => {
                if let Some(index) = self.offered(id, value) {
                    self.add_lfo(t, index);
                }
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
                let updates = arp_updates(&note, &self.generators.scales, key, value);
                self.update_note(t, &updates, &format!("Edit note {} on {name}", history_label(id)), UndoStep::Own);
            }
            _ => {}
        }
    }

    /// A button, LED, tab or row clicked.
    pub(super) fn activate(&mut self, id: Id) {
        match id {
            Id::Tab(tab) => self.show_editor_tab(tab),
            Id::GenerationTab(i) => self.editors.generation_tab = i,
            Id::LfoPopup(control) => self.lfo_popup_activate(control),
            Id::GenerationAdvanced => self.editors.generation_advanced = !self.editors.generation_advanced,
            Id::Row(_) => self.select_row(id),
            Id::LoadSample => self.open_picker(Purpose::ReplaceTrackSample),
            Id::SongButton(button) => self.song_button(button),
            Id::Transport => self.toggle_play(),
            Id::Panic => self.panic(),
            Id::RecordAutomation => self.toggle_automation_recording(),
            Id::View(view) => self.press_view_button(view),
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
                if let Some(sample) = self.kit_editor.sample() {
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
                let (Some(target), Some(lfo)) = (editors::lfo_target(i), LfoView::new(&track, i)) else { return };
                let value = if lfo.is_on() { Value::Null } else { Value::Object(lfo.into_object()) };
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
            Id::LfoWave(i, wave) => self.set_lfo_wave(t, i, wave),
            Id::LfoRate(i, rate) => self.set_lfo_rate(t, i, rate),
            Id::LfoAdd => self.open_lfo_list(t),
            Id::LfoEdit(i) => self.edit_listed_lfo(t, i),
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
}

/// What choosing `value` in the select of the setting `key` sets it to;
/// `None` for a groove that is no preset (`Custom`).
fn selected_value(key: &str, value: &str) -> Option<Value> {
    if key == "groove" {
        // None of its own: the track plays the pattern's.
        let is_own = value != editors::PATTERN_GROOVE;
        return if is_own { Groove::preset(value).map(|groove| groove.to_json()) } else { Some(Value::Null) };
    }
    if editors::NUMERIC_SELECTS.contains(&key) {
        return Some(Value::from(value).to_number().map_or(Value::Null, Value::Number));
    }
    Some(Value::from(value))
}

/// What choosing `value` as the arpeggio's scale or, for any other `key`, its
/// direction changes on `note`.
fn arp_updates(note: &Note, scales: &Scales, key: &str, value: &str) -> [(&'static str, Value); 2] {
    let (field, change) = if key == "arpScale" {
        ("arpScale", ArpChange { scale: Some(value), ..ArpChange::default() })
    } else {
        ("arpDirection", ArpChange { direction: ArpDirection::from_name(value), ..ArpChange::default() })
    };
    [(field, Value::from(value)), ("arp", editors::arp_value(note, scales, change))]
}
