//! Hearing one sound outside the transport: a kit sample or a synth preset,
//! at the pitch of a key of the keyboard.

use ordrumbox_core::json::Value;
use ordrumbox_core::steps::semitone_ratio;

use super::Controller;
use crate::pass::{Event, Pass, Sound, SynthStart};
use crate::synth_preset::{SynthNote, synth_patch};

/// A decay that outlasts any sample: it plays whole, at its level.
const NO_DECAY_SECONDS: f32 = 600.0;

/// How long an auditioned synth note is held, in seconds.
const SYNTH_HOLD_SECONDS: f64 = 1.0;
/// The velocity of an auditioned synth note.
const SYNTH_VELOCITY: f64 = 0.8;
/// The tempo the synth's tempo-bound parts (LFO, delay) run at while auditioned.
const SYNTH_BPM: f64 = 120.0;

impl Controller {
    /// Audition sample `index` of the bank as it is:
    /// whole, at its tune and gain trim and `semitones` above its own pitch,
    /// centred, through a neutral strip (the first track's while playing).
    pub fn audition_sample(&mut self, index: usize, semitones: f64) {
        let Some(sample) = self.sources.bank.get(index) else { return };
        let voice = ordrumbox_dsp::VoiceStart {
            sample: index,
            track: 0,
            ratio: semitone_ratio(sample.sample.transpose + semitones),
            peak: sample.sample.gain() as f32,
            // No decay envelope, but for a loop, which only the decay ends.
            decay: if sample.sample.looping {
                (sample.sample.used_decay_ms() / 1000.0) as f32
            } else {
                NO_DECAY_SECONDS
            },
            pan: 0.0,
            delay: 0,
            length: 0.0,
            shape: sample.sample.shape(),
        };
        self.post_preview(single_event_pass(Sound::Sample(voice), Vec::new()));
    }

    /// Audition synth `preset` playing a note `semitones` above C3, centred,
    /// through a neutral strip.
    pub fn audition_synth(&mut self, preset: &Value, semitones: f64) {
        let note = SynthNote { ratio: semitone_ratio(semitones), velocity: SYNTH_VELOCITY, pan: 0.0, bpm: SYNTH_BPM };
        let start = SynthStart { track: 0, patch: 0, length: SYNTH_HOLD_SECONDS, sample: None };
        self.post_preview(single_event_pass(Sound::Synth(start), vec![synth_patch(preset, note)]));
    }
}

/// A one-frame pass that starts `sound` at once on a neutral strip.
fn single_event_pass(sound: Sound, patches: Vec<ordrumbox_dsp::synth::patch::SynthPatch>) -> Pass {
    Pass {
        frames: 1,
        ticks: 1,
        events: vec![Event {
            frame: 0,
            sound,
            mono: false,
            choke_group: None,
            velocity: 1.0,
            note: None,
            note_frames: 0,
            lock: None,
            place: None,
        }],
        strips: vec![ordrumbox_dsp::StripSettings::default()],
        patches,
        ..Pass::default()
    }
}
