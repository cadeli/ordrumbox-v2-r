//! The audio-callback side of playback.

use super::link::{Command, Inbox, Link, Scope, Snapshot, try_lock};
use crate::engine::{Engine, HostMix, HostTransport};
use crate::midi::BlockNote;
use crate::midi_clock::BlockClock;
use crate::pass::Pass;
use ordrumbox_dsp::{MasterSettings, ReturnSettings};
use std::sync::Arc;

/// The audio-callback side: owns the [`Engine`].
#[derive(Debug)]
pub struct AudioSide {
    pub(super) engine: Engine,
    pub(super) link: Arc<Link>,
    /// The scope ring, written every callback whatever the UI holds.
    pub(super) scope: Scope,
    /// The engine's clock at the start of the block being rendered (MIDI notes are timed from it).
    pub(super) block_start: u64,
    /// Frames in that block.
    pub(super) block_frames: usize,
}

impl AudioSide {
    /// The output's sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> f32 {
        self.engine.sample_rate()
    }

    /// The live mix for the blocks to come ([`Engine::set_host_mix`]).
    pub fn set_host_mix(&mut self, mix: HostMix) {
        self.engine.set_host_mix(mix);
    }

    /// The master bus and the returns set before anything plays ([`Engine::settle_output`]).
    pub fn settle_output(&mut self, master: MasterSettings, returns: ReturnSettings) {
        self.engine.settle_output(master, returns);
    }

    /// Play MIDI key `key` of channel `channel` at `velocity` (0–1),
    /// `offset` frames into the next block: the track of the pattern that
    /// has the note, at its pitch ([`crate::midi`]). Called before rendering the block.
    pub fn trigger(&mut self, channel: u8, key: u8, velocity: f32, offset: u32) {
        self.engine.trigger(channel, key, velocity, offset);
    }

    /// The MIDI notes the block just rendered sent, in time order, on the
    /// GM drum channel, each track on its key ([`crate::midi`]).
    pub fn take_notes(&mut self, send: impl FnMut(BlockNote)) {
        self.engine.take_notes(self.block_start, self.block_frames, send);
    }

    /// The MIDI clock the block just rendered sent ([`Self::set_clock_out`]), in time order.
    pub fn take_clock(&mut self, send: impl FnMut(BlockClock)) {
        self.engine.take_clock(self.block_start, self.block_frames, send);
    }

    /// Send the MIDI clock from now on (or stop sending it).
    pub fn set_clock_out(&mut self, on: bool) {
        self.engine.set_clock_out(on);
    }

    /// Frames the mix comes out late by ([`Engine::latency_frames`]).
    #[must_use]
    pub fn latency_frames(&self) -> usize {
        self.engine.latency_frames()
    }

    /// Render one callback's worth of stereo frames.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.render_split(left, right, no_split);
    }

    /// [`Self::render`], the tracks the mix splits given to `aux` instead of
    /// the mix ([`Engine::render_split`]).
    pub fn render_split(&mut self, left: &mut [f32], right: &mut [f32], aux: impl FnMut(usize, usize, &[f32], &[f32])) {
        (self.block_start, self.block_frames) = (self.engine.clock(), left.len().min(right.len()));
        self.take_inbox(None);
        self.engine.render_split(left, right, aux);
        self.publish(left, right, None, false);
    }

    /// Render one block following a transport (a MIDI clock's): the engine
    /// stops when it stops, and keeps to its position inside the pass it
    /// plays. When the transport is in another pass, it says so, and the
    /// controller posts that pass ([`crate::Controller::update`]).
    pub fn render_synced(&mut self, left: &mut [f32], right: &mut [f32], host: HostTransport) {
        (self.block_start, self.block_frames) = (self.engine.clock(), left.len().min(right.len()));
        self.take_inbox(Some(host));
        let lost = self.follow(host);
        self.engine.render_split(left, right, no_split);
        self.publish(left, right, Some(host), lost);
    }

    /// Keep to the transport followed: stop with it, or move to its position
    /// in the pass playing. True when it is in another pass (or none plays).
    pub(super) fn follow(&mut self, host: HostTransport) -> bool {
        if host.rolling() {
            return !self.engine.follow(host.beat, self.block_frames);
        }
        if self.engine.is_playing() {
            self.engine.stop();
        }
        false
    }

    /// Take what the controller posted, if the lock is free; `host`, the
    /// transport the engine follows, if any.
    fn take_inbox(&mut self, host: Option<HostTransport>) {
        let Some(posted) = try_lock(&self.link.inbox).map(|mut inbox| inbox.take_for(&self.engine, host)) else {
            return;
        };
        // The lock is let go: a PANIC, which clears every strip, does not make the UI wait.
        apply(&mut self.engine, posted);
    }

    /// Publish levels, scope and position after rendering `left` and `right`.
    pub(super) fn publish(&mut self, left: &[f32], right: &[f32], host: Option<HostTransport>, lost: bool) {
        // Both hold MAX_TRACKS values from the start: nothing to allocate.
        if let Some(mut levels) = try_lock(&self.link.levels) {
            for (level, peak) in levels.iter_mut().zip(self.engine.peaks()) {
                *level = *peak;
            }
        }
        self.scope.push(left, right);
        if let Some(mut scope) = try_lock(&self.link.scope) {
            scope.samples.copy_from_slice(&self.scope.samples);
            scope.at = self.scope.at;
        }
        self.link.published.write(self.snapshot(host, lost));
    }

    /// What the engine publishes now.
    pub(super) fn snapshot(&self, host: Option<HostTransport>, lost: bool) -> Snapshot {
        let (position, build) = (self.engine.position(), self.engine.playing_build());
        Snapshot { position, build, wants: self.engine.wants_pass(), host, lost }
    }
}

impl Inbox {
    /// All that was posted, but the cue, which waits here until the
    /// transport followed (`host`) starts in its pass and `engine` is stopped.
    fn take_for(&mut self, engine: &Engine, host: Option<HostTransport>) -> Self {
        let mut posted = std::mem::take(self);
        let is_playing = match posted.command {
            Some(Command::Play(_)) => true,
            Some(Command::Stop) => false,
            Some(Command::Replace(_)) | None => engine.is_playing(),
        };
        let starts =
            |cue: &Arc<Pass>| host.is_some_and(|host| host.rolling() && !is_playing && cue.holds_beat(host.beat));
        if !posted.cue.as_ref().is_some_and(starts) {
            self.cue = posted.cue.take();
        }
        posted
    }
}

/// What the controller posted, given to `engine`; every pass and bank in it
/// is moved or dropped with the controller keeping its own reference.
fn apply(engine: &mut Engine, posted: Inbox) {
    let Inbox { command, next, bank, master, returns, is_binaural, is_low_cpu, mix, preview, keymap, cue, panic } =
        posted;
    // Before the commands: a Play posted after the PANIC starts again.
    if panic {
        engine.panic();
    }
    if let Some(bank) = bank {
        engine.set_bank(bank);
    }
    if let Some(master) = master {
        engine.set_master(master);
    }
    if let Some(returns) = returns {
        engine.set_returns(returns);
    }
    if let Some(is_binaural) = is_binaural {
        engine.set_binaural(is_binaural);
    }
    if let Some(is_low_cpu) = is_low_cpu {
        engine.set_low_cpu(is_low_cpu);
    }
    if let Some(mix) = mix {
        engine.set_host_mix(mix);
    }
    match command {
        Some(Command::Play(pass)) => engine.play(pass),
        Some(Command::Replace(pass)) => engine.replace(pass),
        Some(Command::Stop) => engine.stop(),
        None => {}
    }
    if let Some(next) = next {
        engine.queue(next);
    }
    if let Some(preview) = preview {
        engine.preview(&preview);
    }
    if let Some(keymap) = keymap {
        engine.set_keymap(keymap);
    }
    if let Some(cue) = cue {
        engine.play(cue);
    }
}

/// The `aux` of a render that splits no track off the mix.
fn no_split(_: usize, _: usize, _: &[f32], _: &[f32]) {}
