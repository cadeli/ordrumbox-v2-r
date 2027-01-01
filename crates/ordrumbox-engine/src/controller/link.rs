//! What the two sides share: the inbox the controller posts into, the scope and
//! the published position.

use crate::engine::{HostMix, HostTransport, Position};
use crate::kit::SampleBank;
use crate::pass::{KeyMap, Pass};
use ordrumbox_dsp::{MasterSettings, ReturnSettings};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering, fence};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

/// What the UI side tells the transport to do.
#[derive(Debug)]
pub(super) enum Command {
    /// Start playing this pass.
    Play(Arc<Pass>),
    /// A rebuild of the playing pass.
    Replace(Arc<Pass>),
    Stop,
}

/// What the UI side posted and the audio side has not taken yet: the
/// latest of each kind (a newer post replaces an older one).
#[derive(Debug, Default)]
pub(super) struct Inbox {
    pub(super) command: Option<Command>,
    /// The pass to play after the current one.
    pub(super) next: Option<Arc<Pass>>,
    pub(super) bank: Option<Arc<SampleBank>>,
    pub(super) master: Option<MasterSettings>,
    pub(super) returns: Option<ReturnSettings>,
    pub(super) is_binaural: Option<bool>,
    pub(super) is_low_cpu: Option<bool>,
    /// A live mix on top of the tracks' (a MIDI controller's knobs).
    pub(super) mix: Option<HostMix>,
    pub(super) preview: Option<Arc<Pass>>,
    pub(super) keymap: Option<Arc<KeyMap>>,
    /// Under a stopped transport followed: the pass it would start in, for the
    /// engine to start on the block it starts ([`crate::Controller::update`]).
    pub(super) cue: Option<Arc<Pass>>,
    /// Cut every sound now (a PANIC), once taken.
    pub(super) panic: bool,
}

impl Inbox {
    /// `pass`, the pass playing built again, or the one a Play not taken yet
    /// starts with. Should the engine have taken that Play meanwhile, the
    /// rebuild replaces the pass it plays (only the controller posts, so no
    /// other Play appears). The next pass, built before, is dropped.
    pub(super) fn post_rebuilt(&mut self, pass: Arc<Pass>) {
        let is_play_waiting = matches!(self.command, Some(Command::Play(_)));
        self.command = Some(if is_play_waiting { Command::Play(pass) } else { Command::Replace(pass) });
        self.next = None;
    }
}

/// Samples the scope keeps.
pub const SCOPE_SAMPLE_COUNT: usize = 4096;

/// The last samples played, mono, as a ring (the analyser's input).
#[derive(Debug)]
pub(super) struct Scope {
    pub(super) samples: Vec<f32>,
    /// Where the next sample goes.
    pub(super) at: usize,
}

impl Default for Scope {
    fn default() -> Self {
        Self { samples: vec![0.0; SCOPE_SAMPLE_COUNT], at: 0 }
    }
}

impl Scope {
    /// Write the mono mix of `left` and `right` after the samples already
    /// there: up to the ring's end, then from its start. Of a block longer
    /// than the ring, its last [`SCOPE_SAMPLE_COUNT`] samples stay.
    pub(super) fn push(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        let skip = frames.saturating_sub(SCOPE_SAMPLE_COUNT);
        let (left, right) = (&left[skip..frames], &right[skip..frames]);
        let at = (self.at + skip) % SCOPE_SAMPLE_COUNT;
        let head = left.len().min(SCOPE_SAMPLE_COUNT - at);
        let (head_l, tail_l) = left.split_at(head);
        let (head_r, tail_r) = right.split_at(head);
        let (start, end) = self.samples.split_at_mut(at);
        mix_into(&mut end[..head], head_l, head_r);
        mix_into(&mut start[..tail_l.len()], tail_l, tail_r);
        self.at = (at + left.len()) % SCOPE_SAMPLE_COUNT;
    }
}

/// `out` set to the mean of `left` and `right`, sample by sample.
fn mix_into(out: &mut [f32], left: &[f32], right: &[f32]) {
    for ((sample, l), r) in out.iter_mut().zip(left).zip(right) {
        *sample = (l + r) * 0.5;
    }
}

/// What the engine publishes after each callback, read as one snapshot: a
/// seqlock, odd `seq` while the audio side writes. The audio side never waits;
/// the UI reads again when a write was under way.
#[derive(Debug, Default)]
pub(super) struct Published {
    pub(super) seq: AtomicU64,
    pub(super) playing: AtomicBool,
    pub(super) pass: AtomicU64,
    pub(super) frame: AtomicU64,
    pub(super) frames: AtomicU64,
    /// The build of that pass ([`Pass::build`]).
    pub(super) build: AtomicU64,
    /// Pass index the engine needs, plus one (0: none).
    pub(super) wants: AtomicU64,
    /// Whether the last callback followed a transport (a MIDI clock's), and that transport.
    pub(super) synced: AtomicBool,
    pub(super) host_playing: AtomicBool,
    pub(super) host_bpm: AtomicU64,
    pub(super) host_beat: AtomicU64,
    /// The host was in a pass the engine does not play.
    pub(super) lost: AtomicBool,
}

/// One callback's published state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Snapshot {
    /// `None` when stopped.
    pub(super) position: Option<Position>,
    /// The build of the pass playing ([`Pass::build`]; 0 when stopped).
    pub(super) build: u64,
    /// The pass the engine needs, if any.
    pub(super) wants: Option<u64>,
    /// The host's transport, when the callback followed one.
    pub(super) host: Option<HostTransport>,
    /// The host was in a pass the engine does not play.
    pub(super) lost: bool,
}

impl Published {
    /// Audio side, the only writer.
    pub(super) fn write(&self, snapshot: Snapshot) {
        let Snapshot { position, build, wants, host, lost } = snapshot;
        let seq = self.seq.load(Ordering::Relaxed);
        self.seq.store(seq + 1, Ordering::Relaxed);
        fence(Ordering::Release);
        self.playing.store(position.is_some(), Ordering::Relaxed);
        if let Some(Position { pass, frame, frames }) = position {
            self.pass.store(pass, Ordering::Relaxed);
            self.frame.store(frame, Ordering::Relaxed);
            self.frames.store(frames, Ordering::Relaxed);
        }
        self.build.store(build, Ordering::Relaxed);
        self.wants.store(wants.map_or(0, |n| n + 1), Ordering::Relaxed);
        self.synced.store(host.is_some(), Ordering::Relaxed);
        if let Some(HostTransport { playing, bpm, beat }) = host {
            self.host_playing.store(playing, Ordering::Relaxed);
            self.host_bpm.store(bpm.to_bits(), Ordering::Relaxed);
            self.host_beat.store(beat.to_bits(), Ordering::Relaxed);
        }
        self.lost.store(lost, Ordering::Relaxed);
        self.seq.store(seq + 2, Ordering::Release);
    }

    /// What one callback published.
    pub(super) fn read(&self) -> Snapshot {
        loop {
            let before = self.seq.load(Ordering::Acquire);
            if before.is_multiple_of(2) {
                let playing = self.playing.load(Ordering::Relaxed);
                let position = Position {
                    pass: self.pass.load(Ordering::Relaxed),
                    frame: self.frame.load(Ordering::Relaxed),
                    frames: self.frames.load(Ordering::Relaxed),
                };
                let build = self.build.load(Ordering::Relaxed);
                let wants = self.wants.load(Ordering::Relaxed).checked_sub(1);
                let host = self.synced.load(Ordering::Relaxed).then(|| HostTransport {
                    playing: self.host_playing.load(Ordering::Relaxed),
                    bpm: f64::from_bits(self.host_bpm.load(Ordering::Relaxed)),
                    beat: f64::from_bits(self.host_beat.load(Ordering::Relaxed)),
                });
                let lost = self.lost.load(Ordering::Relaxed);
                fence(Ordering::Acquire);
                if self.seq.load(Ordering::Relaxed) == before {
                    return Snapshot { position: playing.then_some(position), build, wants, host, lost };
                }
            }
            std::hint::spin_loop();
        }
    }
}

/// State shared by both sides.
#[derive(Debug, Default)]
pub(super) struct Link {
    pub(super) inbox: Mutex<Inbox>,
    /// Copied from the audio side's own ring when it can take the lock.
    pub(super) scope: Mutex<Scope>,
    pub(super) levels: Mutex<Vec<f32>>,
    pub(super) published: Published,
}

/// The lock, whether or not a thread panicked holding it: the values it
/// guards are plain data, valid at any time.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The lock if it is free (the audio side never waits), poisoned or not.
pub(super) fn try_lock<T>(mutex: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match mutex.try_lock() {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Drop the references only `list` still holds.
pub(super) fn release<T>(list: &mut VecDeque<Arc<T>>) {
    list.retain(|item| Arc::strong_count(item) > 1);
}

/// Drop the references only `list` still holds, but the newest: the next
/// pass follows it, the engine plays the last keymap.
pub(super) fn release_but_newest<T>(list: &mut VecDeque<Arc<T>>) {
    let newest = list.pop_back();
    release(list);
    list.extend(newest);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scope_ring_wraps_as_one_sample_at_a_time_would() {
        let (mut ring, mut reference) = (Scope::default(), Scope::default());
        let mut next = 0.0_f32;
        for frames in [100, SCOPE_SAMPLE_COUNT - 50, 3, SCOPE_SAMPLE_COUNT, 0, SCOPE_SAMPLE_COUNT * 2 + 7, 1] {
            let left: Vec<f32> = (0..frames).map(|i| next + i as f32).collect();
            let right: Vec<f32> = left.iter().map(|l| -l * 0.5).collect();
            next += frames as f32;
            ring.push(&left, &right);
            for (l, r) in left.iter().zip(&right) {
                reference.samples[reference.at] = (l + r) * 0.5;
                reference.at = (reference.at + 1) % SCOPE_SAMPLE_COUNT;
            }
            assert_eq!(ring.at, reference.at, "after {frames}");
            assert_eq!(ring.samples, reference.samples, "after {frames}");
        }
    }
}
