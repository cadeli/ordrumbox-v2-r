//! The MIDI settings of `settings.json`, chosen in Edit > Preferences: the
//! input and the output port, the clock sent and the clock followed. The
//! program reads them, together, each time it opens its ports.

use ordrumbox_core::json;
use ordrumbox_system::store;
use std::path::Path;

/// The `settings.json` key of the MIDI input chosen: absent or empty, the
/// first port there is; `"off"`, none; else the name of a port.
pub const MIDI_KEY: &str = "midiInput";
/// The key of the MIDI output chosen: absent or `"off"`, none; else the name
/// of a port. Empty is refused (an issue, none): the output is never opened on
/// a port the user did not name.
pub const MIDI_OUT_KEY: &str = "midiOutput";
/// The key of the clock sent through the MIDI output (`true`; absent: not sent).
pub const CLOCK_OUT_KEY: &str = "midiClockOut";
/// The key of the clock followed from the MIDI input (`true`; absent: not followed).
pub const CLOCK_IN_KEY: &str = "midiClockIn";

/// The value of [`MIDI_KEY`] and [`MIDI_OUT_KEY`] that turns the MIDI input or output off.
pub const MIDI_OFF: &str = "off";

/// Which MIDI port the program opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiPort {
    /// The first port there is, which a controller plugged in later takes over.
    First,
    Off,
    Named(String),
}

impl MidiPort {
    /// The setting's text.
    pub fn setting(&self) -> &str {
        match self {
            Self::First => "",
            Self::Off => MIDI_OFF,
            Self::Named(name) => name,
        }
    }

    fn from_setting(text: &str) -> Self {
        match text {
            "" => Self::First,
            MIDI_OFF => Self::Off,
            name => Self::Named(name.to_owned()),
        }
    }
}

/// The MIDI settings chosen in Edit > Preferences, read together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiSettings {
    pub input: MidiPort,
    pub output: MidiPort,
    /// The transport follows the MIDI clock of the input.
    pub clock_in: bool,
    /// The MIDI clock is sent through the output.
    pub clock_out: bool,
}

impl MidiSettings {
    /// No port opened, no clock: what a settings file that cannot be read gives.
    pub const OFF: Self = Self { input: MidiPort::Off, output: MidiPort::Off, clock_in: false, clock_out: false };

    /// The MIDI settings of the settings file at `settings_file` (`None`:
    /// none, the defaults), read once, and what is wrong in them: a value of
    /// the wrong type takes its default. A file that cannot be read is an error.
    pub fn load(settings_file: Option<&Path>) -> Result<(Self, Vec<String>), String> {
        let settings = match settings_file {
            Some(path) => store::load_settings(path)?,
            None => json::Object::new(),
        };
        Ok(Self::from_settings(&settings))
    }

    fn from_settings(settings: &json::Object) -> (Self, Vec<String>) {
        let mut issues = Vec::new();
        let chosen = Self {
            input: port(settings, MIDI_KEY, MidiPort::First, &mut issues),
            output: output_port(settings, &mut issues),
            clock_in: flag(settings, CLOCK_IN_KEY, &mut issues),
            clock_out: flag(settings, CLOCK_OUT_KEY, &mut issues),
        };
        (chosen, issues)
    }
}

/// The port of setting `key`; `absent` when there is none, or when it is not
/// a text (an issue).
fn port(settings: &json::Object, key: &str, absent: MidiPort, issues: &mut Vec<String>) -> MidiPort {
    let Some(value) = settings.get(key) else { return absent };
    match value.as_str() {
        Some(text) => MidiPort::from_setting(text),
        None => {
            issues.push(format!("settings.json: {key}: {} is not a port name, not used", value.to_json()));
            absent
        }
    }
}

/// The port of [`MIDI_OUT_KEY`]: as [`port`], but the first port there is
/// is not a choice of the output (an issue, none).
fn output_port(settings: &json::Object, issues: &mut Vec<String>) -> MidiPort {
    match port(settings, MIDI_OUT_KEY, MidiPort::Off, issues) {
        MidiPort::First => {
            issues.push(format!("settings.json: {MIDI_OUT_KEY}: \"\" names no port, off used"));
            MidiPort::Off
        }
        chosen => chosen,
    }
}

/// Setting `key`, false when there is none, or when it is not `true` or `false` (an issue).
fn flag(settings: &json::Object, key: &str, issues: &mut Vec<String>) -> bool {
    let Some(value) = settings.get(key) else { return false };
    value.as_bool().unwrap_or_else(|| {
        issues.push(format!("settings.json: {key}: {} is not true or false, false used", value.to_json()));
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_are_read_together_and_a_wrong_type_is_an_issue() {
        let settings = json::parse(r#"{"midiInput":"off","midiOutput":"Synth","midiClockIn":true}"#).unwrap();
        let (chosen, issues) = MidiSettings::from_settings(settings.as_object().unwrap());
        assert_eq!(
            chosen,
            MidiSettings {
                input: MidiPort::Off,
                output: MidiPort::Named("Synth".into()),
                clock_in: true,
                clock_out: false
            }
        );
        assert!(issues.is_empty(), "{issues:?}");

        let settings = json::parse(r#"{"midiInput":3,"midiClockOut":"yes"}"#).unwrap();
        let (chosen, issues) = MidiSettings::from_settings(settings.as_object().unwrap());
        assert_eq!(chosen.input, MidiPort::First, "the default");
        assert!(!chosen.clock_out);
        assert_eq!(issues.len(), 2, "{issues:?}");
        assert!(issues[0].contains("midiInput") && issues[1].contains("midiClockOut"), "{issues:?}");
    }

    #[test]
    fn an_empty_output_is_refused_not_the_first_port() {
        let settings = json::parse(r#"{"midiInput":"","midiOutput":""}"#).unwrap();
        let (chosen, issues) = MidiSettings::from_settings(settings.as_object().unwrap());
        assert_eq!(chosen.input, MidiPort::First);
        assert_eq!(chosen.output, MidiPort::Off);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(issues[0].contains("midiOutput"), "{issues:?}");
    }
}
