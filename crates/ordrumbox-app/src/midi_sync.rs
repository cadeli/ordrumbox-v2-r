//! The MIDI clock followed: the MIDI thread feeds a [`ClockFollower`] with the
//! pulses, starts and stops of the input; the audio callback asks it where
//! the transport is and renders to it ([`AudioSide::render_synced`]). Both
//! hold the same [`Clock`]. The callback only `try_lock`s: a pulse being
//! written is a block that goes on from the last transport.
//!
//! [`AudioSide::render_synced`]: ordrumbox_engine::AudioSide::render_synced

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::Instant;

use ordrumbox_core::song::DEFAULT_BPM;
use ordrumbox_engine::{ClockFollower, ClockMessage, HostTransport};

/// What the machine whose clock is followed did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockRun {
    /// It started, or continued.
    Started,
    Stopped,
}

/// The clock of the MIDI input, as the MIDI thread, the audio callback and
/// the UI thread share it.
#[derive(Debug)]
pub struct Clock {
    /// The transport follows the clock of the input.
    is_following: AtomicBool,
    follower: Mutex<ClockFollower>,
    /// The instant both threads time the pulses from.
    epoch: Instant,
}

impl Default for Clock {
    fn default() -> Self {
        Self { is_following: AtomicBool::new(false), follower: Mutex::new(ClockFollower::new()), epoch: Instant::now() }
    }
}

impl Clock {
    /// Seconds since the clock was made, which both threads time the pulses by.
    fn seconds(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    /// Follow the clock of the input, or do not any more; either way from a
    /// fresh follower. Changed under the follower's lock, so that no message
    /// checked before the change reaches the follower after it ([`Self::input`]).
    pub fn set_following(&self, on: bool) {
        let mut follower = self.lock();
        self.is_following.store(on, Ordering::Relaxed);
        *follower = ClockFollower::new();
    }

    pub fn is_following(&self) -> bool {
        self.is_following.load(Ordering::Relaxed)
    }

    fn lock(&self) -> MutexGuard<'_, ClockFollower> {
        self.follower.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A timing message came from the input (MIDI thread): a start or a stop,
    /// which the UI is told; none for the others, or when the clock is not followed.
    pub fn input(&self, message: ClockMessage) -> Option<ClockRun> {
        let mut follower = self.lock();
        if !self.is_following() {
            return None;
        }
        follower.message(message, self.seconds());
        drop(follower);
        match message {
            ClockMessage::Start | ClockMessage::Continue => Some(ClockRun::Started),
            ClockMessage::Stop => Some(ClockRun::Stopped),
            ClockMessage::Pulse | ClockMessage::Position(_) => None,
        }
    }

    /// The transport `ahead` seconds from now (audio callback); `None` while
    /// the MIDI thread holds the follower.
    pub fn transport(&self, ahead: f64) -> Option<HostTransport> {
        let mut follower = match self.follower.try_lock() {
            Ok(follower) => follower,
            Err(TryLockError::WouldBlock) => return None,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        };
        Some(
            // The tempo until two pulses have given one.
            follower.transport(self.seconds() + ahead, DEFAULT_BPM),
        )
    }
}
