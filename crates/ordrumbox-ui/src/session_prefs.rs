//! Edit > Preferences: one modal that gathers what the user chooses: the
//! sound output, the MIDI ports, the colour scheme, the text size and the toasts.
//! The choices are kept in a draft; OK applies them, Esc leaves them all (the
//! colour scheme is shown as it is chosen, and put back). The
//! sound output and the MIDI input are settings (`audioDevice`, `midiInput`):
//! a new sound output starts the sound again, which reloads the session as
//! File > Change user data folder does; a new MIDI input is opened by the program.

use std::path::Path;

use ordrumbox_core::json::Value;

use super::Session;
use super::session_form::{FormState, SettingsDraft};
use super::session_labels::settings_help;
use super::session_offers::Offers;
use super::session_overlay::Overlay;
use super::session_user_data::NO_USER_FOLDER;
use crate::audio_output::{DEVICE_KEY, NameList, device_issue};
use crate::midi_settings::{CLOCK_IN_KEY, CLOCK_OUT_KEY, MIDI_KEY, MIDI_OUT_KEY, MidiPort, MidiSettings};
use crate::text_size::TextSize;
use crate::theme;
use crate::view::Modal;
use ordrumbox_system::store;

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
    ColorScheme,
    TextSize,
    Toasts,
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

    /// The labels of the options.
    fn labels(&self) -> Vec<String> {
        self.options.iter().map(|(_, label)| label.clone()).collect()
    }

    fn choose(&mut self, option: usize) {
        self.at = option.min(self.options.len().saturating_sub(1));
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

    fn changed(self) -> bool {
        self.is_on != self.was_on
    }
}

/// The modal's draft.
#[derive(Debug, Clone)]
pub(super) struct Prefs {
    rows: Vec<Row>,
    state: FormState,
    audio: Choice,
    midi: Choice,
    midi_out: Choice,
    clock_in: Toggle,
    clock_out: Toggle,
    toasts: bool,
    text_size: TextSize,
    /// The number of the colour scheme chosen, and of the one in use when it opened.
    color_scheme: usize,
    color_scheme_before: usize,
}

impl Prefs {
    /// The colour scheme to come back to when the modal is left.
    pub(super) const fn color_scheme_before(&self) -> usize {
        self.color_scheme_before
    }
}

impl SettingsDraft for Prefs {
    /// The modal: a row of each setting, then Cancel and OK.
    fn modal(&self) -> Modal {
        let sizes: Vec<String> = TextSize::ALL.iter().map(|size| size.label().to_owned()).collect();
        let size_at = self.text_size.index();
        let schemes: Vec<String> = theme::SCHEMES.iter().map(|scheme| scheme.name.to_owned()).collect();
        let scheme_at = theme::SCHEMES.iter().position(|scheme| scheme.number == self.color_scheme).unwrap_or(0);
        let modal = self.rows.iter().fold(Modal::new(TITLE), |modal, row| match row {
            Row::Audio => modal.choice("Audio output", self.audio.labels(), self.audio.at),
            Row::Midi => modal.choice("MIDI input", self.midi.labels(), self.midi.at),
            Row::ClockIn => modal.toggle("Follow MIDI clock", self.clock_in.is_on),
            Row::MidiOut => modal.choice("MIDI output", self.midi_out.labels(), self.midi_out.at),
            Row::ClockOut => modal.toggle("Send MIDI clock", self.clock_out.is_on),
            Row::ColorScheme => modal.choice("Colour scheme", schemes.clone(), scheme_at),
            Row::Toasts => modal.toggle("Toasts", self.toasts),
            Row::TextSize => modal.choice("Text size", sizes.clone(), size_at),
        });
        modal.button("Cancel", false).button("OK", true).help(settings_help("OK")).focus(self.state.row())
    }

    fn state(&self) -> FormState {
        self.state
    }

    fn state_mut(&mut self) -> &mut FormState {
        &mut self.state
    }

    fn choose(&mut self, setting: usize, option: usize) {
        let Some(row) = self.rows.get(setting) else { return };
        let is_on = option > 0;
        match row {
            Row::Audio => self.audio.choose(option),
            Row::Midi => self.midi.choose(option),
            Row::ClockIn => self.clock_in.is_on = is_on,
            Row::MidiOut => self.midi_out.choose(option),
            Row::ClockOut => self.clock_out.is_on = is_on,
            Row::ColorScheme => {
                if let Some(scheme) = theme::SCHEMES.get(option) {
                    self.color_scheme = scheme.number;
                }
            }
            Row::TextSize => {
                if let Some(size) = TextSize::ALL.get(option) {
                    self.text_size = *size;
                }
            }
            Row::Toasts => self.toasts = is_on,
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
        rows.extend([Row::ColorScheme, Row::TextSize, Row::Toasts]);
        self.chrome.overlay = Some(Overlay::Preferences(Prefs {
            rows,
            state: FormState::default(),
            audio: chosen.audio,
            midi: chosen.midi,
            midi_out: chosen.midi_out,
            clock_in: Toggle::new(chosen.clock_in),
            clock_out: Toggle::new(chosen.clock_out),
            toasts: !self.flash.is_hidden,
            text_size: self.text_size(),
            color_scheme: self.chrome.color_scheme,
            color_scheme_before: self.chrome.color_scheme,
        }));
        if !unlisted.is_empty() {
            self.message = format!("preferences: {}", unlisted.join("; "));
        }
    }

    /// The colour scheme chosen in the preferences, if they are open, shown at once.
    pub(super) fn preview_preferences(&mut self) {
        if let Some(Overlay::Preferences(prefs)) = &self.chrome.overlay {
            self.show_color_scheme(prefs.color_scheme);
        }
    }

    /// OK: the draft applied. The sound output last: it reloads the session.
    pub(super) fn apply_preferences(&mut self) {
        let Some(Overlay::Preferences(prefs)) = self.chrome.overlay.take() else { return };
        self.message = "preferences kept".into();
        let mut errors = Vec::new();
        if prefs.toasts == self.flash.is_hidden {
            errors.extend(self.show_toasts(prefs.toasts).err());
        }
        if prefs.text_size != self.text_size() {
            errors.extend(self.set_text_size(prefs.text_size).err());
        }
        if prefs.color_scheme != prefs.color_scheme_before {
            errors.extend(self.save_color_scheme().err());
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

    /// The MIDI rows of the draft that changed, saved: the program opens the
    /// ports not open yet. What could not be saved.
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
            self.message = "MIDI settings chosen".into();
        }
        // Changed or not: a port that failed to open is tried again.
        self.program.midi_changed |= rows(Row::Midi) || rows(Row::MidiOut);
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
