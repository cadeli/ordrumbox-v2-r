//! Edit > Preferences: one modal that gathers what the user chooses: the
//! sound output, the MIDI input, the metronome, the toasts and the text size.
//! The choices are kept in a draft; OK applies them, Esc leaves them all. The
//! sound output and the MIDI input are settings (`audioDevice`, `midiInput`):
//! a new sound output starts the sound again, which reloads the session as
//! File > Change user data folder does; a new MIDI input is opened by the program.

use std::path::Path;

use ordrumbox_core::json::Value;

use super::Session;
use super::session_labels::modal_help;
use super::session_offers::Offers;
use super::session_overlay::Overlay;
use super::session_types::RowKey;
use super::session_user_data::NO_USER_FOLDER;
use crate::audio_output::{DEVICE_KEY, NameList, device_issue};
use crate::midi_settings::{CLOCK_IN_KEY, CLOCK_OUT_KEY, MIDI_KEY, MIDI_OUT_KEY, MidiPort, MidiSettings};
use crate::overlay_key::OverlayKey;
use crate::scale::Scale;
use crate::store;
use crate::text_size::TextSize;
use crate::view::{Modal, Press};

/// The longest a device's name is shown (the modal keeps its width).
const NAME_CHARS: usize = 36;
/// The modal's title.
const TITLE: &str = "Preferences";

/// A setting of the modal; Cancel and OK follow them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Audio,
    Midi,
    ClockIn,
    MidiOut,
    ClockOut,
    Metronome,
    Toasts,
    TextSize,
}

/// A setting with a list of values: each is its text in the settings file and its label.
#[derive(Debug, Clone)]
struct Choice {
    options: Vec<(String, String)>,
    at: usize,
    /// The option chosen when the modal opened.
    was: usize,
}

impl Choice {
    /// `options`, `current` (its setting's text) among them: added at the
    /// end, as not connected, when the list has no such device.
    fn new(mut options: Vec<(String, String)>, current: &str) -> Self {
        let at = options.iter().position(|(value, _)| value == current).unwrap_or_else(|| {
            options.push((current.to_owned(), format!("{current} (not connected)")));
            options.len() - 1
        });
        Self { options, at, was: at }
    }

    fn changed(&self) -> bool {
        self.at != self.was
    }

    fn value(&self) -> &str {
        &self.options[self.at].0
    }

    /// The labels of the options, as the modal shows them.
    fn labels(&self) -> Vec<String> {
        self.options.iter().map(|(_, label)| label.chars().take(NAME_CHARS).collect()).collect()
    }

    fn change(&mut self, press: Press) {
        self.at = press.index(self.at, self.options.len());
    }
}

/// A setting on or off, and how it was when the modal opened.
#[derive(Debug, Clone, Copy)]
struct Toggle {
    is_on: bool,
    was_on: bool,
}

impl Toggle {
    fn new(is_on: bool) -> Self {
        Self { is_on, was_on: is_on }
    }

    fn flip(&mut self) {
        self.is_on = !self.is_on;
    }

    fn changed(self) -> bool {
        self.is_on != self.was_on
    }
}

/// The modal's draft.
#[derive(Debug, Clone)]
pub(super) struct Prefs {
    rows: Vec<Row>,
    row: usize,
    audio: Choice,
    midi: Choice,
    midi_out: Choice,
    clock_in: Toggle,
    clock_out: Toggle,
    metronome: bool,
    toasts: bool,
    text_size: TextSize,
}

impl Prefs {
    /// The modal: a row of each setting, then Cancel and OK.
    pub(super) fn modal(&self) -> Modal {
        let sizes: Vec<String> = TextSize::ALL.iter().map(|size| size.label().to_owned()).collect();
        let size_at = self.text_size.index();
        let modal = self.rows.iter().fold(Modal::new(TITLE), |modal, row| match row {
            Row::Audio => modal.choice("Audio output", self.audio.labels(), self.audio.at),
            Row::Midi => modal.choice("MIDI input", self.midi.labels(), self.midi.at),
            Row::ClockIn => modal.toggle("Follow MIDI clock", self.clock_in.is_on),
            Row::MidiOut => modal.choice("MIDI output", self.midi_out.labels(), self.midi_out.at),
            Row::ClockOut => modal.toggle("Send MIDI clock", self.clock_out.is_on),
            Row::Metronome => modal.toggle("Metronome", self.metronome),
            Row::Toasts => modal.toggle("Toasts", self.toasts),
            Row::TextSize => modal.choice("Text size", sizes.clone(), size_at),
        });
        modal
            .button("Cancel", false)
            .button("OK", true)
            .help(modal_help(&[("Left/Right, Enter", "change")]))
            .focus(self.row)
    }

    /// The focused setting moved by `press`: a choice stepped, a toggle flipped.
    fn change(&mut self, press: Press) {
        let Some(row) = self.rows.get(self.row) else { return };
        match row {
            Row::Audio => self.audio.change(press),
            Row::Midi => self.midi.change(press),
            Row::ClockIn => self.clock_in.flip(),
            Row::MidiOut => self.midi_out.change(press),
            Row::ClockOut => self.clock_out.flip(),
            Row::Metronome => self.metronome = !self.metronome,
            Row::Toasts => self.toasts = !self.toasts,
            Row::TextSize => {
                let sizes = TextSize::ALL;
                self.text_size = sizes[press.index(self.text_size.index(), sizes.len())];
            }
        }
    }
}

/// What the modal offers and what is chosen, for the devices and the MIDI clock.
struct DeviceChoices {
    audio: Choice,
    midi: Choice,
    midi_out: Choice,
    clock_in: bool,
    clock_out: bool,
}

impl DeviceChoices {
    /// Reads the settings file at `settings_file`; `unlisted` gets why
    /// devices or ports could not be listed, if they could not.
    fn load(offers: Offers, settings_file: Option<&Path>, unlisted: &mut Vec<String>) -> Result<Self, String> {
        let (midi, issues) = MidiSettings::load(settings_file)?;
        unlisted.extend(issues);
        let device = settings_file.map(|path| store::load_setting(path, DEVICE_KEY)).transpose()?.flatten();
        unlisted.extend(device.as_ref().and_then(device_issue));
        let mut audio = vec![(String::new(), "System default".to_owned())];
        audio.extend(listed(offers.devices(), unlisted));
        let mut midi_in = vec![
            (MidiPort::First.setting().to_owned(), "First available".to_owned()),
            (MidiPort::Off.setting().to_owned(), "None".to_owned()),
        ];
        midi_in.extend(listed(offers.midi_inputs(), unlisted));
        let mut midi_out = vec![(MidiPort::Off.setting().to_owned(), "None".to_owned())];
        midi_out.extend(listed(offers.midi_outputs(), unlisted));
        Ok(Self {
            audio: Choice::new(audio, device.as_ref().and_then(Value::as_str).unwrap_or_default()),
            midi: Choice::new(midi_in, midi.input.setting()),
            midi_out: Choice::new(midi_out, midi.output.setting()),
            clock_in: midi.clock_in,
            clock_out: midi.clock_out,
        })
    }
}

impl Session {
    /// Edit > Preferences.
    pub fn open_preferences(&mut self) {
        let offers = self.playback.offers();
        let mut unlisted = Vec::new();
        let chosen = match DeviceChoices::load(offers, self.saving.settings_file.as_deref(), &mut unlisted) {
            Ok(chosen) => chosen,
            Err(e) => {
                self.message = format!("preferences: {e}");
                return;
            }
        };
        let mut rows = Vec::new();
        if offers.devices().is_some() {
            rows.push(Row::Audio);
        }
        if offers.midi_inputs().is_some() {
            rows.extend([Row::Midi, Row::ClockIn]);
        }
        if offers.midi_outputs().is_some() {
            rows.extend([Row::MidiOut, Row::ClockOut]);
        }
        rows.extend([Row::Metronome, Row::Toasts, Row::TextSize]);
        self.chrome.overlay = Some(Overlay::Preferences(Prefs {
            rows,
            row: 0,
            audio: chosen.audio,
            midi: chosen.midi,
            midi_out: chosen.midi_out,
            clock_in: Toggle::new(chosen.clock_in),
            clock_out: Toggle::new(chosen.clock_out),
            metronome: self.transport.is_metronome_on,
            toasts: !self.flash.is_hidden,
            text_size: self.text_size(),
        }));
        if !unlisted.is_empty() {
            self.message = format!("preferences: {}", unlisted.join("; "));
        }
    }

    /// A key while the modal is open; whether it was.
    pub(super) fn prefs_key(&mut self, key: &OverlayKey) -> bool {
        let Some(Overlay::Preferences(prefs)) = &self.chrome.overlay else { return false };
        let action = key.row_key(prefs.row, prefs.rows.len());
        self.prefs_action(None, action);
        true
    }

    /// A click while the modal is open: outside it leaves it, on a control
    /// presses it (OK applies); whether it was open.
    pub(super) fn prefs_click(&mut self, width: i32, height: i32, scale: Scale, x: i32, y: i32) -> bool {
        let Some(Overlay::Preferences(prefs)) = &self.chrome.overlay else { return false };
        let hit = prefs.modal().hit((width, height), scale, (x, y));
        let (focus, action) = RowKey::from_hit(hit, prefs.rows.len());
        self.prefs_action(focus, action);
        true
    }

    /// `action` on the modal, `focus` focused first.
    fn prefs_action(&mut self, focus: Option<usize>, action: RowKey) {
        let Some(Overlay::Preferences(prefs)) = &mut self.chrome.overlay else { return };
        match action.apply(focus, prefs, |d| &mut d.row, Prefs::change) {
            RowKey::Close => self.chrome.overlay = None,
            RowKey::Run => self.apply_preferences(),
            _ => {}
        }
    }

    /// OK: the draft applied. The sound output last: it reloads the session.
    fn apply_preferences(&mut self) {
        let Some(Overlay::Preferences(prefs)) = self.chrome.overlay.take() else { return };
        self.transport.is_metronome_on = prefs.metronome;
        if prefs.toasts == self.flash.is_hidden {
            self.toggle_toasts();
        }
        self.message = "preferences kept".into();
        let mut errors = Vec::new();
        if prefs.text_size != self.text_size() {
            errors.extend(self.set_text_size(prefs.text_size).err());
        }
        errors.extend(self.apply_midi_preferences(&prefs));
        if prefs.rows.contains(&Row::Audio) && prefs.audio.changed() {
            errors.extend(self.apply_audio_preference(&prefs.audio).err());
        }
        // Last: what was not kept is never hidden by what was.
        if !errors.is_empty() {
            self.message = errors.join("; ");
        }
    }

    /// The sound output chosen, saved, and the session loaded again on it;
    /// not loaded again when that would lose edits: it is used from the next start.
    fn apply_audio_preference(&mut self, audio: &Choice) -> Result<(), String> {
        self.save_setting_value(DEVICE_KEY, Value::from(audio.value()))
            .map_err(|e| format!("audio output not saved: {e}"))?;
        let (_, label) = &audio.options[audio.at];
        let later = |why: &str| format!("audio output: {label} from the next start ({why})");
        self.write_pending().map_err(|e| later(&e))?;
        if self.has_unsavable_edits() {
            return Err(later("your edits are in no file: File > Export library keeps them"));
        }
        self.reload(format!("audio output: {label}"));
        Ok(())
    }

    /// The MIDI rows of the draft that changed, saved: the program opens its
    /// ports again. What could not be saved.
    fn apply_midi_preferences(&mut self, prefs: &Prefs) -> Vec<String> {
        let rows = |row| prefs.rows.contains(&row);
        let settings = [
            (rows(Row::Midi) && prefs.midi.changed(), MIDI_KEY, Value::from(prefs.midi.value())),
            (rows(Row::ClockIn) && prefs.clock_in.changed(), CLOCK_IN_KEY, Value::from(prefs.clock_in.is_on)),
            (rows(Row::MidiOut) && prefs.midi_out.changed(), MIDI_OUT_KEY, Value::from(prefs.midi_out.value())),
            (rows(Row::ClockOut) && prefs.clock_out.changed(), CLOCK_OUT_KEY, Value::from(prefs.clock_out.is_on)),
        ];
        let mut errors = Vec::new();
        for (_, key, value) in settings.into_iter().filter(|(changed, ..)| *changed) {
            if let Err(e) = self.save_setting_value(key, value) {
                errors.push(format!("MIDI setting {key} not saved: {e}"));
                continue;
            }
            self.program.midi_changed = true;
            self.message = "MIDI settings chosen".into();
        }
        errors
    }

    /// Setting `key` of `settings.json` at `value`.
    fn save_setting_value(&self, key: &str, value: Value) -> Result<(), String> {
        let path = self.saving.settings_file.as_ref().ok_or(NO_USER_FOLDER)?;
        store::save_setting(path, key, value).map_err(|e| e.to_string())
    }
}

/// The names `list` gives, as choices (value and label); none when the
/// program offers no list, or when it fails, the failure pushed on `unlisted`.
fn listed(list: Option<NameList>, unlisted: &mut Vec<String>) -> Vec<(String, String)> {
    match list.map(|list| list()) {
        Some(Ok(names)) => names.into_iter().map(|name| (name.clone(), name)).collect(),
        Some(Err(e)) => {
            unlisted.push(e);
            Vec::new()
        }
        None => Vec::new(),
    }
}
