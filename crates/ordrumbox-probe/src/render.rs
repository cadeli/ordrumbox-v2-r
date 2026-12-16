//! One note of a synth preset, rendered by the voice the app plays it with.

use ordrumbox_core::json::Value;
use ordrumbox_core::note::DEFAULT_VELOCITY;
use ordrumbox_core::num::power_to_db;
use ordrumbox_core::song::DEFAULT_BPM;
use ordrumbox_dsp::{SampleBuffer, SynthVoice};
use ordrumbox_engine::engine::QUANTUM;
use ordrumbox_engine::synth_preset::{SynthNote, note_seconds, synth_patch};

/// Longest tail after the release, seconds; every preset ends well before it.
const MAX_TAIL_SECONDS: f64 = 10.0;
/// Clock position of the second note of [`repeat_difference_db`]: a time that
/// falls on no simple cycle of an LFO.
const REPEAT_START_FRAME: u64 = 65_761;
/// The serial number of the first note, then of the second: the engine
/// numbers its notes from 1, and each serial seeds a note's own noise.
const FIRST_NOTE_SERIAL: u64 = 1;
const SECOND_NOTE_SERIAL: u64 = 2;

/// The note to render and the context the app would play it in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteSettings {
    /// Pitch ratio (1 = C3).
    pub ratio: f64,
    pub velocity: f64,
    pub pan: f64,
    pub bpm: f64,
    pub steps_per_beat: i32,
    /// Seconds before the release; `None` is what the app plays, one step.
    pub gate_seconds: Option<f64>,
    pub sample_rate: u32,
}

impl Default for NoteSettings {
    fn default() -> Self {
        Self {
            ratio: 1.0,
            velocity: DEFAULT_VELOCITY,
            pan: 0.0,
            bpm: DEFAULT_BPM,
            steps_per_beat: 4,
            gate_seconds: None,
            sample_rate: 48_000,
        }
    }
}

impl NoteSettings {
    /// Seconds the note is held.
    #[must_use]
    pub fn gate(&self) -> f64 {
        self.gate_seconds.unwrap_or_else(|| note_seconds(self.bpm, self.steps_per_beat))
    }
}

/// Render the note numbered `serial` from its start to the end of its
/// release, the voice's clock at `start_frame`.
fn render_from(preset: &Value, settings: &NoteSettings, start_frame: u64, serial: u64) -> Result<SampleBuffer, String> {
    let note = SynthNote { ratio: settings.ratio, velocity: settings.velocity, pan: settings.pan, bpm: settings.bpm };
    let rate = f64::from(settings.sample_rate);
    let start = start_frame as f64 / rate;
    let mut voice = SynthVoice::default();
    voice.start(&synth_patch(preset, note), 0, start, serial);
    voice.release_at(start + settings.gate());

    let max_frames = ((settings.gate() + MAX_TAIL_SECONDS) * rate) as usize;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    while voice.is_active() {
        if left.len() >= max_frames {
            return Err(format!("the note still plays {MAX_TAIL_SECONDS} s after its release"));
        }
        let done = left.len();
        left.resize(done + QUANTUM, 0.0);
        right.resize(done + QUANTUM, 0.0);
        voice.render(
            settings.sample_rate as f32,
            start_frame + done as u64,
            &[],
            &mut left[done..],
            &mut right[done..],
        );
    }
    Ok(SampleBuffer::from_channels(left, Some(right), settings.sample_rate))
}

/// The note of `preset` for `settings`.
pub fn render_note(preset: &Value, settings: &NoteSettings) -> Result<SampleBuffer, String> {
    render_from(preset, settings, 0, FIRST_NOTE_SERIAL)
}

/// How a second, later note compares with the first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Repeat {
    /// The same to the last bit (the same noise and the same LFO position on every hit).
    Identical,
    /// Their difference, dB relative to the first note.
    Differs(f64),
    /// The first note is silent and the second is not: no ratio in dB.
    FirstSilent,
}

/// How far a second, later note differs from `first`, on both channels (a
/// preset spread by unison or pan may differ on one only).
pub fn repeat_difference_db(preset: &Value, settings: &NoteSettings, first: &SampleBuffer) -> Result<Repeat, String> {
    let second = render_from(preset, settings, REPEAT_START_FRAME, SECOND_NOTE_SERIAL)?;
    let (left_difference, left_energy) = difference_energy(first.left(), second.left());
    let (right_difference, right_energy) = match (first.right(), second.right()) {
        (Some(a), Some(b)) => difference_energy(a, b),
        _ => (0.0, 0.0),
    };
    let (difference, energy) = (left_difference + right_difference, left_energy + right_energy);
    Ok(if difference == 0.0 {
        Repeat::Identical
    } else if energy == 0.0 {
        Repeat::FirstSilent
    } else {
        Repeat::Differs(power_to_db(difference / energy))
    })
}

/// The energy of the difference of `a` and `b`, and the energy of `a`, over
/// their common length.
fn difference_energy(a: &[f32], b: &[f32]) -> (f64, f64) {
    a.iter().zip(b).fold((0.0, 0.0), |(difference, energy), (&a, &b)| {
        let (a, b) = (f64::from(a), f64::from(b));
        (difference + (a - b) * (a - b), energy + a * a)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_first_note_is_not_identical_and_the_right_channel_counts() {
        let (difference, energy) = difference_energy(&[0.0, 0.0], &[0.5, 0.0]);
        assert!(difference > 0.0 && energy == 0.0);
        assert_eq!(difference_energy(&[0.5, 0.5], &[0.5, 0.5]), (0.0, 0.5));
        assert_eq!(difference_energy(&[1.0], &[0.0, 1.0]), (1.0, 1.0), "over the common length");
    }
}
