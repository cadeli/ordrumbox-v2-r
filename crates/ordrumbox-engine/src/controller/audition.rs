//! Hearing one sound outside the transport: a kit sample or a synth preset,
//! at the pitch of a key of the keyboard.

use std::sync::Arc;

use ordrumbox_core::json::Value;
use ordrumbox_core::midi_keys::semitone_ratio;
use ordrumbox_dsp::synth::patch::SynthPatch;
use ordrumbox_dsp::{StripSettings, VoiceStart};

use ordrumbox_core::{Library, Note};

use super::link::{lock, release};
use super::{Controller, TriedSample};
use crate::pass::{Event, Pass, Sound, SynthStart, build_preview};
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
        let start = sample.sample.voice_start(index, semitone_ratio(semitones), 1.0, 0.0);
        // No decay envelope, but for a loop, which only the decay ends.
        let voice = if sample.sample.looping { start } else { VoiceStart { decay_seconds: NO_DECAY_SECONDS, ..start } };
        self.post_preview(single_event_pass(Sound::Sample(voice), Vec::new()));
    }

    /// The sample tried on a track until the next call, `None` for none: the
    /// pass playing is rebuilt with it, and [`Self::preview`] plays it.
    pub fn try_sample(&mut self, library: &Library, tried: Option<TriedSample>) {
        if self.tried != tried {
            self.tried = tried;
            self.refresh(library);
        }
    }

    /// Audition synth `preset` playing a note `semitones` above C3, centred,
    /// through a neutral strip.
    pub fn audition_synth(&mut self, preset: &Value, semitones: f64) {
        let note = SynthNote { ratio: semitone_ratio(semitones), velocity: SYNTH_VELOCITY, pan: 0.0, bpm: SYNTH_BPM };
        let start = SynthStart { track: 0, patch: 0, length_seconds: SYNTH_HOLD_SECONDS, sample: None };
        self.post_preview(single_event_pass(Sound::Synth(start), vec![synth_patch(preset, note)]));
    }

    /// Audition track `t` of pattern `p`: `note` (an index in
    /// its notes) or a default note, through the track's strip.
    pub fn preview(&mut self, library: &Library, p: usize, t: usize, note: Option<usize>) {
        let note = note.and_then(|n| library.patterns.get(p)?.tracks.get(t)?.notes.get(n)).cloned();
        self.preview_notes(library, p, t, note.as_slice());
    }

    /// Audition `notes` together (else a default note) on track `t` of
    /// pattern `p`, whether the track has them or not (a piano roll key, a chord).
    pub fn preview_notes(&mut self, library: &Library, p: usize, t: usize, notes: &[Note]) {
        let Some(pattern) = library.patterns.get(p) else { return };
        let sounds = self.sounds(library, p);
        let context = self.sources.context(&sounds, 0);
        let pass = build_preview(pattern, t, notes, context, self.bpm_of(library, self.mode));
        if !pass.events.is_empty() {
            self.post_preview(pass);
        }
    }

    /// Post `pass` to sound at once, kept here until the engine is done with it.
    fn post_preview(&mut self, pass: Pass) {
        let pass = Arc::new(pass);
        release(&mut self.previews);
        self.previews.push_back(pass.clone());
        lock(&self.link.inbox).preview = Some(pass);
    }
}

/// A one-frame pass that starts `sound` at once on a neutral strip.
fn single_event_pass(sound: Sound, patches: Vec<SynthPatch>) -> Pass {
    Pass {
        frames: 1,
        ticks: 1,
        events: vec![Event {
            frame: 0,
            sound,
            note_pan: 0.0,
            mono: false,
            choke_group: None,
            velocity: 1.0,
            note: None,
            note_frames: 0,
            lock: None,
            place: None,
            is_key_only: false,
        }],
        strips: vec![StripSettings::default()],
        patches,
        ..Pass::default()
    }
}
