//! One pass of a pattern, ready for the audio thread: every note as a voice
//! start at an exact frame, the strip settings of the tracks and their LFO
//! values tick by tick.
//!
//! Built on the UI side (it allocates); the audio thread only reads it.

use ordrumbox_core::midi_keys::{C3_KEY, semitone_ratio};
use ordrumbox_core::num::ms_to_seconds;
use ordrumbox_core::pattern_engine::pattern_pass_ticks;
use ordrumbox_core::song::SECONDS_PER_MINUTE;
use ordrumbox_core::steps::{MEASURE_TICKS, TICK};
use ordrumbox_core::{Hit, Note, Pattern, Rng, Scales, Track, expand_hits, lfo};
use ordrumbox_dsp::{StripSettings, SynthPatch, VoiceStart};

use crate::assign::TrackSound;
use crate::kit::SampleBank;
use crate::kit::edit::DECAY_RANGE;
use crate::midi::{MidiNote, Target, track_targets};
use crate::strip_settings::{StripLfo, StripLock, strip_lfo, strip_settings};
use crate::synth_preset::{SynthNote, SynthPresets, note_seconds, synth_patch};

mod keymap;
mod perform;
mod song;
mod song_strips;
mod strip_levels;

use keymap::keys_a_heard_strip;
pub use keymap::{KeyMap, build_keymap, key_strips};
pub use song::{HitsCache, SongContext, build_song_pass, build_song_pass_at, song_strips};

/// A synth note to start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthStart {
    pub track: usize,
    /// Index in [`Pass::patches`].
    pub patch: usize,
    /// Seconds until the note is released.
    pub length_seconds: f64,
    /// The sample of the bank the random wave of the oscillators reads.
    pub sample: Option<usize>,
}

/// What an event starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sound {
    Sample(VoiceStart),
    Synth(SynthStart),
}

impl Sound {
    /// The track (the strip) the sound plays on.
    #[must_use]
    pub fn track(&self) -> usize {
        match self {
            Self::Sample(v) => v.track,
            Self::Synth(s) => s.track,
        }
    }
}

/// A voice to start at `frame` (from the pass start).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    pub frame: u64,
    pub sound: Sound,
    /// The note's own share of the pan `sound` has, the track's left out:
    /// all a voice is panned by when its track is placed for headphones.
    pub note_pan: f32,
    /// The track plays one note at a time: starting this one releases the others.
    pub mono: bool,
    /// The track's choke group: starting this note releases the sound of every track of it.
    pub choke_group: Option<u8>,
    /// The note's velocity (0–1), for the MIDI note sent with it.
    pub velocity: f32,
    /// The MIDI note sent with it, if any ([`crate::midi`]).
    pub note: Option<MidiNote>,
    /// How long that MIDI note lasts, in frames: the note's length.
    pub note_frames: u64,
    /// What the note locks on its track's strip, if the track has locks.
    pub lock: Option<StripLock>,
    /// Where its note sits on the grid of its pattern; `None` for a sound no
    /// note of a pattern plays (metronome, audition, a MIDI key).
    pub place: Option<GridPlace>,
    /// A solo silences its track: it plays, not heard, as the sidechain key
    /// of a track that is.
    pub is_key_only: bool,
}

impl Event {
    /// `sound` at `frame`, at full velocity, sent to no MIDI port, locking
    /// nothing, in no choke group: a sound no note of a pattern plays
    /// (metronome, audition).
    #[must_use]
    pub const fn plain(frame: u64, sound: Sound) -> Self {
        Self {
            frame,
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
        }
    }

    /// The same, played as a sidechain key alone: no MIDI note goes out, and
    /// it cuts no other track.
    fn only_as_key(self) -> Self {
        Self { is_key_only: true, note: None, choke_group: None, ..self }
    }
}

/// Where a note sits on the grid of its pattern: Perform's moves pick notes
/// by it, not by when they sound (shift and groove move that).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridPlace {
    /// The tick of its step in the pattern, before shift and groove.
    pub tick: u32,
    /// The written note itself, not one of its repeats, nor a note the
    /// variation or a move added.
    pub is_written: bool,
}

impl GridPlace {
    /// The place of `hit` on the grid.
    #[must_use]
    pub fn of(hit: &Hit) -> Self {
        Self { tick: hit.grid_tick, is_written: hit.source.is_some() && !hit.is_repeat }
    }
}

/// One pass of a pattern or of a song's measure, built for the audio
/// thread: its length, its notes as voice starts, its strips and their LFOs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pass {
    /// Pass index since play started (selects the notes by `cycle`/`cycle_offset`).
    pub number: u64,
    /// Which build it is, counted by the controller from 1: a pass built
    /// again keeps its number (0: built outside playback).
    pub build: u64,
    /// Transport tick of the first tick (LFOs run on the transport tick).
    pub first_tick: u64,
    /// The tick of a followed transport it starts at (a MIDI clock's, counted
    /// from its Start), which goes on counting through the rounds of a loop.
    pub transport_tick: u64,
    /// Length in frames.
    pub frames: u64,
    /// Length in ticks (a beat is [`TICK`]).
    pub ticks: u32,
    /// The tick of its pattern, or of its song's measure, the pass starts at:
    /// past 0 when a loop or a seek cuts that start off.
    pub offset_ticks: u32,
    /// Sorted by frame.
    pub events: Vec<Event>,
    /// Strip parameters, by track index (a silent track has volume 0).
    pub strips: Vec<StripSettings>,
    /// The strip, by track index, whose sound is each strip's sidechain key
    /// (see [`key_strips`]); a strip past the end has none.
    pub keys: Vec<Option<usize>>,
    /// Strip LFOs of the tracks that have some.
    pub lfos: Vec<StripLfo>,
    /// Synth patches the events refer to.
    pub patches: Vec<SynthPatch>,
}

impl Pass {
    /// The frame tick `tick` of the pass starts at (0 in a pass of no tick).
    #[must_use]
    pub(crate) fn frame_of_tick(&self, tick: impl Into<u64>) -> u64 {
        if self.ticks == 0 {
            return 0;
        }
        let frame = u128::from(tick.into()) * u128::from(self.frames) / u128::from(self.ticks);
        u64::try_from(frame).unwrap_or(u64::MAX)
    }

    /// Tick playing at `frame`.
    #[inline]
    #[must_use]
    pub fn tick_at(&self, frame: u64) -> usize {
        usize::try_from(self.tick_in(frame, self.frames)).unwrap_or(usize::MAX)
    }

    /// Tick playing at `frame` of the pass played `frames` long (0 when it is empty).
    #[must_use]
    pub fn tick_in(&self, frame: u64, frames: u64) -> u64 {
        match u128::from(frames) {
            0 => 0,
            frames => u64::try_from(u128::from(frame) * u128::from(self.ticks) / frames).unwrap_or(u64::MAX),
        }
    }

    /// The tick of its pattern (or of its song's measure) that plays at
    /// `frame` of the pass played `frames` long, with its fraction.
    #[must_use]
    pub fn place_in(&self, frame: u64, frames: u64) -> f64 {
        f64::from(self.offset_ticks) + frame as f64 * f64::from(self.ticks) / frames.max(1) as f64
    }

    /// The frame this pass, a rebuild of `old`, goes on from when `old` was
    /// at `frame`: the same place of the pattern, whatever the tempo, the
    /// length or the loop became. A place this pass does not play is folded
    /// into it, so the beat is kept.
    pub(crate) fn frame_going_on(&self, old: &Self, frame: u64) -> u64 {
        if self.ticks == 0 || old.ticks == 0 {
            return frame;
        }
        let shift = i64::from(old.offset_ticks) - i64::from(self.offset_ticks);
        let per_tick = self.frames as f64 / f64::from(self.ticks);
        let old_per_tick = old.frames as f64 / f64::from(old.ticks);
        // A pass's length is rounded to a frame: less than one apart is the same tempo.
        let is_same_tempo = ((per_tick - old_per_tick) * f64::from(old.ticks.max(self.ticks))).abs() < 1.5;
        if shift == 0 && is_same_tempo && frame < self.frames.max(1) {
            return frame;
        }
        let tick =
            (frame as f64 / old_per_tick.max(f64::MIN_POSITIVE) + shift as f64).rem_euclid(f64::from(self.ticks));
        ((tick * per_tick).round() as u64).min(self.frames)
    }
}

/// What a pass is built from.
#[derive(Debug, Clone, Copy)]
pub struct PassContext<'a> {
    pub bank: &'a SampleBank,
    /// What each track plays (see [`crate::assign`]).
    pub sounds: &'a [TrackSound],
    pub scales: &'a Scales,
    pub synths: &'a SynthPresets,
    pub sample_rate: f64,
    /// Transport tick the pass starts at.
    pub first_tick: u64,
}

/// How late a note plays, in ticks, at its groove's `own_beats` (its track's
/// or its pattern's, at its amount or a song lane's).
fn groove_ticks(own_beats: f64) -> f64 {
    own_beats * f64::from(TICK)
}

/// Frames in one tick at `bpm`.
#[must_use]
pub fn frames_per_tick(bpm: f64, sample_rate: f64) -> f64 {
    sample_rate * SECONDS_PER_MINUTE / (bpm * f64::from(TICK))
}

/// Frames of a pass `ticks` long at `per_tick` frames per tick: rounded,
/// at least one.
#[must_use]
pub(crate) fn pass_frames(ticks: u32, per_tick: f64) -> u64 {
    // Positive and far below `u64::MAX`: the cast is exact.
    (f64::from(ticks) * per_tick).round().max(1.0) as u64
}

/// Frames the MIDI note of `note` of `track` lasts at `per_tick` frames per
/// tick: the steps it is held, at least one frame.
fn note_frames(note: &Hit, track: &Track, per_tick: f64) -> u64 {
    let step_ticks = f64::from(TICK) / f64::from(track.steps_per_beat());
    (note.length_steps * step_ticks * per_tick).round().max(1.0) as u64
}

/// What `hit` locks on its strip: the locks of its written note (a repeat or
/// an arpeggio note has its source's), none for a note the variation layer
/// added. `None` for a track without locks, which keeps its strip as set.
fn hit_lock(hit: &Hit, track: &Track) -> Option<StripLock> {
    track.has_locks().then(|| hit.source.and_then(|n| track.notes.get(n)).map(StripLock::of).unwrap_or_default())
}

/// The key of a track's pitch 0 with `assigned`: its sample's root note, else C3.
fn root_key(assigned: Option<&TrackSound>, bank: &SampleBank) -> f64 {
    match assigned {
        Some(TrackSound::Sample(sample)) => bank.get(*sample).and_then(|s| s.sample.root_midi).unwrap_or(C3_KEY),
        _ => C3_KEY,
    }
}

/// The semitones the track's transpose LFO adds at transport tick `lfo_tick`: 0 without one.
fn lfo_semitones(track: &Track, lfo_tick: u64) -> f64 {
    track.transpose_lfo.as_ref().map_or(0.0, |l| lfo::value(l, lfo_tick as f64))
}

/// The MIDI note `note` of `track` sends to `target`: its pitch with the
/// track's transpose and the `lfo_semitones` of its pitch LFO.
fn midi_note(target: Option<Target>, note: &Hit, track: &Track, lfo_semitones: f64) -> Option<MidiNote> {
    Some(target?.note(note.pitch + track.transpose + lfo_semitones))
}

/// The frame of a note at pass tick `tick`, late by `groove_ticks`: a note
/// swung past the end still plays, on the last of the pass's `frames`.
fn note_frame(tick: u32, groove_ticks: f64, per_tick: f64, frames: u64) -> u64 {
    (((f64::from(tick) + groove_ticks) * per_tick).round() as u64).min(frames - 1)
}

/// The share a note's `pan` has in its voice's, half of it ([`Hit::playback_pan`]).
fn note_pan(pan: f64) -> f32 {
    (pan / 2.0) as f32
}

/// The event that plays `sound` for `note` on `frame`, with its MIDI note.
fn event_for(frame: u64, sound: Sound, note: &Hit, track: &Track, midi: Option<MidiNote>, per_tick: f64) -> Event {
    Event {
        frame,
        sound,
        note_pan: note_pan(note.pan),
        mono: track.mono,
        choke_group: track.choke(),
        velocity: note.velocity as f32,
        note: midi,
        note_frames: note_frames(note, track, per_tick),
        lock: hit_lock(note, track),
        place: Some(GridPlace::of(note)),
        is_key_only: false,
    }
}

/// The strip settings of each track of `pattern` at tempo `bpm`, a silent
/// track's at volume 0.
fn heard_strips(pattern: &Pattern, bpm: f64) -> Vec<StripSettings> {
    pattern
        .tracks
        .iter()
        .enumerate()
        .map(|(t, track)| {
            let mut settings = strip_settings(track, bpm);
            if pattern.is_track_silent(t) {
                settings.volume = 0.0;
            }
            settings
        })
        .collect()
}

/// The LFOs that move the strips over a pass of `ticks` from `first_tick`:
/// those of a silent track without its volume's.
fn heard_lfos(pattern: &Pattern, first_tick: u64, ticks: u32) -> Vec<StripLfo> {
    let tracks = pattern.tracks.iter().enumerate();
    tracks
        .filter_map(|(t, track)| {
            let lfo = strip_lfo(t, track, first_tick, ticks)?;
            if pattern.is_track_silent(t) { lfo.silenced() } else { Some(lfo) }
        })
        .collect()
}

/// Ticks in one song pass: a measure of four beats.
pub const SONG_PASS_TICKS: u32 = MEASURE_TICKS;

/// Build pass `number` of `pattern` at tempo `bpm` (the library's, or a
/// followed clock's). Notes of muted tracks are left out, and those of
/// tracks another track's solo silences, but for the sidechain key of a track heard.
#[must_use]
pub fn build_pass(pattern: &Pattern, number: u64, rng: &mut Rng, context: PassContext<'_>, bpm: f64) -> Pass {
    let per_tick = frames_per_tick(bpm, context.sample_rate);
    let ticks = pattern_pass_ticks(pattern);
    let frames = pass_frames(ticks, per_tick);
    let pass_index = u32::try_from(number).unwrap_or(u32::MAX);
    let flat = expand_hits(pattern, pass_index, rng, context.scales);
    let targets = track_targets(
        pattern
            .tracks
            .iter()
            .enumerate()
            .map(|(t, track)| (track.name.as_str(), root_key(context.sounds.get(t), context.bank))),
    );

    let keys = key_strips(pattern.tracks.iter());
    let mut events = Vec::new();
    let mut patches = Vec::new();
    for (&tick, notes) in &flat {
        for note in notes {
            let track = &pattern.tracks[note.track];
            let is_silent = pattern.is_track_silent(note.track);
            let is_key = || !track.mute && keys_a_heard_strip(&keys, note.track, |t| pattern.is_track_silent(t));
            if is_silent && !is_key() {
                continue;
            }
            let lfo_tick = context.first_tick + u64::from(tick);
            if !track.plays_by_lfo(lfo_tick, rng) {
                continue;
            }
            let (groove, amount) = pattern.groove_of(track);
            let frame = note_frame(tick, groove_ticks(groove.timing_beats(note.step, amount)), per_tick, frames);
            let note = &note.grooved(groove, amount);
            let Some(assigned) = context.sounds.get(note.track) else { continue };
            let voice = Voice::new(note.track, track, lfo_tick, bpm);
            if let Some(sound) = sound_for(pattern, note, assigned, voice, &context, &mut patches) {
                let midi = midi_note(targets.get(note.track).copied().flatten(), note, track, voice.lfo_semitones);
                let event = event_for(frame, sound, note, track, midi, per_tick);
                events.push(if is_silent { event.only_as_key() } else { event });
            }
        }
    }
    events.sort_by_key(|e| e.frame); // stable: keeps the engine order within a frame

    let strips = heard_strips(pattern, bpm);
    Pass {
        number,
        build: 0,
        first_tick: context.first_tick,
        transport_tick: context.first_tick,
        frames,
        ticks,
        events,
        strips,
        keys,
        lfos: heard_lfos(pattern, context.first_tick, ticks),
        patches,
        ..Pass::default()
    }
}

/// Where and how a voice plays.
#[derive(Debug, Clone, Copy)]
struct Voice {
    /// Strip the voice plays into.
    strip: usize,
    /// What the track's pitch LFO adds at the note, in semitones.
    lfo_semitones: f64,
    /// The decay the track's LFO gives a sample at the note, ms (`None`: the sample's own).
    lfo_decay_ms: Option<f64>,
    bpm: f64,
}

impl Voice {
    /// A voice of `track` into strip `strip`, moved as the track's LFOs are at transport tick `tick`.
    fn new(strip: usize, track: &Track, tick: u64, bpm: f64) -> Self {
        Self { strip, lfo_semitones: lfo_semitones(track, tick), lfo_decay_ms: track.lfo_decay_ms(tick), bpm }
    }
}

/// The voice `note` starts with `assigned` (`None`: nothing to play), its
/// synth patch pushed to `patches`.
fn sound_for(
    pattern: &Pattern,
    note: &Hit,
    assigned: &TrackSound,
    voice: Voice,
    context: &PassContext<'_>,
    patches: &mut Vec<SynthPatch>,
) -> Option<Sound> {
    let Voice { strip, lfo_semitones, lfo_decay_ms, bpm } = voice;
    let lfo_ratio = semitone_ratio(lfo_semitones);
    let track = &pattern.tracks[note.track];
    let length_seconds = note_seconds(bpm, track.steps_per_beat()) * note.length_steps;
    let sample = match assigned {
        TrackSound::None => return None,
        TrackSound::Synth { key, sample } => {
            let preset = context.synths.get(key)?;
            let synth_note = SynthNote {
                ratio: note.playback_ratio(track) * lfo_ratio,
                velocity: note.velocity,
                pan: note.playback_pan(track),
                bpm,
            };
            patches.push(synth_patch(preset, synth_note));
            return Some(Sound::Synth(SynthStart {
                track: strip,
                patch: patches.len() - 1,
                length_seconds,
                sample: *sample,
            }));
        }
        TrackSound::Sample(sample) => *sample,
    };
    let bank_sample = context.bank.get(sample)?;
    let ratio = note.playback_ratio(track) * lfo_ratio;
    let mut start = bank_sample.sample.voice_start(sample, ratio, note.velocity, length_seconds);
    if let Some(decay_ms) = lfo_decay_ms {
        start.decay_seconds = ms_to_seconds(decay_ms.clamp(DECAY_RANGE.0, DECAY_RANGE.1));
    }
    Some(Sound::Sample(VoiceStart { track: strip, pan: note.playback_pan(track) as f32, ..start }))
}

/// A pass to audition track `t` at tempo `bpm`: `notes` as written, all at
/// once, or, without any, a note at the track's velocity and pan. Its strips
/// are the pattern's.
#[must_use]
pub fn build_preview(pattern: &Pattern, t: usize, notes: &[Note], context: PassContext<'_>, bpm: f64) -> Pass {
    let Some(track) = pattern.tracks.get(t) else { return Pass::default() };
    let of_track = Hit { track: t, velocity: track.volume, pan: track.pan, length_steps: 1.0, ..Hit::default() };
    let written = notes.iter().map(|note| {
        let (pitch, velocity, pan) = (note.pitch, note.velocity, note.pan);
        let hit = Hit { track: t, pitch, velocity, pan, length_steps: note.held_steps(), ..Hit::default() };
        (hit, note_pan(pan))
    });
    let hits: Vec<(Hit, f32)> = if notes.is_empty() { vec![(of_track, 0.0)] } else { written.collect() };
    let mut patches = Vec::new();
    let voice = Voice::new(t, track, context.first_tick, bpm);
    let sound = |(hit, note_pan)| {
        let sound = sound_for(pattern, &hit, context.sounds.get(t)?, voice, &context, &mut patches)?;
        Some(Event { note_pan, mono: track.mono, choke_group: track.choke(), ..Event::plain(0, sound) })
    };
    let events = hits.into_iter().filter_map(sound).collect();
    let strips = pattern.tracks.iter().map(|t| strip_settings(t, bpm)).collect();
    let keys = key_strips(pattern.tracks.iter());
    Pass { frames: 1, ticks: 1, events, strips, keys, patches, ..Pass::default() }
}

#[cfg(test)]
mod tests;
