//! What the program lets the user choose (sound devices, MIDI ports, the
//! MIDI clock to follow) and the MIDI input it has open: kept when the
//! session reloads.

use crate::audio_output::DeviceList;

/// What the program lets the user choose, and the MIDI input it has open:
/// kept when the session reloads.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Offers {
    /// Lists the sound devices (`None`: the program offers no choice).
    devices: Option<DeviceList>,
    /// Lists the MIDI inputs (`None`: the program has no MIDI input).
    midi_inputs: Option<DeviceList>,
    /// A MIDI input is open.
    is_midi_open: bool,
    /// Lists the MIDI outputs (`None`: the program has no MIDI output).
    midi_outputs: Option<DeviceList>,
    /// The transport follows the MIDI clock of the input.
    follows_clock: bool,
    /// The machine whose clock is followed plays.
    is_clock_running: bool,
}

impl Offers {
    pub(super) fn devices(&self) -> Option<DeviceList> {
        self.devices
    }

    pub(super) fn midi_inputs(&self) -> Option<DeviceList> {
        self.midi_inputs
    }

    pub(super) fn midi_outputs(&self) -> Option<DeviceList> {
        self.midi_outputs
    }

    pub(super) fn is_midi_open(&self) -> bool {
        self.is_midi_open
    }

    pub(super) fn follows_clock(&self) -> bool {
        self.follows_clock
    }

    pub(super) fn is_clock_running(&self) -> bool {
        self.is_clock_running
    }

    pub(super) fn set_devices(&mut self, devices: DeviceList) {
        self.devices = Some(devices);
    }

    pub(super) fn set_midi_inputs(&mut self, ports: DeviceList) {
        self.midi_inputs = Some(ports);
    }

    pub(super) fn set_midi_outputs(&mut self, ports: DeviceList) {
        self.midi_outputs = Some(ports);
    }

    pub(super) fn set_midi_open(&mut self, open: bool) {
        self.is_midi_open = open;
    }

    /// Follow the clock or not (a clock not followed is not running);
    /// whether that changed.
    pub(super) fn set_follows_clock(&mut self, on: bool) -> bool {
        if std::mem::replace(&mut self.follows_clock, on) == on {
            return false;
        }
        self.is_clock_running &= on;
        true
    }

    pub(super) fn set_clock_running(&mut self, running: bool) {
        self.is_clock_running = running;
    }
}
