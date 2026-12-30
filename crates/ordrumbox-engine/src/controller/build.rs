//! How the controller builds its passes: what each track plays, and the
//! pattern and song passes, from the samples, scales and synths it holds.

use std::sync::Arc;

use ordrumbox_core::pattern_engine::pattern_pass_ticks;
use ordrumbox_core::{Library, Pattern, Scales};

use super::pass_start::PassStart;
use super::{Controller, Mode, SoundKey, pattern_span, song_span};
use crate::assign::{TrackSound, assign_track};
use crate::kit::SampleBank;
use crate::metronome::add_clicks;
use crate::pass::{Pass, PassContext, SongContext, build_pass, build_song_pass_at};
use crate::synth_preset::SynthPresets;

/// What every pass is built from: the stream's rate, the samples, the scales
/// and the synth presets.
#[derive(Debug)]
pub(super) struct Sources {
    pub(super) sample_rate: f64,
    pub(super) bank: Arc<SampleBank>,
    pub(super) scales: Scales,
    pub(super) synths: SynthPresets,
}

impl Sources {
    /// The context of a pattern pass whose tracks play `sounds`, from `first_tick`.
    pub(super) fn context<'a>(&'a self, sounds: &'a [TrackSound], first_tick: u64) -> PassContext<'a> {
        PassContext {
            bank: &self.bank,
            sounds,
            scales: &self.scales,
            synths: &self.synths,
            sample_rate: self.sample_rate,
            first_tick,
        }
    }

    /// The context of a song pass over `patterns`, whose tracks play `sounds`.
    fn song_context<'a>(&'a self, patterns: &'a [Pattern], sounds: &'a [Vec<TrackSound>]) -> SongContext<'a> {
        SongContext {
            bank: &self.bank,
            patterns,
            sounds,
            scales: &self.scales,
            synths: &self.synths,
            sample_rate: self.sample_rate,
        }
    }
}

impl Controller {
    /// What each track of pattern `p` plays (assigned once, then kept), or the sample tried on it.
    pub(super) fn sounds(&mut self, library: &Library, p: usize) -> Vec<TrackSound> {
        let Some(pattern) = library.patterns.get(p) else { return Vec::new() };
        let rng = &mut self.rng;
        let mut pick = |n: usize| rng.index_below(n);
        let slots = self.assigned.entry(pattern.id.clone()).or_default();
        if slots.len() < pattern.tracks.len() {
            slots.resize(pattern.tracks.len(), None);
        }
        let mut sounds: Vec<TrackSound> = pattern
            .tracks
            .iter()
            .zip(slots.iter_mut())
            .map(|(track, slot)| match slot {
                Some((key, sound)) if key.matches(track) => sound.clone(),
                _ => {
                    let sound = assign_track(track, &self.sources.bank, &self.kit, &self.sources.synths, &mut pick);
                    *slot = Some((SoundKey::of(track), sound.clone()));
                    sound
                }
            })
            .collect();
        if let Some(tried) = self.tried.as_ref().filter(|tried| tried.pattern_id == pattern.id)
            && let Some(sound) = sounds.get_mut(tried.track)
        {
            *sound = TrackSound::Sample(tried.sample);
        }
        sounds
    }

    /// Pass `number` of pattern `p`: built whole, then cut to the ticks a loop or a seek keeps.
    fn build_pattern_pass(&mut self, library: &Library, number: u64, p: usize, first_tick: u64) -> Option<Pass> {
        let pattern = library.patterns.get(p)?;
        self.pass_patterns.push_back((number, p));
        let sounds = self.sounds(library, p);
        let context = self.sources.context(&sounds, first_tick);
        let bpm = self.bpm_of(library, Mode::Pattern(p));
        let own_loop = self.pattern_loop.filter(|l| l.pattern() == p);
        let (first, end) = pattern_span(number, pattern_pass_ticks(pattern), own_loop, self.pattern_seek);
        // Built whole, its LFOs from where the cut part starts, then cut.
        let first_tick = context.first_tick.saturating_sub(u64::from(first));
        let mut pass = build_pass(pattern, number, &mut self.rng, PassContext { first_tick, ..context }, bpm);
        if let Some(variation) = self.variation_of(number) {
            pass.apply_variation(pattern, variation);
        }
        pass.cut(first, end);
        Some(pass)
    }

    /// Pass `number` of song `song_index`: the measure, or the part of one,
    /// that a song loop plays there, the lanes the user overrides left out.
    fn build_song_pass(&mut self, library: &Library, number: u64, song_index: usize) -> Option<Pass> {
        let song = library.songs.get(song_index)?;
        let unbound;
        let song = if self.overridden.is_empty() {
            song
        } else {
            unbound = song.without_lanes(&self.overridden);
            &unbound
        };
        let used: Vec<usize> = song.clips.iter().filter_map(|c| library.pattern_index(&c.pattern_id)).collect();
        let mut sounds = vec![Vec::new(); library.patterns.len()];
        for &p in &used {
            if sounds[p].is_empty() {
                sounds[p] = self.sounds(library, p);
            }
        }
        let context = self.sources.song_context(&library.patterns, &sounds);
        let bpm = self.bpm_of(library, Mode::Song(song_index));
        let span = song_span(number.saturating_add_signed(self.song_shift), self.song_loop);
        let mut pass = build_song_pass_at(song, span, &mut self.rng, &mut self.song_notes, context, bpm);
        pass.number = number;
        Some(pass)
    }

    /// Pass `number`, which playback starts with, built afresh; `None` when there is nothing to play.
    pub(super) fn build_opening(&mut self, library: &Library, number: u64) -> Option<Arc<Pass>> {
        self.forget_built_passes();
        let start = self.opening_start(library, number);
        self.build_at(library, number, self.mode, start)
    }

    /// Pass `number` of `mode`, playback going on; `None` when there is nothing to play.
    pub(super) fn build_of(&mut self, library: &Library, number: u64, mode: Mode) -> Option<Arc<Pass>> {
        let start = self.next_start(library, mode, number);
        self.build_at(library, number, mode, start)
    }

    /// Pass `number` of `mode`, from `start`.
    fn build_at(&mut self, library: &Library, number: u64, mode: Mode, start: PassStart) -> Option<Arc<Pass>> {
        let mut pass = match mode {
            Mode::Pattern(p) => self.build_pattern_pass(library, number, p, start.first_tick)?,
            Mode::Song(song_index) => self.build_song_pass(library, number, song_index)?,
        };
        pass.transport_tick = start.transport_tick;
        if self.metronome {
            // The beats of a song count from its start, a pattern's from its own.
            let grid_tick = match mode {
                Mode::Pattern(_) => u64::from(pass.offset_ticks),
                Mode::Song(_) => pass.first_tick,
            };
            add_clicks(&mut pass, grid_tick);
        }
        self.build_count += 1;
        pass.build = self.build_count;
        let pass = Arc::new(pass);
        self.sent.push_back(pass.clone());
        Some(pass)
    }
}
