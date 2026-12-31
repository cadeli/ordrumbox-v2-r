//! The limiter at the end of the master bus: it reads the sound a little
//! ahead, so that its gain is down by the time a peak comes out. The sound
//! leaves it late by that much ([`Limiter::latency_frames`]).

use super::MasterSettings;
use crate::{db_to_gain, is_on, pole_step};

/// How far ahead it reads: the time its gain takes to come down.
const LOOKAHEAD_SECONDS: f64 = 0.0015;
/// Time constant of the gain's way back up.
const RELEASE_SECONDS: f64 = 0.06;

/// The levels of the limiter for one block, linear.
#[derive(Debug, Clone, Copy)]
pub(super) struct Limits {
    /// The level the gain holds the peaks under: none when it is off.
    ceiling: f64,
    /// The level nothing goes over, the limiter on or off.
    clip: f64,
}

impl Limits {
    /// The levels of `s`, already clamped. Switched off, the limiter still
    /// holds the sound as long, so that the mix keeps its latency, and clips at
    /// full scale as a sound card would.
    pub(super) fn new(s: &MasterSettings) -> Self {
        if is_on(s.limiter_on) {
            Self::under(db_to_gain(f64::from(s.ceiling)))
        } else {
            Self { ceiling: f64::INFINITY, clip: 1.0 }
        }
    }

    /// Held under `ceiling`.
    const fn under(ceiling: f64) -> Self {
        Self { ceiling, clip: ceiling }
    }
}

/// The state of the limiter. A pair is `[left, right]`.
#[derive(Debug, Clone)]
pub(super) struct Limiter {
    /// The sound of the last [`Self::latency_frames`] frames, the oldest at `index`.
    held: Vec<[f64; 2]>,
    /// The gain asked for at each of those frames, and the sum of them.
    gains: Vec<f64>,
    gain_sum: f64,
    index: usize,
    /// The last three frames read, the newest first.
    read: [[f64; 2]; 3],
    lowest: SlidingMin,
    /// The gain asked for, back up slowly.
    gain: f64,
    release: f64,
}

impl Limiter {
    /// A silent limiter at `sample_rate` (allocates what it holds of the sound).
    pub(super) fn new(sample_rate: f64) -> Self {
        // A few hundred frames at most: the cast is exact.
        let frames = (LOOKAHEAD_SECONDS * sample_rate).round().max(1.0) as usize;
        Self {
            held: vec![[0.0; 2]; frames],
            gains: vec![1.0; frames],
            gain_sum: frames as f64,
            index: 0,
            read: [[0.0; 2]; 3],
            lowest: SlidingMin::new(frames),
            gain: 1.0,
            release: pole_step(RELEASE_SECONDS, sample_rate),
        }
    }

    /// Frames the sound is late by, coming out.
    pub(super) fn latency_frames(&self) -> usize {
        self.held.len()
    }

    /// Forget the sound held, and the gain it asked for.
    pub(super) fn clear(&mut self) {
        self.held.fill([0.0; 2]);
        self.gains.fill(1.0);
        self.gain_sum = self.gains.len() as f64;
        self.read = [[0.0; 2]; 3];
        self.lowest.clear();
        self.gain = 1.0;
    }

    /// Take the frame `x` (finite), and give the one [`Self::latency_frames`] before
    /// it, held within `limits` either side of 0.
    #[inline]
    pub(super) fn process(&mut self, x: [f64; 2], limits: &Limits) -> [f64; 2] {
        let Limits { ceiling, clip } = *limits;
        let peak = self.peak_before(x);
        let asked = if peak > ceiling { ceiling / peak } else { 1.0 };
        // Down for as long as the peak is within the frames held, then up.
        let lowest = self.lowest.push(asked);
        self.gain = if lowest < self.gain { lowest } else { self.gain + self.release * (lowest - self.gain) };
        // The mean over the frames held: the gain slides down to the peak, where a step would click.
        let oldest = std::mem::replace(&mut self.gains[self.index], self.gain);
        self.gain_sum += self.gain - oldest;
        let gain = self.gain_sum / self.gains.len() as f64;
        let out = std::mem::replace(&mut self.held[self.index], x);
        self.index += 1;
        if self.index >= self.held.len() {
            self.index = 0;
        }
        out.map(|side| (side * gain).clamp(-clip, clip))
    }

    /// The peak of the frame before `x`, and of the wave halfway between it
    /// and the one before (a cubic through the four frames around): a
    /// converter plays what is between the frames too.
    #[inline]
    fn peak_before(&mut self, x: [f64; 2]) -> f64 {
        let [newest, middle, oldest] = self.read;
        self.read = [x, newest, middle];
        let mut peak = 0.0_f64;
        for side in 0..2 {
            let halfway = (9.0 * (newest[side] + middle[side]) - x[side] - oldest[side]) / 16.0;
            peak = peak.max(newest[side].abs()).max(halfway.abs());
        }
        peak
    }
}

/// The lowest of the last values given, over a window: only those that can
/// still be the lowest are kept, in order, so that the lowest is the first.
#[derive(Debug, Clone)]
struct SlidingMin {
    /// The values kept, each with the frame it came at, in a ring.
    kept: Vec<(u64, f64)>,
    first: usize,
    count: usize,
    frame: u64,
}

impl SlidingMin {
    /// Over the last `window` values.
    fn new(window: usize) -> Self {
        Self { kept: vec![(0, 1.0); window], first: 0, count: 0, frame: 0 }
    }

    fn clear(&mut self) {
        self.count = 0;
    }

    /// The place in the ring of the value `offset` after the first.
    #[inline]
    fn place(&self, offset: usize) -> usize {
        let place = self.first + offset;
        if place >= self.kept.len() { place - self.kept.len() } else { place }
    }

    /// Add `value`; the lowest over the window, itself included.
    #[inline]
    fn push(&mut self, value: f64) -> f64 {
        if self.count > 0 && self.kept[self.first].0 + self.kept.len() as u64 <= self.frame {
            self.first = self.place(1);
            self.count -= 1;
        }
        while self.count > 0 && self.kept[self.place(self.count - 1)].1 >= value {
            self.count -= 1;
        }
        let place = self.place(self.count);
        self.kept[place] = (self.frame, value);
        self.count += 1;
        self.frame += 1;
        self.kept[self.first].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// `input`, both sides alike, through a fresh limiter, its latency taken off.
    fn limited(input: &[f64], ceiling: f64) -> Vec<f64> {
        let mut limiter = Limiter::new(RATE);
        let late = limiter.latency_frames();
        let tail = std::iter::repeat_n(0.0, late);
        let out = input.iter().copied().chain(tail).map(|x| limiter.process([x; 2], &Limits::under(ceiling))[0]);
        out.skip(late).collect()
    }

    fn sine(hz: f64, peak: f64, frames: i32) -> Vec<f64> {
        (0..frames).map(|i| peak * (std::f64::consts::TAU * hz * f64::from(i) / RATE).sin()).collect()
    }

    #[test]
    fn a_sound_under_the_ceiling_comes_out_as_it_was() {
        let input = sine(440.0, 0.8, 4_800);
        let out = limited(&input, 0.9);
        assert!(out.iter().zip(&input).all(|(a, b)| (a - b).abs() < 1e-12));
    }

    #[test]
    fn a_peak_is_turned_down_whole_not_cut() {
        // A burst four times over the ceiling: the wave keeps its shape, where a clipper flattens it.
        let input = sine(100.0, 3.6, 4_800);
        let out = limited(&input, 0.9);
        assert!(out.iter().all(|x| x.abs() <= 0.9));
        let at_ceiling = out.iter().filter(|x| x.abs() > 0.8999).count();
        assert!(at_ceiling < out.len() / 20, "{at_ceiling} of {} frames flat", out.len());
    }

    #[test]
    fn the_gain_is_down_before_the_peak_and_comes_back_after() {
        let mut input = vec![0.5; 24_000];
        input[9_600] = 1.8;
        let out = limited(&input, 0.9);
        assert!((out[9_000] - 0.5).abs() < 1e-9, "as it was, well before");
        assert!(out[9_599] < 0.3 && out[9_600] <= 0.9, "{} {}", out[9_599], out[9_600]);
        assert!((out[23_999] - 0.5).abs() < 0.005, "back: {}", out[23_999]);
        // No step from a frame to the next, but the peak's own.
        let steps = out[..9_600].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
        assert!(steps < 0.01, "{steps}");
    }

    #[test]
    fn a_peak_between_two_frames_is_held_too() {
        // A quarter of the rate, off the frames by an eighth of a turn: they read 0.71 of its peak.
        let input: Vec<f64> =
            (0..4_800).map(|i| 1.2 * (std::f64::consts::FRAC_PI_2 * (f64::from(i) + 0.5)).sin()).collect();
        assert!(input.iter().all(|x| x.abs() < 0.9));
        let loudest = limited(&input, 0.9)[480..].iter().fold(0.0_f64, |m, x| m.max(x.abs()));
        assert!(loudest < 0.75, "{loudest}");
    }

    #[test]
    fn the_lowest_of_the_window_is_the_one_a_scan_finds() {
        let values: Vec<f64> = (0..500_u32).map(|i| f64::from(i * 7919 % 101)).collect();
        let mut lowest = SlidingMin::new(8);
        for (i, &value) in values.iter().enumerate() {
            let scan = values[i.saturating_sub(7)..=i].iter().copied().fold(f64::INFINITY, f64::min);
            assert_eq!(lowest.push(value), scan, "at {i}");
        }
    }
}
