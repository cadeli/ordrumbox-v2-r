//! One pass of a pattern, ready for the audio thread: every note as a voice
//! start at an exact frame, the strip settings of the tracks and their LFO
//! values tick by tick.
//!
//! Built on the UI side (it allocates); the audio thread only reads it.

use ordrumbox_core::midi_keys::C3_KEY;
use ordrumbox_core::steps::{TICK, semitone_ratio};

use ordrumbox_core::{Hit, Note, Pattern, Rng, Scales, Track, expand_hits, lfo};
use ordrumbox_dsp::{StripSettings, SynthPatch, VoiceStart};

use crate::assign::TrackSound;
use crate::kit::SampleBank;
use crate::midi::{MidiNote, Target, track_targets};
use crate::strip_settings::{StripLfo, StripLock, strip_lfo, strip_settings};
use crate::synth_preset::{SynthNote, SynthPresets, note_seconds, synth_patch};

mod keymap;
mod perform;
mod song;
mod song_notes;
mod song_strips;
mod strip_levels;

pub use keymap::{build_keymap, key_strips, keymap_targets};
pub use song::{HitsCache, SongContext, build_song_pass, build_song_pass_at, song_strips};

/// A synth note to start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthStart {
    pub track: usize,
    /// Index in [`Pass::patches`].
    pub patch: usize,
    /// Seconds until the note is released.
    pub length: f64,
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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pass {
    /// Pass index since play started (selects the notes by `cycle`/`cycle_offset`).
    pub number: u64,
    /// Transport tick of the first tick (LFOs run on the transport tick).
    pub first_tick: u64,
    /// Length in frames.
    pub frames: u64,
    /// Length in ticks (a beat is [`TICK`]).
    pub ticks: u32,
    /// The tick of its pattern the pass starts at: past 0 when a loop or a
    /// seek cuts the pattern's start off.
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
    /// Tick playing at `frame`.
    pub fn tick_at(&self, frame: u64) -> usize {
        if self.frames == 0 {
            0
        } else {
            (u128::from(frame) * u128::from(self.ticks) / u128::from(self.frames)) as usize
        }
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
pub fn frames_per_tick(bpm: f64, sample_rate: f64) -> f64 {
    sample_rate * 60.0 / (bpm * f64::from(TICK))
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

/// The pitch ratio the track's transpose LFO gives at transport tick `lfo_tick`: 1 without one.
fn pitch_lfo_ratio(track: &Track, lfo_tick: u64) -> f64 {
    track.transpose_lfo.as_ref().map_or(1.0, |l| semitone_ratio(lfo::value(l, lfo_tick as f64)))
}

/// The MIDI note `note` of `track` sends at transport tick `lfo_tick`, to
/// `target`: its pitch with the track's transpose and pitch LFO.
fn midi_note(target: Option<Target>, note: &Hit, track: &Track, lfo_tick: u64) -> Option<MidiNote> {
    let lfo = track.transpose_lfo.as_ref().map_or(0.0, |l| lfo::value(l, lfo_tick as f64));
    Some(target?.note(note.pitch + track.transpose + lfo))
}

/// The frame of a note at pass tick `tick`, late by `groove_ticks`: a note
/// swung past the end still plays, on the last of the pass's `frames`.
fn note_frame(tick: u32, groove_ticks: f64, per_tick: f64, frames: u64) -> u64 {
    (((f64::from(tick) + groove_ticks) * per_tick).round() as u64).min(frames - 1)
}

/// The event that plays `sound` for `note` on `frame`, with its MIDI note.
fn event_for(frame: u64, sound: Sound, note: &Hit, track: &Track, midi: Option<MidiNote>, per_tick: f64) -> Event {
    Event {
        frame,
        sound,
        mono: track.mono,
        choke_group: track.choke(),
        velocity: note.velocity as f32,
        note: midi,
        note_frames: note_frames(note, track, per_tick),
        lock: hit_lock(note, track),
        place: Some(GridPlace::of(note)),
    }
}

/// Whether track `t` of `pattern` is silent: muted, or silenced by another
/// track's solo.
fn is_silent(pattern: &Pattern, t: usize) -> bool {
    ordrumbox_core::automation::is_silent(&pattern.tracks, t, &[], 0)
}

/// The strip settings of each track of `pattern` at tempo `bpm`, a silent
/// track's at volume 0.
fn heard_strips(pattern: &Pattern, bpm: f64) -> Vec<StripSettings> {
    (0..pattern.tracks.len())
        .map(|t| {
            let mut settings = strip_settings(&pattern.tracks[t], bpm);
            if is_silent(pattern, t) {
                settings.volume = 0.0;
            }
            settings
        })
        .collect()
}

/// Ticks in one song pass: a measure of four beats.
pub const SONG_PASS_TICKS: u32 = TICK * 4;

/// Ticks in one pass of `pattern`: the whole pattern, at least one.
pub fn pattern_pass_ticks(pattern: &Pattern) -> u32 {
    u32::try_from(ordrumbox_core::pattern_engine::pattern_ticks(pattern).max(1)).unwrap_or(u32::MAX)
}

/// Build pass `number` of `pattern` at tempo `bpm` (the library's, or a
/// followed clock's). Notes of muted tracks (or of tracks another track's solo
/// silences) are left out.
pub fn build_pass(pattern: &Pattern, number: u64, rng: &mut Rng, context: PassContext<'_>, bpm: f64) -> Pass {
    let per_tick = frames_per_tick(bpm, context.sample_rate);
    let ticks = pattern_pass_ticks(pattern);
    let frames = (f64::from(ticks) * per_tick).round().max(1.0) as u64;
    let pass_index = u32::try_from(number).unwrap_or(u32::MAX);
    let flat = expand_hits(pattern, pass_index, rng, context.scales);
    let silent = |i: usize| is_silent(pattern, i);
    let targets = track_targets(
        pattern
            .tracks
            .iter()
            .enumerate()
            .map(|(t, track)| (track.name.as_str(), root_key(context.sounds.get(t), context.bank))),
    );

    let mut events = Vec::new();
    let mut patches = Vec::new();
    for (&tick, notes) in &flat {
        for note in notes {
            if silent(note.track) {
                continue;
            }
            let track = &pattern.tracks[note.track];
            let (groove, amount) = pattern.groove_of(track);
            let frame = note_frame(tick, groove_ticks(note.groove_beats(groove, amount)), per_tick, frames);
            let note = &note.grooved(groove, amount);
            let lfo_tick = context.first_tick + u64::from(tick);
            let Some(assigned) = context.sounds.get(note.track) else { continue };
            let voice = Voice { strip: note.track, lfo_tick, bpm };
            if let Some(sound) = sound_for(pattern, note, assigned, voice, &context, &mut patches) {
                let midi = midi_note(targets.get(note.track).copied().flatten(), note, track, lfo_tick);
                events.push(event_for(frame, sound, note, track, midi, per_tick));
            }
        }
    }
    events.sort_by_key(|e| e.frame); // stable: keeps the engine order within a frame

    let strips = heard_strips(pattern, bpm);
    let lfos = pattern
        .tracks
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let lfo = strip_lfo(i, t, context.first_tick, ticks)?;
            if silent(i) { lfo.silenced() } else { Some(lfo) }
        })
        .collect();
    let keys = key_strips(pattern.tracks.iter());
    Pass {
        number,
        first_tick: context.first_tick,
        frames,
        ticks,
        events,
        strips,
        keys,
        lfos,
        patches,
        ..Pass::default()
    }
}

/// Where and how a voice plays.
#[derive(Debug, Clone, Copy)]
struct Voice {
    /// Strip the voice plays into.
    strip: usize,
    /// Transport tick, for the pitch LFO.
    lfo_tick: u64,
    bpm: f64,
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
    let Voice { strip, lfo_tick, bpm } = voice;
    let track = &pattern.tracks[note.track];
    let sample = match assigned {
        TrackSound::None => return None,
        TrackSound::Synth { key, sample } => {
            let preset = context.synths.get(key)?;
            let synth_note = SynthNote {
                ratio: note.playback_ratio(track) * pitch_lfo_ratio(track, lfo_tick),
                velocity: note.velocity,
                pan: note.playback_pan(track),
                bpm,
            };
            patches.push(synth_patch(preset, synth_note));
            return Some(Sound::Synth(SynthStart {
                track: strip,
                patch: patches.len() - 1,
                length: note_seconds(bpm, track.steps_per_beat) * note.length_steps,
                sample: *sample,
            }));
        }
        TrackSound::Sample(sample) => *sample,
    };
    let bank_sample = context.bank.get(sample)?;
    // The sample's tune and gain trim (`sample.tune`, `sample.gainDb`).
    let ratio =
        note.playback_ratio(track) * semitone_ratio(bank_sample.sample.transpose) * pitch_lfo_ratio(track, lfo_tick);
    Some(Sound::Sample(VoiceStart {
        sample,
        track: strip,
        ratio,
        peak: (note.velocity * bank_sample.sample.gain()) as f32,
        decay: (bank_sample.sample.used_decay_ms() / 1000.0) as f32,
        pan: note.playback_pan(track) as f32,
        delay: 0,
        length: (note_seconds(bpm, track.steps_per_beat) * note.length_steps) as f32,
        shape: bank_sample.sample.shape(),
    }))
}

/// A one-note pass to audition track `t` at tempo `bpm`: `note` as written,
/// or, without one, a note at the track's velocity and pan. Its strips are
/// the pattern's.
pub fn build_preview(pattern: &Pattern, t: usize, note: Option<&Note>, context: PassContext<'_>, bpm: f64) -> Pass {
    let Some(track) = pattern.tracks.get(t) else { return Pass::default() };
    let flat = Hit {
        track: t,
        source: None,
        beat: 0,
        step: 0,
        grid_tick: 0,
        is_repeat: false,
        pitch: note.map_or(0.0, |n| n.pitch),
        velocity: note.map_or(track.volume, |n| n.velocity),
        pan: note.map_or(track.pan, |n| n.pan),
        length_steps: note.map_or(1.0, Note::held_steps),
    };
    let mut patches = Vec::new();
    let voice = Voice { strip: t, lfo_tick: context.first_tick, bpm };
    let events = context
        .sounds
        .get(t)
        .and_then(|assigned| sound_for(pattern, &flat, assigned, voice, &context, &mut patches))
        .map(|sound| Event {
            frame: 0,
            sound,
            mono: track.mono,
            choke_group: track.choke(),
            velocity: 1.0,
            note: None,
            note_frames: 0,
            lock: None,
            place: None,
        })
        .into_iter()
        .collect();
    let strips = pattern.tracks.iter().map(|t| strip_settings(t, bpm)).collect();
    let keys = key_strips(pattern.tracks.iter());
    Pass { frames: 1, ticks: 1, events, strips, keys, patches, ..Pass::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_the_strip_of_the_track_named_and_never_its_own() {
        let track =
            |name: &str, source: &str| Track { name: name.into(), sidechain_source: source.into(), ..Track::default() };
        let tracks = [track("KICK", ""), track("BASS", "KICK"), track("PAD", "NOPE"), track("HAT", "HAT")];
        assert_eq!(key_strips(tracks.iter()), [None, Some(0), None, None]);
    }

    #[test]
    fn a_midi_note_lasts_the_steps_its_note_is_held() {
        let hit = |length_steps| Hit {
            track: 0,
            source: Some(0),
            beat: 0,
            step: 0,
            grid_tick: 0,
            is_repeat: false,
            pitch: 0.0,
            velocity: 0.8,
            pan: 0.0,
            length_steps,
        };
        // 100 frames a tick: a step of 4 a beat is 24 ticks, of 3 a beat 32.
        let sixteenths = Track { steps_per_beat: 4, ..Track::default() };
        let triplets = Track { steps_per_beat: 3, ..Track::default() };
        assert_eq!(note_frames(&hit(1.0), &sixteenths, 100.0), 2400);
        assert_eq!(note_frames(&hit(2.5), &sixteenths, 100.0), 6000);
        assert_eq!(note_frames(&hit(1.0), &triplets, 100.0), 3200);
        assert_eq!(note_frames(&hit(0.0), &sixteenths, 100.0), 1, "one frame at least");
    }
    use crate::kit::{BankSample, KitSample};
    use ordrumbox_core::Library;
    use ordrumbox_dsp::SampleBuffer;

    /// A bank of one sample `X` of one frame, decaying over `decay_ms`.
    fn one_sample_bank(decay_ms: Option<f64>) -> SampleBank {
        let sample = KitSample {
            key: Some("X".into()),
            display_name: "x".into(),
            path: "x".into(),
            decay_ms,
            ..Default::default()
        };
        let buffer = SampleBuffer::mono(vec![1.0], 48_000).into();
        SampleBank::from_samples(vec![BankSample { kit: "k".into(), sample, buffer }])
    }

    #[test]
    fn two_clips_of_one_pattern_draw_their_notes_apart() {
        // 16 notes at a chance of one half, a measure; clips at measures 0 and 1.
        let notes: Vec<String> = (0..16).map(|n| format!(r#"{{"beat":{},"probability":0.5}}"#, n / 4)).collect();
        let text = format!(
            r#"{{"patterns":[{{"id":"a","name":"a","tracks":[{{"name":"HAT","notes":[{}]}}]}}],
              "songs":[{{"id":"s","name":"s","clips":[{{"pattern":"a","startMeasure":0}},{{"pattern":"a","startMeasure":1}}]}}]}}"#,
            notes.join(",")
        );
        let (library, _) = Library::parse(&text).unwrap();
        let bank = one_sample_bank(None);
        let sounds = vec![vec![TrackSound::Sample(0)]];
        let (scales, synths) = (Scales::default(), SynthPresets::default());
        let context = SongContext {
            bank: &bank,
            patterns: &library.patterns,
            sounds: &sounds,
            scales: &scales,
            synths: &synths,
            sample_rate: 48_000.0,
        };
        let (mut rng, mut cache) = (Rng::new(1), HitsCache::new());
        let mut frames = |measure| -> Vec<u64> {
            let pass = build_song_pass(&library.songs[0], measure, &mut rng, &mut cache, context);
            pass.events.iter().map(|e| e.frame).collect()
        };
        assert_ne!(frames(0), frames(1), "the second clip draws again");
    }

    #[test]
    fn song_pass_layers_the_clips_of_each_measure() {
        let (library, _) = Library::parse(
            r#"{"patterns":[
                {"id":"a","name":"a","tracks":[{"name":"KICK","notes":[{"beat":0},{"beat":2}]},{"name":"HAT","notes":[{"beat":1}]}]},
                {"id":"b","name":"b","beatCount":8,"tracks":[{"name":"KICK","notes":[{"beat":5}]},{"name":"SNARE","notes":[{"beat":6}]}]}],
              "songs":[{"id":"s","name":"s","bpm":120,"clips":[
                {"pattern":"a","startMeasure":0,"measureCount":2},{"pattern":"b","startMeasure":1,"measureCount":2}]}]}"#,
        )
        .unwrap();
        let bank = one_sample_bank(Some(100.0));
        let sounds = vec![vec![TrackSound::Sample(0); 2]; 2];
        let (scales, synths) = (Scales::default(), SynthPresets::default());
        let context = SongContext {
            bank: &bank,
            patterns: &library.patterns,
            sounds: &sounds,
            scales: &scales,
            synths: &synths,
            sample_rate: 48_000.0,
        };
        let song = &library.songs[0];
        let strips = song_strips(song, &library.patterns);
        assert_eq!(strips, [(0, 0), (0, 1), (1, 1)], "KICK, HAT, SNARE: one strip per name");

        let mut cache = HitsCache::new();
        let beat = 24_000; // frames per beat at 120 bpm
        let events = |measure: u64, cache: &mut HitsCache| -> Vec<(u64, usize)> {
            let pass = build_song_pass(song, measure, &mut Rng::new(1), cache, context);
            assert_eq!(
                (pass.frames, pass.first_tick, pass.strips.len()),
                (4 * beat, measure * u64::from(SONG_PASS_TICKS), 3)
            );
            pass.events.iter().map(|e| (e.frame / beat, e.sound.track())).collect()
        };
        assert_eq!(events(0, &mut cache), [(0, 0), (1, 1), (2, 0)]);
        // Measure 1: a again; b's first measure (beats 0–3) has nothing.
        assert_eq!(events(1, &mut cache), [(0, 0), (1, 1), (2, 0)]);
        // Measure 2: b's second measure: KICK on beat 5 → 1, SNARE on 6 → 2.
        assert_eq!(events(2, &mut cache), [(1, 0), (2, 2)]);
        // The song is 3 measures long: measure 3 is measure 0 again.
        assert_eq!(events(3, &mut cache), [(0, 0), (1, 1), (2, 0)]);
    }

    #[test]
    fn a_track_plays_the_pattern_s_groove_unless_it_has_its_own() {
        // A 16th on step 1 on each track; the pattern swings a quarter beat.
        let (library, _) = Library::parse(
            r#"{"patterns":[{"id":"a","name":"a","groove":{"timing":[0,1]},"grooveAmount":0.25,"tracks":[
                {"name":"HAT","notes":[{"beat":0,"step":1}]},
                {"name":"KICK","groove":{},"notes":[{"beat":0,"step":1}]}]}]}"#,
        )
        .unwrap();
        let bank = one_sample_bank(None);
        let sounds = [TrackSound::Sample(0), TrackSound::Sample(0)];
        let (scales, synths) = (Scales::default(), SynthPresets::default());
        let context = PassContext {
            bank: &bank,
            sounds: &sounds,
            scales: &scales,
            synths: &synths,
            sample_rate: 48_000.0,
            first_tick: 0,
        };
        let pass = build_pass(&library.patterns[0], 0, &mut Rng::new(1), context, 120.0);
        let frames: Vec<(usize, u64)> = pass.events.iter().map(|e| (e.sound.track(), e.frame)).collect();
        // 24 000 frames a beat at 120 bpm: the 16th at 6 000, swung by 6 000 more.
        assert_eq!(frames, [(1, 6_000), (0, 12_000)], "KICK straight of its own, HAT on the pattern's swing");
    }

    /// A one-track pattern of two notes (beats 0 and 2) with `lfo` as its transpose LFO, played by `sound`:
    /// the pitch of each note, as a sample's ratio or as a synth's first oscillator in Hz.
    fn pitches_with_transpose_lfo(lfo: &str, sound: TrackSound) -> Vec<f64> {
        let text = format!(
            r#"{{"patterns":[{{"id":"a","name":"a","tracks":[{{"name":"KICK","transposeLfo":{lfo},
                "notes":[{{"beat":0}},{{"beat":2}}]}}]}}]}}"#
        );
        let (library, _) = Library::parse(&text).unwrap();
        let bank = one_sample_bank(None);
        let mut synths = SynthPresets::default();
        synths.set("S", ordrumbox_core::json::parse(r#"{"vco1":{"gain":1,"octave":0}}"#).unwrap());
        let sounds = [sound];
        let scales = Scales::default();
        let context = PassContext {
            bank: &bank,
            sounds: &sounds,
            scales: &scales,
            synths: &synths,
            sample_rate: 48_000.0,
            first_tick: 0,
        };
        let pass = build_pass(&library.patterns[0], 0, &mut Rng::new(1), context, 120.0);
        pass.events
            .iter()
            .map(|event| match event.sound {
                Sound::Sample(voice) => voice.ratio,
                Sound::Synth(synth) => pass.patches[synth.patch].osc_freq[0],
            })
            .collect()
    }

    const OCTAVE_UP: &str = r#"{"type":"sine","freq":1,"min":12,"max":12}"#;
    const SWEEP: &str = r#"{"type":"sine","freq":1,"min":-12,"max":12}"#;

    #[test]
    fn a_transpose_lfo_moves_a_synth_as_it_moves_a_sample() {
        for (name, sound) in
            [("sample", TrackSound::Sample(0)), ("synth", TrackSound::Synth { key: "S".into(), sample: None })]
        {
            let flat = pitches_with_transpose_lfo("null", sound.clone());
            let up = pitches_with_transpose_lfo(OCTAVE_UP, sound);
            for (flat, up) in flat.iter().zip(&up) {
                assert!((up / flat - 2.0).abs() < 1e-9, "{name}: +12 semitones is an octave ({flat} -> {up})");
            }
        }
    }

    #[test]
    fn a_transpose_lfo_changes_the_pitch_from_note_to_note() {
        for sound in [TrackSound::Sample(0), TrackSound::Synth { key: "S".into(), sample: None }] {
            let pitches = pitches_with_transpose_lfo(SWEEP, sound);
            assert_eq!(pitches.len(), 2);
            assert!((pitches[0] - pitches[1]).abs() > 1e-6, "the LFO has moved between beats 0 and 2: {pitches:?}");
        }
    }
}
