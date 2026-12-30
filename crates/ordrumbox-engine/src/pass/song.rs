//! One pass of a song: every clip sounding during a measure (or the part of
//! one a song loop plays), its notes shaped by the song's automation lanes,
//! one strip per track name.

use std::collections::HashMap;

use ordrumbox_core::automation;
use ordrumbox_core::pattern::pattern_index;
use ordrumbox_core::song::energy::shape_hits;
use ordrumbox_core::song::note_lanes::{NoteLanes, lane_pattern};
use ordrumbox_core::song::playing_bpm;
use ordrumbox_core::{Hit, Hits, Pattern, Rng, Scales, Song, expand_hits};
use ordrumbox_dsp::SynthPatch;

use super::keymap::{key_strips, keys_a_heard_strip};
use super::song_strips::{Span, settings_and_lfos};
use super::{
    Event, Pass, PassContext, SONG_PASS_TICKS, Voice, event_for, frames_per_tick, groove_ticks, midi_note, note_frame,
    pass_frames, root_key, sound_for,
};
use crate::assign::TrackSound;
use crate::kit::SampleBank;
use crate::midi::{Target, track_targets};
use crate::synth_preset::SynthPresets;

/// Hits of a repetition of a clip's pattern, by clip index and repetition,
/// kept between song passes so a pattern longer than a measure is drawn
/// once per repetition, and each clip draws its own, shaped by its energy.
pub type HitsCache = HashMap<(usize, u64), Hits>;

/// What a song pass is built from.
#[derive(Debug, Clone, Copy)]
pub struct SongContext<'a> {
    pub bank: &'a SampleBank,
    pub patterns: &'a [Pattern],
    /// What each track of each pattern plays, by pattern index (empty for
    /// patterns the song does not use).
    pub sounds: &'a [Vec<TrackSound>],
    pub scales: &'a Scales,
    pub synths: &'a SynthPresets,
    pub sample_rate: f64,
}

/// The first strip of `strips` (pattern, track) that plays a track named `name`.
fn strip_named(strips: &[(usize, usize)], patterns: &[Pattern], name: &str) -> Option<usize> {
    strips.iter().position(|&(p, t)| patterns[p].tracks[t].name == name)
}

/// The strip each track of each pattern `song` places plays on, by pattern
/// index then track index ([`strip_named`]); a pattern the song does not
/// place has none.
fn strips_by_track(song: &Song, patterns: &[Pattern], strips: &[(usize, usize)]) -> Vec<Vec<Option<usize>>> {
    let mut table = vec![Vec::new(); patterns.len()];
    for clip in &song.clips {
        let Some(p) = pattern_index(patterns, &clip.pattern_id) else { continue };
        if table[p].is_empty() {
            table[p] = patterns[p].tracks.iter().map(|track| strip_named(strips, patterns, &track.name)).collect();
        }
    }
    table
}

/// One strip per track name over the song's patterns, in song order (the
/// mixer's strips are keyed by track name): `(pattern, track)` of the first
/// track with each name.
pub fn song_strips(song: &Song, patterns: &[Pattern]) -> Vec<(usize, usize)> {
    let mut strips: Vec<(usize, usize)> = Vec::new();
    let mut seen = Vec::new();
    for clip in &song.clips {
        let Some(p) = pattern_index(patterns, &clip.pattern_id) else { continue };
        if seen.contains(&p) {
            continue;
        }
        seen.push(p);
        for (t, track) in patterns[p].tracks.iter().enumerate() {
            if strip_named(&strips, patterns, &track.name).is_none() {
                strips.push((p, t));
            }
        }
    }
    strips
}

/// Pass `measure` (measures since play started) of `song`: every clip
/// sounding during that measure at the song's tempo.
pub fn build_song_pass(
    song: &Song,
    measure: u64,
    rng: &mut Rng,
    cache: &mut HitsCache,
    context: SongContext<'_>,
) -> Pass {
    let span = (measure * u64::from(SONG_PASS_TICKS), SONG_PASS_TICKS);
    build_song_pass_at(song, span, rng, cache, context, playing_bpm(song.bpm))
}

/// The ticks `(first_tick, ticks)` of `song` as a pass, at tempo `bpm`: a
/// measure, or the part of one that a song loop plays.
pub fn build_song_pass_at(
    song: &Song,
    (first_tick, ticks): (u64, u32),
    rng: &mut Rng,
    cache: &mut HitsCache,
    context: SongContext<'_>,
    bpm: f64,
) -> Pass {
    let per_tick = frames_per_tick(bpm, context.sample_rate);
    let frames = pass_frames(ticks, per_tick);
    let strips = song_strips(song, context.patterns);
    let targets = track_targets(strips.iter().map(|&(p, t)| {
        let sounds = context.sounds.get(p).map_or(&[][..], Vec::as_slice);
        (context.patterns[p].tracks[t].name.as_str(), root_key(sounds.get(t), context.bank))
    }));
    let strip_of = strips_by_track(song, context.patterns, &strips);
    let keys = key_strips(strips.iter().map(|&(p, t)| &context.patterns[p].tracks[t]));
    let shared = SongPassParts {
        song,
        context,
        strips: &strips,
        keys: &keys,
        strip_of: &strip_of,
        targets: &targets,
        per_tick,
        frames,
        first_tick,
        bpm,
    };

    let mut events = Vec::new();
    let mut patches = Vec::new();
    for t in 0..ticks {
        let tick = first_tick + u64::from(t);
        for source in song.active_clips_at(context.patterns, tick) {
            let p = source.pattern_index;
            let pattern = &context.patterns[p];
            let flat = cache.entry((source.clip_index, source.loop_index)).or_insert_with(|| {
                let pattern = lane_pattern(&song.automations, pattern);
                let pass = u32::try_from(source.loop_index).unwrap_or(u32::MAX);
                let mut hits = expand_hits(&pattern, pass, rng, context.scales);
                shape_hits(&mut hits, &pattern, song.clips[source.clip_index].energy);
                hits
            });
            let Some(notes) = u32::try_from(source.local_tick).ok().and_then(|s| flat.get(&s)) else { continue };
            shared.push_events(p, notes, t, rng, (&mut events, &mut patches));
        }
    }
    events.sort_by_key(|e| e.frame);
    // Repetitions this pass is past are not needed again.
    let next = song.active_clips_at(context.patterns, first_tick + u64::from(ticks));
    cache.retain(|&(clip, loop_index), _| next.iter().any(|s| s.clip_index == clip && s.loop_index <= loop_index));

    let span = Span { first_tick, ticks, bpm };
    let (strip_settings, lfos) = settings_and_lfos(song, context.patterns, &strips, span);
    Pass {
        number: first_tick / u64::from(SONG_PASS_TICKS),
        build: 0,
        first_tick,
        transport_tick: first_tick,
        frames,
        ticks,
        // Less than a measure's ticks, a `u32`.
        offset_ticks: (first_tick % u64::from(SONG_PASS_TICKS)) as u32,
        events,
        strips: strip_settings,
        keys,
        lfos,
        patches,
    }
}

/// What the notes of a song pass share: the context, the strips (a pattern
/// and a track each), their MIDI targets, and the pass's timing.
struct SongPassParts<'a> {
    /// Its automation lanes silence notes step by step.
    song: &'a Song,
    context: SongContext<'a>,
    /// The pattern and the track of each strip, and its sidechain key.
    strips: &'a [(usize, usize)],
    keys: &'a [Option<usize>],
    /// The strip of each track, by pattern then track ([`strips_by_track`]).
    strip_of: &'a [Vec<Option<usize>>],
    targets: &'a [Option<Target>],
    per_tick: f64,
    frames: u64,
    first_tick: u64,
    bpm: f64,
}

impl SongPassParts<'_> {
    /// The strip that track `t` of pattern `p` plays on: the first one with its name.
    fn strip_of(&self, p: usize, t: usize) -> Option<usize> {
        self.strip_of.get(p)?.get(t).copied().flatten()
    }

    /// Whether `strip` is silent at `step`.
    fn is_strip_silent(&self, strip: usize, step: u32) -> bool {
        let (p, t) = self.strips[strip];
        automation::is_silent(&self.context.patterns[p].tracks, t, &self.song.automations, step)
    }

    /// The events of `notes`, which pattern `p` plays on tick `t` of the
    /// pass, and the synth patches they need; `rng` draws what the song's
    /// probability lanes leave to chance.
    fn push_events(
        &self,
        p: usize,
        notes: &[Hit],
        t: u32,
        rng: &mut Rng,
        (events, patches): (&mut Vec<Event>, &mut Vec<SynthPatch>),
    ) {
        let context = &self.context;
        let pattern = &context.patterns[p];
        let sounds = context.sounds.get(p).map_or(&[][..], Vec::as_slice);
        let pass_context = PassContext {
            bank: context.bank,
            sounds,
            scales: context.scales,
            synths: context.synths,
            sample_rate: context.sample_rate,
            first_tick: self.first_tick,
        };
        let tick = self.first_tick + u64::from(t);
        let step = self.song.automation_step_at(tick);
        for note in notes {
            let (Some(strip), Some(assigned)) = (self.strip_of(p, note.track), sounds.get(note.track)) else {
                continue;
            };
            let track = &pattern.tracks[note.track];
            let is_silent = automation::is_silent(&pattern.tracks, note.track, &self.song.automations, step);
            // Its strip silent too: another pattern's track of its name may be heard on it.
            let is_key = || {
                !automation::is_muted(track, &self.song.automations, step)
                    && self.is_strip_silent(strip, step)
                    && keys_a_heard_strip(self.keys, strip, |strip| self.is_strip_silent(strip, step))
            };
            if is_silent && !is_key() {
                continue;
            }
            let lanes = NoteLanes::at(&self.song.automations, track, step, tick);
            if !lanes.plays(rng) {
                continue;
            }
            let groove = pattern.groove_of(track);
            let note = &lanes.apply(note, track, groove);
            let groove = groove_ticks(lanes.groove_beats(note, groove));
            let frame = note_frame(t, groove, self.per_tick, self.frames);
            let voice = Voice::new(strip, track, tick, self.bpm);
            if let Some(sound) = sound_for(pattern, note, assigned, voice, &pass_context, patches) {
                let midi = midi_note(self.targets.get(strip).copied().flatten(), note, track, voice.lfo_semitones);
                let event = event_for(frame, sound, note, track, midi, self.per_tick);
                events.push(if is_silent { event.only_as_key() } else { event });
            }
        }
    }
}
