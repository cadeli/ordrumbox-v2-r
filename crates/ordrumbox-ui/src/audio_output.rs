//! The sound output the program gives the session: the default device in the
//! app, or none in a test that renders itself. The session renders nothing itself: it drives
//! the [`Controller`] the output was started with and shows its errors.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use ordrumbox_core::Scales;
use ordrumbox_core::json::Value;
use ordrumbox_engine::{AudioSide, Controller, SampleBank, SynthPresets};

/// A running sound output; dropping it stops the sound.
pub trait AudioOutput: std::fmt::Debug + Send {
    /// The name of the device it plays on.
    fn device(&self) -> &str;
    /// Frames per second it plays.
    fn sample_rate(&self) -> u32;
    /// The output error reported since the last call, if any.
    fn take_error(&self) -> Option<String>;
}

/// What starts the output, given what the engine plays from: the output and
/// the controller of its engine, or why there is no sound.
pub type StartedOutput = Result<(Box<dyn AudioOutput>, Controller), String>;

/// Starts the output for a bank, scales and synth presets: at
/// `Session::load`, and again when a factory reset reloads the session.
pub type StartOutput = Box<dyn FnMut(Arc<SampleBank>, Scales, SynthPresets) -> StartedOutput + Send>;

/// Lists the sound devices (or MIDI ports) the program can use, by name, or
/// says why it cannot.
pub type NameList = fn() -> Result<Vec<String>, String>;

/// The `settings.json` key of the output device chosen (a name; absent: the system's default).
pub const DEVICE_KEY: &str = "audioDevice";

/// The output device chosen in Edit > Preferences, by name, in the settings
/// file at `settings_file`; `None`: the system's default, as for a value that
/// is no name ([`device_issue`] tells it). The program reads it each time it
/// starts the sound.
pub fn chosen_device(settings_file: Option<&Path>) -> Result<Option<String>, String> {
    let Some(path) = settings_file else { return Ok(None) };
    let value = ordrumbox_system::store::load_setting(path, DEVICE_KEY)?;
    Ok(value.and_then(|v| v.as_str().map(str::to_owned)).filter(|name| !name.is_empty()))
}

/// What is wrong with the output device `value` of the settings, if it is no name.
pub(crate) fn device_issue(value: &Value) -> Option<String> {
    value.as_str().is_none().then(|| {
        format!("settings.json: {DEVICE_KEY}: {} is not a device name, the system's default used", value.to_json())
    })
}

/// An output with no device: whoever takes the [`AudioSide`] renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandedOutput {
    pub sample_rate: u32,
}

impl AudioOutput for HandedOutput {
    fn device(&self) -> &str {
        "none"
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn take_error(&self) -> Option<String> {
        None
    }
}

/// A [`StartOutput`] at `sample_rate` with no device (a test, a tool):
/// each start builds the engine's controller for the session and sends its
/// [`AudioSide`] on the channel returned, for the one that renders to take.
pub fn handed_output(sample_rate: u32) -> (StartOutput, Receiver<AudioSide>) {
    let (sender, receiver) = mpsc::channel();
    let start: StartOutput = Box::new(move |bank, scales, synths| {
        // A rate in Hz (under 2^24) is exact in `f32`.
        let (controller, audio) = Controller::new(sample_rate as f32, bank, scales, synths);
        sender.send(audio).map_err(|_| "no one takes the audio side any more".to_owned())?;
        Ok((Box::new(HandedOutput { sample_rate }) as Box<dyn AudioOutput>, controller))
    });
    (start, receiver)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handed_output_hands_over_the_audio_side() {
        let (mut start, sides) = handed_output(48_000);
        let (output, _controller) =
            start(Arc::new(SampleBank::default()), Scales::default(), SynthPresets::default()).unwrap();
        assert_eq!((output.device(), output.sample_rate(), output.take_error()), ("none", 48_000, None));
        assert!(sides.try_recv().is_ok());
        drop(sides);
        assert!(start(Arc::new(SampleBank::default()), Scales::default(), SynthPresets::default()).is_err());
    }
}
