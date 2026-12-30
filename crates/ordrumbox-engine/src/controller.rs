//! The two sides of playback and what they share.
//!
//! - [`Controller`], on the UI thread: builds passes (this allocates) and posts
//!   them ahead of time.
//! - [`AudioSide`], in the audio callback: picks up what was posted with a
//!   `try_lock` that never waits (if the UI holds the lock, it tries again on
//!   the next callback), renders, and publishes its position as one snapshot
//!   (a seqlock: the UI never reads a pass number with another pass's frame).
//!
//! The controller keeps a reference to every pass and bank it posted until it
//! holds the only one left, so the audio thread never drops a last reference.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use ordrumbox_core::song::playing_bpm;
use ordrumbox_core::track::MAX_TRACKS;
use ordrumbox_core::{AutomationTarget, Library, LoopVariation, Pattern, Rng, Scales, Track};
use ordrumbox_dsp::{MasterSettings, ReturnSettings};

use crate::assign::{TrackSound, assign_track};
use crate::engine::{Engine, HostMix};
use crate::kit::SampleBank;
use crate::midi::{KeyMap, Target};
use crate::pass::{HitsCache, Pass, SONG_PASS_TICKS, build_keymap, keymap_targets};
use crate::synth_preset::SynthPresets;
use build::Sources;

mod audio;
mod audition;
mod build;
mod host;
mod library_order;
mod link;
mod pass_start;
mod pattern_loop;
mod perform;
mod playing;
mod song_loop;
#[cfg(test)]
mod tests;
mod transport;

pub use audio::AudioSide;
pub use link::SCOPE_SAMPLE_COUNT;
use link::{Inbox, Link, Published, Scope, lock, release, release_but_newest};
pub use pattern_loop::PatternLoop;
use pattern_loop::{Seek, pattern_span};
pub use playing::PatternPlaying;
pub use song_loop::SongLoop;
use song_loop::{song_pass_at, song_span};

/// A clock tempo change smaller than this is not one (passes are not rebuilt).
const TEMPO_EPSILON: f64 = 1e-6;

/// What plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Pattern `index`, looped at the library's tempo.
    Pattern(usize),
    /// Song `index`: its clips, a measure per pass, at its tempo.
    Song(usize),
}

/// The UI side: transport commands, sound assignment and pass scheduling.
#[derive(Debug)]
pub struct Controller {
    link: Arc<Link>,
    /// What every pass is built from.
    sources: Sources,
    /// Banks replaced, kept while the engine may still hold them.
    old_banks: Vec<Arc<SampleBank>>,
    master: MasterSettings,
    returns: ReturnSettings,
    kit: String,
    rng: Rng,
    mode: Mode,
    /// Sound of each track, by pattern id then track index, with what it was
    /// decided from: auto-assignment picks at random, once per play.
    assigned: HashMap<String, Vec<Option<(SoundKey, TrackSound)>>>,
    /// The sample a track is heard with in place of its sound, the library as it is.
    tried: Option<TriedSample>,
    /// Pattern repetitions drawn for the song passes.
    song_notes: HitsCache,
    /// Passes posted, oldest first, kept while the engine or the inbox may
    /// hold them (and the newest: the next pass follows it).
    sent: VecDeque<Arc<Pass>>,
    /// The pattern of each pass built in pattern mode, by pass number, oldest
    /// first (a rebuild comes after the build it replaces).
    pass_patterns: VecDeque<(u64, usize)>,
    /// The moves of Perform mode each pattern pass is to play with, by pass
    /// number ([`Self::set_variation`]).
    variations: VecDeque<(u64, LoopVariation)>,
    /// The next pass, posted, whose variation changed since: built again.
    varied_next: Option<u64>,
    /// Previews posted, oldest first, kept while the engine or the inbox may hold them.
    previews: VecDeque<Arc<Pass>>,
    /// Keymaps posted, oldest first, kept while the engine or the inbox may
    /// hold them (and the newest: the engine plays with it).
    keymaps: VecDeque<Arc<KeyMap>>,
    /// What the last keymap was built from: it is not built again from the same.
    keymap_source: Option<KeymapSource>,
    playing: bool,
    /// Passes built so far, which numbers each build ([`Pass::build`]).
    build_count: u64,
    /// The last rebuild of the pass playing for an edit ([`Self::refresh`]).
    last_edit: Option<EditedPass>,
    /// The followed clock's tempo the passes are built at, once its transport was seen.
    tempo: Option<f64>,
    /// What the cue posted was built from; `None`: none posted, or one to build again.
    cue: Option<CueKey>,
    /// The song's automation lanes a control was taken back from: an
    /// instrument and its control, played as if they had no lane.
    overridden: Vec<(String, AutomationTarget)>,
    /// The ticks a song plays in a loop.
    song_loop: Option<SongLoop>,
    /// Added to a pass's number to find what it plays of the song
    /// ([`song_span`]): a loop changed while the song plays moves what the
    /// next numbers play, and the numbers only go up.
    song_shift: i64,
    /// The ticks a pattern plays in a loop.
    pattern_loop: Option<PatternLoop>,
    /// Where the first pass after a seek starts in its pattern.
    pattern_seek: Option<Seek>,
    /// A click on every beat of the passes built.
    metronome: bool,
    /// A MIDI input is open: the pattern's key map is posted for its notes, as under a host.
    live_midi: bool,
    /// The host's blocks are not followed, until one that is not one is seen ([`Self::leave_host`]).
    host_left: bool,
}

/// What a keymap is built from, but for the bank and the synth presets:
/// another of these forgets it.
#[derive(Debug, Clone, PartialEq)]
struct KeymapSource {
    pattern: Pattern,
    sounds: Vec<TrackSound>,
    bpm: f64,
}

/// The pass an edit was to be heard in from where it is.
#[derive(Debug, Clone, Copy)]
struct EditedPass {
    /// `None`: none was known to play yet.
    number: Option<u64>,
    /// The first build ([`Pass::build`]) that has the edit.
    first_build: u64,
}

/// What a cue ([`Inbox::cue`]) is built from: a cue built from the same is
/// not built again.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CueKey {
    number: u64,
    mode: Mode,
    tempo: Option<f64>,
}

/// A sample tried on a track ([`Controller::try_sample`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriedSample {
    pub pattern_id: String,
    /// The track, by its index in the pattern.
    pub track: usize,
    /// The sample, by its index in the bank.
    pub sample: usize,
}

/// What a track's sound depends on.
#[derive(Debug, Clone, PartialEq)]
struct SoundKey {
    name: String,
    auto_assign: bool,
    sample_path: Option<String>,
    use_synth: bool,
    synth_preset: Option<String>,
}

impl SoundKey {
    fn of(track: &Track) -> Self {
        Self {
            name: track.name.clone(),
            auto_assign: track.auto_assign,
            sample_path: track.sample_path.clone(),
            use_synth: track.use_synth,
            synth_preset: track.synth_preset.clone(),
        }
    }

    /// Whether `track` still has these settings (compared in place, no copy).
    fn matches(&self, track: &Track) -> bool {
        self.name == track.name
            && self.auto_assign == track.auto_assign
            && self.sample_path == track.sample_path
            && self.use_synth == track.use_synth
            && self.synth_preset == track.synth_preset
    }
}

impl Controller {
    /// Both sides for a stream at `sample_rate`.
    pub fn new(sample_rate: f32, bank: Arc<SampleBank>, scales: Scales, synths: SynthPresets) -> (Self, AudioSide) {
        Self::with_rng(sample_rate, bank, scales, synths, Rng::from_time())
    }

    /// The same with a given random stream (offline renders, tests).
    pub fn with_rng(
        sample_rate: f32,
        bank: Arc<SampleBank>,
        scales: Scales,
        synths: SynthPresets,
        rng: Rng,
    ) -> (Self, AudioSide) {
        let link = Arc::new(Link {
            inbox: Mutex::new(Inbox::default()),
            scope: Mutex::new(Scope::default()),
            levels: Mutex::new(vec![0.0; MAX_TRACKS]),
            published: Published::default(),
        });
        // On some systems (macOS) a lock allocates the first time it is
        // taken: here, not in the audio callback.
        drop((lock(&link.inbox), lock(&link.scope), lock(&link.levels)));
        let kit = bank.samples().first().map(|s| s.kit.clone()).unwrap_or_default();
        let audio = AudioSide {
            engine: Engine::new(sample_rate, bank.clone()),
            link: link.clone(),
            scope: Scope::default(),
            block_start: 0,
            block_frames: 0,
        };
        let controller = Self {
            link,
            sources: Sources { sample_rate: f64::from(sample_rate), bank, scales, synths },
            old_banks: Vec::new(),
            master: MasterSettings::default(),
            returns: ReturnSettings::default(),
            kit,
            rng,
            mode: Mode::Pattern(0),
            assigned: HashMap::new(),
            tried: None,
            song_notes: HitsCache::new(),
            sent: VecDeque::new(),
            pass_patterns: VecDeque::new(),
            variations: VecDeque::new(),
            varied_next: None,
            previews: VecDeque::new(),
            keymaps: VecDeque::new(),
            keymap_source: None,
            playing: false,
            build_count: 0,
            last_edit: None,
            tempo: None,
            cue: None,
            song_loop: None,
            song_shift: 0,
            pattern_loop: None,
            pattern_seek: None,
            overridden: Vec::new(),
            metronome: false,
            live_midi: false,
            host_left: false,
        };
        (controller, audio)
    }

    #[must_use]
    pub fn kit(&self) -> &str {
        &self.kit
    }

    /// Use kit `name` (sounds are assigned again).
    pub fn set_kit(&mut self, name: &str) {
        self.kit = name.to_owned();
        self.assigned.clear();
        self.cue = None;
    }

    #[must_use]
    pub fn bank(&self) -> &Arc<SampleBank> {
        &self.sources.bank
    }

    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Play pattern `index` from the next pass on (pattern mode): the pass
    /// playing ends first, and a next pass already posted is built again.
    pub fn select_pattern(&mut self, index: usize) {
        if let Mode::Pattern(_) = self.mode {
            self.mode = Mode::Pattern(index);
        }
    }

    /// Master bus settings.
    #[must_use]
    pub fn master(&self) -> MasterSettings {
        self.master
    }

    pub fn set_master(&mut self, master: MasterSettings) {
        self.master = master;
        lock(&self.link.inbox).master = Some(master);
    }

    /// The shared echo and reverb returns' settings.
    #[must_use]
    pub fn returns(&self) -> ReturnSettings {
        self.returns
    }

    pub fn set_returns(&mut self, returns: ReturnSettings) {
        self.returns = returns;
        lock(&self.link.inbox).returns = Some(returns);
    }

    /// Place the tracks round a listener on headphones, or pan them.
    pub fn set_binaural(&mut self, is_on: bool) {
        lock(&self.link.inbox).is_binaural = Some(is_on);
    }

    /// A live mix on top of the tracks' settings (a MIDI controller's
    /// knobs): the engine takes it with the next block.
    pub fn set_live_mix(&mut self, mix: HostMix) {
        lock(&self.link.inbox).mix = Some(mix);
    }

    /// Per-track peak of the last rendered quantum (0–1), for VU meters.
    #[must_use]
    pub fn levels(&self) -> Vec<f32> {
        // Allocated before the lock: the audio side, finding it taken, would skip its levels.
        let mut levels = vec![0.0; MAX_TRACKS];
        levels.copy_from_slice(&lock(&self.link.levels));
        levels
    }

    /// The stream's sample rate, in Hz.
    #[must_use]
    pub fn sample_rate(&self) -> f64 {
        self.sources.sample_rate
    }

    /// The last [`SCOPE_SAMPLE_COUNT`] samples played, oldest first, mono (silence
    /// before anything played).
    pub fn scope(&self, out: &mut [f32; SCOPE_SAMPLE_COUNT]) {
        let scope = lock(&self.link.scope);
        let (newer, older) = scope.samples.split_at(scope.at);
        out[..older.len()].copy_from_slice(older);
        out[older.len()..].copy_from_slice(newer);
    }

    /// What track `t` of pattern `p` plays: what it was assigned, else
    /// (not played yet) the first pick of its assignment.
    pub fn track_sound(&self, library: &Library, p: usize, t: usize) -> TrackSound {
        let Some(pattern) = library.patterns.get(p) else { return TrackSound::None };
        let Some(track) = pattern.tracks.get(t) else { return TrackSound::None };
        match self.assigned.get(&pattern.id).and_then(|slots| slots.get(t)?.as_ref()) {
            Some((key, sound)) if key.matches(track) => sound.clone(),
            _ => assign_track(track, &self.sources.bank, &self.kit, &self.sources.synths, &mut |_| 0),
        }
    }

    /// The pattern MIDI keys play in pattern mode: the one playing, else
    /// the one selected; `None` in song mode.
    fn shown_pattern(&self) -> Option<usize> {
        let Mode::Pattern(selected) = self.mode else { return None };
        Some(self.playing_pattern().unwrap_or(selected))
    }

    /// The tempo `mode` plays at: the followed clock's, else the library's for
    /// a pattern and the song's own for a song.
    fn bpm_of(&self, library: &Library, mode: Mode) -> f64 {
        let own = match mode {
            Mode::Pattern(_) => library.bpm,
            Mode::Song(s) => library.songs.get(s).map_or(library.bpm, |song| song.bpm),
        };
        self.tempo.unwrap_or_else(|| playing_bpm(own))
    }

    /// The ticks of a song that play in a loop, or `None` to play on to the
    /// end. The pass playing is rebuilt, the next ones follow the loop: a
    /// song that reaches its end goes back to its first tick. A song playing
    /// goes on from where it is, or from the loop's start when it is past
    /// its end.
    pub fn set_song_loop(&mut self, library: &Library, region: Option<SongLoop>) {
        if self.song_loop == region {
            return;
        }
        if self.is_following() {
            self.song_loop = region;
            self.rejoin_host(library);
            return;
        }
        // Before the loop changes: where the song is, and in which pass.
        let playing = self.song_tick(library, region.is_some()).zip(self.position());
        self.song_loop = region;
        if let Some((tick, at)) = playing
            && self.waiting_play().is_none()
        {
            let plays = song_pass_at(tick, region);
            // The numbers of passes are far below the range of an `i64`.
            self.song_shift = plays.cast_signed() - at.pass.cast_signed();
        }
        self.refresh(library);
    }

    /// The transport tick a song playing is at; `is_wrapped`, in its first
    /// round, where its loop is. `None` when no song plays.
    fn song_tick(&self, library: &Library, is_wrapped: bool) -> Option<u64> {
        let Mode::Song(s) = self.mode else { return None };
        let tick = self.tick().filter(|_| self.playing)?;
        let song = library.songs.get(s).filter(|_| is_wrapped);
        Some(song.map_or(tick, |song| (song.measure_at_tick(tick) * f64::from(SONG_PASS_TICKS)).round() as u64))
    }

    /// The ticks of a pattern that play in a loop, or `None` to play it
    /// whole. The pass playing is rebuilt, the next ones follow the loop.
    pub fn set_pattern_loop(&mut self, library: &Library, region: Option<PatternLoop>) {
        if self.pattern_loop == region {
            return;
        }
        self.pattern_loop = region;
        if self.is_following() {
            self.rejoin_host(library);
        } else {
            self.refresh(library);
        }
    }

    /// Go on from tick `tick` of the pattern playing at once, then back to
    /// where the loop starts (the pattern's start without one). Nothing while
    /// a clock is followed: it places the transport.
    pub fn seek_pattern(&mut self, library: &Library, tick: u32) {
        if self.is_following() {
            return;
        }
        self.pattern_seek = Some(Seek { number: 0, tick });
        self.start_pass(library, 0);
    }

    /// The lanes a control was taken back from (an instrument and its
    /// control), played without them: the pass playing is rebuilt.
    pub fn set_overridden(&mut self, library: &Library, overridden: &[(String, AutomationTarget)]) {
        if self.overridden != overridden {
            self.overridden = overridden.to_vec();
            self.refresh(library);
        }
    }

    /// The metronome on or off: the pass playing is rebuilt with it, the
    /// next ones follow.
    pub fn set_metronome(&mut self, library: &Library, on: bool) {
        if self.metronome != on {
            self.metronome = on;
            self.cue = None;
            self.refresh(library);
        }
    }

    /// A MIDI input is open (or not): the notes it plays reach the tracks
    /// of the pattern ([`AudioSide::trigger`]).
    pub fn set_live_midi(&mut self, on: bool) {
        self.live_midi = on;
    }

    /// The track of the pattern shown (the one playing, else the selected
    /// one) that MIDI key `key` of channel `channel` plays, and the pitch the
    /// note then has: what a note played live is recorded as. Like the
    /// engine's key map: a channel with a melodic track plays it, any other
    /// channel the drum keys.
    pub fn midi_track(&mut self, library: &Library, channel: u8, key: u8) -> Option<(usize, f64)> {
        let p = self.shown_pattern()?;
        let pattern = library.patterns.get(p)?;
        let sounds = self.sounds(library, p);
        let targets = keymap_targets(pattern, &sounds, &self.sources.bank);
        let melodic =
            targets.iter().position(|t| matches!(t, Some(Target::Melodic { channel: c, .. }) if *c == channel));
        if let Some(t) = melodic
            && let Some(Target::Melodic { root, .. }) = targets[t]
        {
            return Some((t, f64::from(key) - root));
        }
        targets.iter().position(|t| matches!(t, Some(Target::Drum(k)) if *k == key)).map(|t| (t, 0.0))
    }

    #[must_use]
    pub fn metronome(&self) -> bool {
        self.metronome
    }

    /// Post what MIDI keys play now (the pattern playing, else the one
    /// selected), when it is not what the engine has already: an edit, a
    /// new kit or tempo, another pattern. Nothing in song mode.
    fn post_keymap(&mut self, library: &Library) {
        if let Some(keymap) = self.new_keymap(library) {
            lock(&self.link.inbox).keymap = Some(keymap);
        }
    }

    /// What MIDI keys play now, to post when it is not what was posted last.
    fn new_keymap(&mut self, library: &Library) -> Option<Arc<KeyMap>> {
        let p = self.shown_pattern()?;
        let pattern = library.patterns.get(p)?;
        let sounds = self.sounds(library, p);
        let bpm = self.bpm_of(library, self.mode);
        let is_built = |source: &KeymapSource| (&source.pattern, &source.sounds, source.bpm) == (pattern, &sounds, bpm);
        if self.keymap_source.as_ref().is_some_and(is_built) {
            return None;
        }
        let keymap = build_keymap(pattern, self.sources.context(&sounds, 0), bpm);
        self.keymap_source = Some(KeymapSource { pattern: pattern.clone(), sounds, bpm });
        if self.keymaps.back().is_some_and(|posted| **posted == keymap) {
            return None;
        }
        let keymap = Arc::new(keymap);
        self.keymaps.push_back(keymap.clone());
        Some(keymap)
    }

    /// Cut every sound now, the echoes and reverbs too, leaving the transport and the pass alone (a PANIC).
    pub fn panic(&mut self) {
        lock(&self.link.inbox).panic = true;
    }

    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// The pass [`Self::update`] builds now, if it builds one: the moment for
    /// the loop start of auto-mode tracks (a pass is a loop of the pattern).
    pub fn pending_pass(&self) -> Option<u64> {
        let wants = self.link.published.read().wants?;
        let last = self.sent.back().map(|p| p.number);
        // The pass after the last one posted, or, when this thread was late
        // and the engine went on without it, a later one: not one already
        // sent, and not one asked for before a jump the engine has not taken.
        let is_next = last.is_none_or(|last| last + 1 == wants);
        let is_wanted = is_next || (last != Some(wants) && self.waiting_play().is_none());
        (self.playing && is_wanted).then_some(wants)
    }

    /// The next pass, already posted, when it was built from another
    /// pattern than the one selected since: it is built again.
    fn stale_next_pass(&self) -> Option<u64> {
        let Mode::Pattern(selected) = self.mode else { return None };
        let next = self.sent.back()?.number;
        let playing = self.position()?.pass;
        let is_play_waiting = self.waiting_play().is_some();
        (self.playing && next > playing && !is_play_waiting && self.pattern_of(next) != Some(selected)).then_some(next)
    }

    /// Call regularly (every UI frame) while playing: posts the next pass
    /// when the engine needs it, so tempo, kit and pattern changes take
    /// effect at the next pass boundary. Following a MIDI clock
    /// ([`AudioSide::render_synced`]), call it even while stopped: it starts,
    /// stops and moves playback with the clock.
    pub fn update(&mut self, library: &Library) {
        let snapshot = self.link.published.read();
        match snapshot.host {
            // A block rendered before the clock was let go.
            Some(_) if self.host_left => {}
            Some(host) => self.follow_host(library, host, snapshot),
            None => {
                self.host_left = false;
                if self.tempo.is_some() {
                    self.release_host(library);
                }
            }
        }
        if snapshot.host.is_some() || self.live_midi {
            self.post_keymap(library);
        }
        let varied = self.varied_next.take();
        if let Some(number) = self.pending_pass().or_else(|| self.stale_next_pass()).or(varied)
            && let Some(pass) = self.build_of(library, number, self.mode)
        {
            lock(&self.link.inbox).next = Some(pass);
        }
        release_but_newest(&mut self.sent);
        // The lowest number held, not the first: a jump starts the numbers again.
        if let Some(oldest) = self.sent.iter().map(|p| p.number).min() {
            self.pass_patterns.retain(|(n, _)| *n >= oldest);
            self.variations.retain(|(n, _)| *n >= oldest);
        }
        release(&mut self.previews);
        release_but_newest(&mut self.keymaps);
        self.old_banks.retain(|bank| Arc::strong_count(bank) > 1);
    }

    /// Replace the synth presets (an edit in the synth editor): the pass
    /// playing is rebuilt with them.
    pub fn set_synths(&mut self, library: &Library, synths: SynthPresets) {
        self.sources.synths = synths;
        self.keymap_source = None;
        self.refresh(library);
    }

    /// Replace the samples (after a reload); the engine switches on its next
    /// callback. What it plays names a sample by its place in the bank: the
    /// pass playing and the key map are built again and posted with the bank,
    /// all taken together.
    pub fn set_bank(&mut self, library: &Library, bank: Arc<SampleBank>) {
        self.old_banks.push(std::mem::replace(&mut self.sources.bank, bank.clone()));
        self.assigned.clear();
        self.tried = None;
        self.cue = None;
        self.keymap_source = None;
        let rebuilt = self.rebuild_playing(library);
        let keymap = if self.keymaps.is_empty() { None } else { self.new_keymap(library) };
        let mut inbox = lock(&self.link.inbox);
        inbox.bank = Some(bank);
        // Built from the old bank, and not taken yet.
        inbox.preview = None;
        inbox.cue = None;
        if let Some(pass) = rebuilt {
            inbox.post_rebuilt(pass);
        }
        if keymap.is_some() {
            inbox.keymap = keymap;
        }
    }
}
