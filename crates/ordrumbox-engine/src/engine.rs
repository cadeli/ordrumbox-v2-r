//! The audio-thread side: plays passes, sample-accurately, through one strip
//! per track and the master bus, into a stereo buffer.
//!
//! It renders in quanta of 128 frames: strip
//! and master parameters (and LFO values) are read once per quantum. Voices
//! start on their exact frame (a quantum is split at every event).
//!
//! `render` never allocates, locks or blocks; the passes and the bank it drops
//! are never their last reference (the [`crate::Controller`] keeps one), so it
//! never frees memory either.

use std::sync::Arc;

use ordrumbox_core::track::MAX_TRACKS;
use ordrumbox_dsp::{
    Binaural, MasterBus, MasterSettings, MixFilter, ReturnSettings, SampleVoice, Strip, StripSettings, SynthPatch,
    SynthVoice, VoiceStart,
};

use ordrumbox_dsp::binaural::{self, Place};

use crate::kit::SampleBank;
use crate::midi::midi_velocity;
use crate::midi::{BlockNote, KeyMap, MidiNote, NOTE_COUNT, NoteOut};
use crate::midi_clock::BlockClock;
use crate::pass::{Event, Pass, Sound};
use crate::strip_settings::StripLock;

use clock_out::ClockSender;
use landing::Landing;
use returns::Returns;

/// Sample voices playing at once; the oldest is cut when a new one needs a slot.
pub const MAX_VOICES: usize = 64;
/// Synth voices playing at once.
pub const MAX_SYNTH_VOICES: usize = 16;
/// Frames per render quantum: parameters are read once per quantum.
pub const QUANTUM: usize = 128;
const _: () = assert!(QUANTUM <= binaural::MAX_BLOCK);
/// Time constant of a change of effect settings, seconds: values approach
/// their target exponentially.
const RAMP_FX: f32 = 0.02;
/// Time constant of a change of volume or pan, seconds.
const RAMP_MIX: f32 = 0.01;
/// Time constant of an LFO step, seconds.
const RAMP_LFO: f32 = 0.005;
/// A strip with no input and an output under this level...
const IDLE_LEVEL: f32 = 1e-6;
/// ...for this long (longer than the longest delay) is not processed until
/// its input comes back.
const IDLE_SECONDS: f32 = 2.5;
const _: () = assert!(
    IDLE_SECONDS > StripSettings::MAX.delay_left_seconds && IDLE_SECONDS > StripSettings::MAX.delay_right_seconds
);

/// Notes played live (MIDI in) one block can hold; more are not played.
pub const LIVE_NOTES_CAPACITY: usize = 256;
/// MIDI notes (on and off) one block can send; more are not sent. A block
/// would need hundreds of notes on one frame range to fill it.
pub const NOTES_OUT_CAPACITY: usize = 1024;

/// Queue a MIDI note on `notes_out`, unless [`NOTES_OUT_CAPACITY`] are waiting already.
fn push_note_out(notes_out: &mut Vec<NoteOut>, note: NoteOut) {
    if notes_out.len() < notes_out.capacity() {
        notes_out.push(note);
    }
}

/// Where playback is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Pass index since play started.
    pub pass: u64,
    /// Frame within the pass.
    pub frame: u64,
    /// Length of the pass, in frames.
    pub frames: u64,
}

/// A note played live, to start on its clock frame.
#[derive(Debug, Clone, Copy)]
struct LiveNote {
    clock: u64,
    /// Looked up when the note starts: the keymap may change before.
    note: MidiNote,
    /// 0–1, scaling the event's level.
    velocity: f32,
}

/// A MIDI note sent and not ended yet.
#[derive(Debug, Clone, Copy)]
struct Held {
    note: MidiNote,
    /// When it started and when it ends, in clock frames.
    on: u64,
    off: u64,
}

/// Which of a track's values an LFO drives: they ramp at its faster pace.
#[derive(Debug, Clone, Copy, Default)]
struct LfoDriven {
    volume: bool,
    pan: bool,
    cutoff: bool,
    q: bool,
}

/// The share of a value kept each quantum, `exp(-quantum / τ)`, by ramp.
#[derive(Debug, Clone, Copy)]
struct Keep {
    fx: f32,
    mix: f32,
    lfo: f32,
}

/// One track's strip and its parameter state.
#[derive(Debug, Clone)]
struct Channel {
    strip: Strip,
    /// Its place round a listener on headphones, while the engine is binaural.
    binaural: Binaural,
    /// Values in use, moving toward `target`.
    current: StripSettings,
    target: StripSettings,
    lfo: LfoDriven,
    /// Quanta in a row with no input and a quiet output.
    idle: u32,
    /// The track whose sound is this strip's sidechain key.
    key: Option<usize>,
    /// A track the pass silences is auditioned on it: what it plays as a key only waits.
    is_auditioned: bool,
    /// The locks of the last note of the pass: held over the LFOs and the
    /// lanes until the next note.
    lock: StripLock,
}

impl Channel {
    /// Play `input` (left, right) through the strip into `output`, silent
    /// before, and into the returns; `is_binaural`, placed instead of panned.
    #[inline]
    fn play(
        &mut self,
        key: Option<&[f32]>,
        input: (&[f32], &[f32]),
        output: (&mut [f32], &mut [f32]),
        is_binaural: bool,
        returns: &mut Returns,
    ) {
        let (left, right) = output;
        // Panned less as the placement comes in: 0 or 1 but for its short fade.
        let placed = self.binaural.mix() as f32;
        let settings = StripSettings { pan: self.current.pan * (1.0 - placed), ..self.current };
        self.strip.process(&settings, key, input.0, input.1, left, right);
        // The reverb adds both sides up: before the ears' delays, which would dull it.
        returns.send_to_reverb(&self.current, left, right);
        if is_binaural || placed > 0.0 {
            let place = Place::of_track(self.current.pan, self.current.volume);
            self.binaural.process(is_binaural, place, left, right);
        }
        returns.send_to_echo(&self.current, left, right);
    }

    /// Move the values in use one quantum toward `target`, each kept by its
    /// factor of `keep` (effects, mix, LFO): volume and pan at the mix's pace,
    /// or the LFO's while one drives them; cutoff and Q at the effects' pace,
    /// or the LFO's.
    #[inline]
    fn approach(&mut self, target: &StripSettings, keep: Keep) {
        let before = self.current;
        self.current.approach(target, keep.fx);
        let ramp = |from: f32, to: f32, keep: f32| to + (from - to) * keep;
        let lfo = self.lfo;
        let mix_or_lfo = |driven: bool| if driven { keep.lfo } else { keep.mix };
        self.current.volume = ramp(before.volume, target.volume, mix_or_lfo(lfo.volume));
        self.current.pan = ramp(before.pan, target.pan, mix_or_lfo(lfo.pan));
        if lfo.cutoff {
            self.current.cutoff = ramp(before.cutoff, target.cutoff, keep.lfo);
        }
        if lfo.q {
            self.current.q = ramp(before.q, target.q, keep.lfo);
        }
    }
}

/// The audio side of playback: plays the passes it is given, frame by
/// frame, through the voices, the strips, the returns and the master bus,
/// and sends the MIDI notes and clock they hold. Every method reached from
/// `render` runs on the audio thread.
#[derive(Debug)]
pub struct Engine {
    sample_rate: f32,
    bank: Arc<SampleBank>,
    /// The bank before, while voices of a sample it had and `bank` has not
    /// fade out ([`Self::set_bank`]).
    old_bank: Option<Arc<SampleBank>>,
    /// Which of `voices` play a sample of `old_bank`.
    is_of_old_bank: [bool; MAX_VOICES],
    /// Which of `synths` read their random wave from `old_bank`.
    is_synth_of_old_bank: [bool; MAX_SYNTH_VOICES],
    current: Option<Arc<Pass>>,
    next: Option<Arc<Pass>>,
    /// Index of the pass being played (`current` is replayed when the next is late).
    pass_number: u64,
    /// The tick of the transport followed `current` started at.
    transport_tick: u64,
    frame: u64,
    /// Next event of `current` to start.
    cursor: usize,
    /// Frames rendered since creation (the synth voices' clock).
    clock: u64,
    voices: Vec<SampleVoice>,
    synths: Vec<SynthVoice>,
    /// The sample of the bank each synth voice's random wave reads.
    synth_samples: Vec<Option<usize>>,
    serial: u64,
    /// The choke group of each track, as its last note gave it.
    choke_groups: [Option<u8>; MAX_TRACKS],
    channels: Vec<Channel>,
    /// Per-track peak of the last rendered quantum (0–1), for VU meters.
    peaks: Vec<f32>,
    /// Strips in use (the most tracks any pass had).
    strip_count: usize,
    input_left: Vec<f32>,
    input_right: Vec<f32>,
    /// The echo and reverb every strip can send to.
    returns: Returns,
    /// The tracks are placed round a listener on headphones, not panned.
    is_binaural: bool,
    master: MasterBus,
    /// The way to silence of what a PANIC cut.
    landing: Landing,
    master_current: MasterSettings,
    master_target: MasterSettings,
    /// The live mix (the MIDI controls' knobs, the stems' split).
    host: HostMix,
    /// The live mix's surface in use, moving toward `host`'s, and its filter.
    surface: Surface,
    mix_filter: MixFilter,
    /// The cutoff ratio of each track of the live mix.
    cutoff_ratios: [f32; HOST_TRACKS],
    keep: Keep,
    idle_quanta: u32,
    /// What MIDI keys play live; the caller keeps a reference.
    keymap: Option<Arc<KeyMap>>,
    /// Notes played live, by clock, the first `live_next` started.
    live: Vec<LiveNote>,
    live_next: usize,
    /// MIDI notes sent and not taken yet ([`Self::take_notes`]).
    notes_out: Vec<NoteOut>,
    /// The note each key sounds, by key.
    held: Vec<Option<Held>>,
    /// The MIDI clock sent, when asked for (`clock_out.rs`).
    clock_out: ClockSender,
}

impl Engine {
    /// Allocates everything the audio thread will ever need.
    pub fn new(sample_rate: f32, bank: Arc<SampleBank>) -> Self {
        let channel = Channel {
            strip: Strip::new(sample_rate),
            binaural: Binaural::new(sample_rate),
            current: StripSettings::default(),
            target: StripSettings::default(),
            lfo: LfoDriven::default(),
            idle: 0,
            key: None,
            is_auditioned: false,
            lock: StripLock::default(),
        };
        let quantum_seconds = QUANTUM as f32 / sample_rate;
        Self {
            sample_rate,
            bank,
            old_bank: None,
            is_of_old_bank: [false; MAX_VOICES],
            is_synth_of_old_bank: [false; MAX_SYNTH_VOICES],
            current: None,
            next: None,
            pass_number: 0,
            transport_tick: 0,
            frame: 0,
            cursor: 0,
            clock: 0,
            voices: vec![SampleVoice::default(); MAX_VOICES],
            synths: vec![SynthVoice::default(); MAX_SYNTH_VOICES],
            synth_samples: vec![None; MAX_SYNTH_VOICES],
            serial: 0,
            choke_groups: [None; MAX_TRACKS],
            channels: vec![channel; MAX_TRACKS],
            peaks: vec![0.0; MAX_TRACKS],
            strip_count: 0,
            input_left: vec![0.0; MAX_TRACKS * QUANTUM],
            input_right: vec![0.0; MAX_TRACKS * QUANTUM],
            returns: Returns::new(sample_rate),
            is_binaural: false,
            master: MasterBus::new(sample_rate),
            landing: Landing::new(sample_rate),
            master_current: MasterSettings::default(),
            master_target: MasterSettings::default(),
            host: HostMix::default(),
            surface: Surface::REST,
            mix_filter: MixFilter::new(sample_rate),
            cutoff_ratios: [1.0; HOST_TRACKS],
            keep: {
                let keep = |tau: f32| (-quantum_seconds / tau).exp();
                Keep { fx: keep(RAMP_FX), mix: keep(RAMP_MIX), lfo: keep(RAMP_LFO) }
            },
            idle_quanta: (IDLE_SECONDS / quantum_seconds).ceil() as u32,
            keymap: None,
            live: Vec::with_capacity(LIVE_NOTES_CAPACITY),
            live_next: 0,
            notes_out: Vec::with_capacity(NOTES_OUT_CAPACITY),
            held: vec![None; NOTE_COUNT],
            clock_out: ClockSender::new(),
        }
    }

    /// The output's sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Replace the sample bank. Voices whose sample is not the same in the
    /// new bank are released, and fade out from the old one; a synth voice goes
    /// on, its random wave read from the old one. The caller keeps a reference to the old bank while this one does (dropping the last
    /// one here would free memory on the audio thread).
    pub fn set_bank(&mut self, bank: Arc<SampleBank>) {
        let old = std::mem::replace(&mut self.bank, bank);
        let is_changed = |index: usize| {
            let buffer = |bank: &SampleBank| bank.get(index).map(|s| Arc::as_ptr(&s.buffer));
            buffer(&old) != buffer(&self.bank)
        };
        let mut is_old_heard = false;
        for (voice, is_of_old) in self.voices.iter_mut().zip(&mut self.is_of_old_bank).filter(|(v, _)| v.is_active()) {
            if *is_of_old {
                // Its bank is two banks back: its fade, 15 ms, is cut.
                voice.silence();
                continue;
            }
            if is_changed(voice.sample()) {
                voice.release(self.sample_rate);
                *is_of_old = true;
                is_old_heard = true;
            }
        }
        let synths = self.synths.iter().zip(&mut self.synth_samples).zip(&mut self.is_synth_of_old_bank);
        for ((_, sample), is_of_old) in synths.filter(|((synth, _), _)| synth.is_active()) {
            if *is_of_old {
                // Its bank is two banks back: without its random wave, it goes on.
                *sample = None;
            } else if sample.is_some_and(is_changed) {
                *is_of_old = true;
                is_old_heard = true;
            }
        }
        self.old_bank = is_old_heard.then_some(old);
    }

    /// Let the bank before go once no voice fades out from it.
    fn forget_old_bank(&mut self) {
        let is_heard = || {
            self.voices.iter().zip(&self.is_of_old_bank).any(|(v, is_of_old)| *is_of_old && v.is_active())
                || self.synths.iter().zip(&self.is_synth_of_old_bank).any(|(v, is_of_old)| *is_of_old && v.is_active())
        };
        if self.old_bank.is_some() && !is_heard() {
            self.old_bank = None;
        }
    }

    /// Master bus settings (reached through a 20 ms ramp).
    pub fn set_master(&mut self, settings: MasterSettings) {
        self.master_target = settings;
    }

    /// The master bus settings it is going to.
    #[must_use]
    pub fn master(&self) -> MasterSettings {
        self.master_target
    }

    /// The shared returns' settings (reached through a 20 ms ramp).
    pub fn set_returns(&mut self, settings: ReturnSettings) {
        self.returns.set_settings(settings);
    }

    /// The shared returns' settings.
    #[must_use]
    pub fn returns(&self) -> ReturnSettings {
        self.returns.settings()
    }

    /// Place the tracks round a listener on headphones, by their pan and
    /// their volume ([`Binaural`]), or pan them (reached through a short fade).
    pub fn set_binaural(&mut self, is_on: bool) {
        self.is_binaural = is_on;
    }

    /// The live mix, for the blocks to come.
    pub fn set_host_mix(&mut self, mix: HostMix) {
        // A ratio costs an `exp2`: computed only for a track that changed.
        for ((ratio, new), old) in self.cutoff_ratios.iter_mut().zip(&mix.tracks).zip(&self.host.tracks) {
            if new.cutoff_octaves != old.cutoff_octaves {
                *ratio = new.cutoff_octaves.exp2();
            }
        }
        self.host = mix;
    }

    /// The settings the strip of `track` goes to, the live mix's changes on
    /// top of the track's.
    fn host_target(
        host: &HostMix,
        cutoff_ratios: &[f32; HOST_TRACKS],
        channel: &Channel,
        track: usize,
    ) -> StripSettings {
        host.strip(&channel.target, track, cutoff_ratios.get(track).copied().unwrap_or(1.0))
    }

    /// Start playing `pass` from its first frame; its strip settings apply at once.
    pub fn play(&mut self, pass: Arc<Pass>) {
        self.pass_number = pass.number;
        self.load(pass, 0);
        self.next = None;
        if let Some(pass) = &self.current {
            self.clock_out.started(self.clock, pass);
        }
        self.settle_strips(self.strip_count);
    }

    /// The first `count` strips at their targets at once, as the live mix sets them.
    fn settle_strips(&mut self, count: usize) {
        for (track, channel) in self.channels[..count].iter_mut().enumerate() {
            channel.current = Self::host_target(&self.host, &self.cutoff_ratios, channel, track);
            channel.binaural.settle(self.is_binaural);
        }
    }

    /// The strips of `pass`, at once, when the transport is stopped (a
    /// playing pass keeps its own).
    fn take_strips_when_stopped(&mut self, pass: &Pass) {
        if self.current.is_some() {
            return;
        }
        self.take_strips(pass);
        self.settle_strips(pass.strips.len().min(MAX_TRACKS));
    }

    /// Start the events of `pass` now, outside the transport (auditioning a
    /// track or a note). When stopped, its strip settings apply at once;
    /// while playing, only those of a strip that is silent.
    /// The caller keeps a reference to `pass`, so none is dropped here.
    pub fn preview(&mut self, pass: &Pass) {
        self.take_strips_when_stopped(pass);
        self.open_silent_strips(pass);
        for event in &pass.events {
            self.start(event, &pass.patches, self.clock, 1.0, 1.0);
        }
    }

    /// The strips `pass` plays on that the pass playing silences (a track
    /// muted, or not soloed: at volume 0, without a note to be heard), at the settings of
    /// `pass` until the pass playing ends: what is auditioned is heard.
    fn open_silent_strips(&mut self, pass: &Pass) {
        let Some(playing) = &self.current else { return };
        for track in pass.events.iter().map(|event| event.sound.track()) {
            let (Some(channel), Some(settings)) = (self.channels.get_mut(track), pass.strips.get(track)) else {
                continue;
            };
            let is_played = |event: &Event| event.sound.track() == track && !event.is_key_only;
            if channel.target.volume == 0.0 && !playing.events.iter().any(is_played) {
                channel.target = *settings;
                channel.is_auditioned = true;
            }
        }
    }

    /// What MIDI keys play from now on ([`Self::trigger`]). When stopped,
    /// its strip settings apply at once. The caller keeps a reference to
    /// `keymap` (this drops the one it replaces).
    pub fn set_keymap(&mut self, keymap: Arc<KeyMap>) {
        self.take_strips_when_stopped(keymap.pass());
        self.keymap = Some(keymap);
    }

    /// Play key `key` of channel `channel` live at `velocity` (0–1),
    /// `offset` frames into the next rendered block, with the keymap the
    /// engine has then: nothing when no track has the note, or when the
    /// block already holds [`LIVE_NOTES_CAPACITY`] notes.
    pub fn trigger(&mut self, channel: u8, key: u8, velocity: f32, offset: u32) {
        if self.live.len() == self.live.capacity() {
            return;
        }
        // In the order they come: a note never starts before the one before it.
        let clock = (self.clock + u64::from(offset)).max(self.live.last().map_or(0, |n| n.clock));
        let note = MidiNote { channel, key };
        self.live.push(LiveNote { clock, note, velocity: velocity.clamp(0.0, 1.0) });
    }

    /// Frames rendered since the engine was made.
    #[must_use]
    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// Give the MIDI notes sent since the last call to `send`, in time
    /// order (a note-off before a note-on on the same frame), timed from
    /// clock frame `block_start` up to `block_frames` frames.
    pub fn take_notes(&mut self, block_start: u64, block_frames: usize, mut send: impl FnMut(BlockNote)) {
        self.notes_out.sort_unstable_by_key(|n| (n.clock, n.velocity.is_some()));
        let last = u32::try_from(block_frames.saturating_sub(1)).unwrap_or(u32::MAX);
        for note in self.notes_out.drain(..) {
            let frame = u32::try_from(note.clock.saturating_sub(block_start)).unwrap_or(u32::MAX).min(last);
            send(BlockNote { frame, note: note.note, velocity: note.velocity });
        }
    }

    /// Send the MIDI clock from now on (or stop sending it): a pulse 24
    /// times a beat while a pass plays, Start, Continue and Stop with the transport.
    pub fn set_clock_out(&mut self, on: bool) {
        self.clock_out.set_enabled(on);
    }

    /// Give the MIDI clock messages sent since the last call to `send`, in
    /// time order, timed from clock frame `block_start` up to `block_frames` frames.
    pub fn take_clock(&mut self, block_start: u64, block_frames: usize, send: impl FnMut(BlockClock)) {
        self.clock_out.take(block_start, block_frames, send);
    }

    /// Send `event`'s MIDI note at clock frame `now`, ended its `note_frames`
    /// later; a note still sounding is ended first. A note of a track the
    /// host mutes, or too quiet to be a MIDI note, is not sent, nor a second
    /// one on the same channel, key and frame.
    fn send_note(&mut self, event: &Event, now: u64) {
        let Some(note) = event.note else { return };
        let velocity = event.velocity.clamp(0.0, 1.0);
        if host_muted(self.host.muted, event.sound.track()) || midi_velocity(velocity).is_none() {
            return;
        }
        let Some(index) = note.index() else { return };
        match self.held[index] {
            Some(Held { on, .. }) if on == now => return,
            Some(Held { off, .. }) => {
                push_note_out(&mut self.notes_out, NoteOut { clock: off.min(now), note, velocity: None })
            }
            None => {}
        }
        self.held[index] = Some(Held { note, on: now, off: now + event.note_frames });
        push_note_out(&mut self.notes_out, NoteOut { clock: now, note, velocity: Some(velocity) });
    }

    /// End the MIDI notes due before clock frame `until` (all of them with `None`).
    fn end_notes(&mut self, until: Option<u64>) {
        for slot in &mut self.held {
            let Some(Held { note, off, .. }) = *slot else { continue };
            if until.is_none_or(|until| off < until) {
                *slot = None;
                let clock = until.map_or(self.clock, |_| off);
                push_note_out(&mut self.notes_out, NoteOut { clock, note, velocity: None });
            }
        }
    }

    /// Swap the playing pass for `pass`, a rebuild of the same index (the
    /// pattern was edited): playback goes on from the same place of the
    /// pattern with the new events still ahead; the queued pass, built from the old pattern, is
    /// dropped so the next one is requested again.
    pub fn replace(&mut self, pass: Arc<Pass>) {
        let Some(current) = self.current.as_ref().filter(|_| pass.number == self.pass_number) else { return };
        let frame = pass.frame_going_on(current, self.frame);
        self.next = None;
        self.load(pass, frame);
    }

    /// Pass to play after the current one, if it is the next index.
    pub fn queue(&mut self, pass: Arc<Pass>) {
        if self.current.is_some() && pass.number == self.pass_number + 1 {
            self.next = Some(pass);
        }
    }

    /// Stop the transport; playing voices are released, effect tails ring out.
    pub fn stop(&mut self) {
        if self.current.is_some() {
            self.clock_out.stopped(self.clock);
        }
        self.current = None;
        self.next = None;
        for voice in &mut self.voices {
            voice.release(self.sample_rate);
        }
        let now = self.seconds(self.clock);
        for synth in &mut self.synths {
            synth.release_at(now);
        }
        self.end_notes(None);
    }

    /// Cut every sound now (a PANIC), without touching the pass: the sample
    /// and synth voices stop, the live notes queued wait no more, the MIDI
    /// notes held are ended, and the strips, the returns and the master bus
    /// forget what they hold, the tails of the echoes and reverbs included.
    pub fn panic(&mut self) {
        for voice in &mut self.voices {
            voice.silence();
        }
        for synth in &mut self.synths {
            synth.silence();
        }
        self.end_notes(None);
        self.live.clear();
        self.live_next = 0;
        // A strip idle holds nothing: it has been silent for longer than its delay.
        let idle_quanta = self.idle_quanta;
        for channel in self.channels[..self.strip_count].iter_mut().filter(|c| c.idle <= idle_quanta) {
            channel.strip.silence();
            channel.binaural.silence();
        }
        self.returns.silence();
        self.landing.start();
        // The bus's low cut would turn the drop to silence into a thump.
        self.mix_filter.clear();
        self.master.clear();
    }

    /// Whether a pass is playing.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.current.is_some()
    }

    /// Where playback is: the pass and its frame; `None` when stopped.
    #[must_use]
    pub fn position(&self) -> Option<Position> {
        let pass = self.current.as_ref()?;
        Some(Position { pass: self.pass_number, frame: self.frame, frames: pass.frames })
    }

    /// The build of the pass playing ([`Pass::build`]; 0 when stopped).
    #[must_use]
    pub(crate) fn playing_build(&self) -> u64 {
        self.current.as_ref().map_or(0, |pass| pass.build)
    }

    /// Index of the pass the engine needs next, if it has none queued.
    #[must_use]
    pub fn wants_pass(&self) -> Option<u64> {
        (self.current.is_some() && self.next.is_none()).then_some(self.pass_number + 1)
    }

    /// Per-track peak of the last rendered quantum (0–1), for VU meters.
    #[must_use]
    pub fn peaks(&self) -> &[f32] {
        &self.peaks
    }

    fn seconds(&self, clock: u64) -> f64 {
        clock as f64 / f64::from(self.sample_rate)
    }

    /// The targets, sidechain keys and LFO flags of the strips of `pass`.
    /// A strip past them (a track removed) keeps its own: it has no input
    /// left, so nothing is heard of it.
    fn take_strips(&mut self, pass: &Pass) {
        self.strip_count = self.strip_count.max(pass.strips.len()).min(MAX_TRACKS);
        for (track, (channel, settings)) in self.channels.iter_mut().zip(&pass.strips).enumerate() {
            channel.target = *settings;
            channel.key = pass.keys.get(track).copied().flatten();
            channel.is_auditioned = false;
            channel.lfo = LfoDriven::default();
            channel.lock = StripLock::default();
        }
    }

    /// Play `pass` from its frame `frame`: its strips go to their settings
    /// there, moved by its LFOs already.
    fn load(&mut self, pass: Arc<Pass>, frame: u64) {
        self.take_strips(&pass);
        for lfo in pass.lfos.iter().filter(|l| l.track < MAX_TRACKS) {
            self.channels[lfo.track].lfo = LfoDriven {
                volume: !lfo.volume.is_empty(),
                pan: !lfo.pan.is_empty(),
                cutoff: !lfo.cutoff.is_empty(),
                q: !lfo.q.is_empty(),
            };
        }
        self.returns.follow_tempo(pass.frames, pass.ticks);
        self.transport_tick = pass.transport_tick;
        self.frame = frame;
        self.cursor = pass.events.partition_point(|e| e.frame < frame);
        self.clock_out.seek(&pass, frame);
        self.current = Some(pass);
        self.apply_lfos();
    }
}

mod clock_out;
mod follow;
mod host;
mod landing;
mod render;
mod returns;
#[cfg(test)]
mod tests;

pub use follow::SEEK_TOLERANCE_FRAMES;
pub use host::{EVERY_TRACK, HOST_TRACKS, HostMix, HostTrack, HostTransport, Surface, host_muted};
