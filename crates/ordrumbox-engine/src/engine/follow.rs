//! Keeping to a transport followed (a MIDI clock's). The clock and the
//! callbacks come a little early or late: a small drift is made up little by
//! little and no note is lost or played twice; a larger one is a jump.

use ordrumbox_core::steps::TICK;

use super::Engine;
use crate::pass::Pass;

/// Frames playback may drift from the transport followed before it moves.
pub const SEEK_TOLERANCE_FRAMES: u64 = 32;
/// The most a clock's jitter moves the transport, in seconds: past it, the transport jumped.
const JITTER_SECONDS: f64 = 0.02;
/// The time over which a drift within [`JITTER_SECONDS`] is made up, in seconds.
const CATCH_UP_SECONDS: f64 = 0.1;

impl Pass {
    /// The frame of this pass, started at tick `start` of the transport
    /// followed, that falls on beat `beat`: before 0 or past its end when it
    /// is in another pass; `None` for a beat that is none or an empty pass.
    fn frame_of_beat(&self, start: u64, beat: f64) -> Option<f64> {
        if !beat.is_finite() || self.ticks == 0 {
            return None;
        }
        let ticks = beat * f64::from(TICK) - start as f64;
        Some(ticks / f64::from(self.ticks) * self.frames as f64)
    }

    /// Whether beat `beat` of the transport followed falls in this pass.
    pub(crate) fn holds_beat(&self, beat: f64) -> bool {
        self.frame_of_beat(self.transport_tick, beat).is_some_and(|frame| (0.0..self.frames as f64).contains(&frame))
    }
}

impl Engine {
    /// Keep playback on beat `beat` of the transport followed, at the start
    /// of a block of `block_frames`: a small drift is made up over the blocks
    /// to come, each note still played once; a larger one inside the playing
    /// pass moves playback there. False when stopped or when the transport is
    /// in another pass (the controller posts that one).
    pub fn follow(&mut self, beat: f64, block_frames: usize) -> bool {
        let Some(pass) = &self.current else { return false };
        let Some(target) = pass.frame_of_beat(self.transport_tick, beat) else { return false };
        let (rate, last) = (f64::from(self.sample_rate), pass.frames.saturating_sub(1));
        let drift = target - self.frame as f64;
        if drift.abs() <= SEEK_TOLERANCE_FRAMES as f64 {
            return true;
        }
        if drift.abs() <= JITTER_SECONDS * rate {
            let share = (block_frames as f64 / (CATCH_UP_SECONDS * rate)).min(1.0);
            // The next event and the next pulse stay the next ones: those
            // passed over sound now, those gone back over do not again.
            self.frame = ((self.frame as f64 + drift * share).round().max(0.0) as u64).min(last);
            return true;
        }
        if !(0.0..=pass.frames as f64).contains(&target) {
            return false;
        }
        let frame = (target.round() as u64).min(last);
        self.cursor = pass.events.partition_point(|e| e.frame < frame);
        self.frame = frame;
        self.clock_out.seek(pass, frame);
        true
    }
}
