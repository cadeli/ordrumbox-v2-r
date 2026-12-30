//! Binaural placement, for headphones: a track's sound as the two ears of a
//! listener would hear it from a place in a room.
//!
//! It is the structural model of Brown and Duda ("A structural model for
//! binaural sound synthesis", 1998): a spherical head delays a sound to the
//! far ear (Woodworth's formula) and shades it, more as it gets higher (a
//! filter of one pole and one zero). The first reflections of a room, each
//! from its own side, put the sound out of the head.
//!
//! It departs from the model for mixing. The places are drawn wider than
//! life ([`WIDER`], [`DEEPER`], [`WALL_GAIN`]), to be heard in a full mix.
//! The ears' filters are divided by the mean power of both, so that a sound
//! keeps its tone wherever it is. The outer ear's echoes, which tell above
//! from below, are left out: every place is ahead, at the ears' height.
//!
//! The distance is heard by the reflections only: the level of the sound is
//! its track's volume, which it already has.
//!
//! [`Binaural::process`] never allocates.

use std::f64::consts::{FRAC_PI_2, PI};

use crate::denormal::flush;
use crate::pole_step;

/// Speed of sound, metres a second.
const SOUND_SPEED: f64 = 343.0;
/// Radius of an average head, metres.
const HEAD_RADIUS: f64 = 0.0875;
/// The head's shade: the least gain of the highs, and the angle from the ear
/// it is reached at (behind the head the sound comes round both sides).
const SHADE_LEAST: f64 = 0.1;
const SHADE_ANGLE: f64 = 150.0 * PI / 180.0;
/// How much deeper than a real head's the shade is, as a power of its gain.
const DEEPER: f64 = 1.5;
/// How much sooner than its pan a sound goes to the side, as a power of the
/// pan: under 1, a small pan is already well aside; 0 and the ends stay.
const WIDER: f64 = 0.65;

/// The nearest and the furthest a sound is placed, metres.
pub const NEAREST: f64 = 1.0;
pub const FURTHEST: f64 = 4.0;
/// The room, from the listener: its side walls, the wall ahead and the one behind, metres.
const SIDE_WALL: f64 = 4.6;
const FRONT_WALL: f64 = 5.0;
const BACK_WALL: f64 = 3.2;
/// What a wall gives back (all of it: more than a real one), and the
/// frequency it dulls the sound from, Hz.
const WALL_GAIN: f64 = 1.0;
const WALL_HZ: f64 = 5_000.0;
/// The reflections heard: one a wall.
const WALL_COUNT: usize = 4;
/// Longest delay a sound takes, seconds: the furthest way round by a wall,
/// and the head (a test holds it).
const LONGEST_SECONDS: f64 = 0.03;

/// Time a sound takes to reach a new place, seconds.
const MOVE_SECONDS: f64 = 0.04;
/// Time the placement takes to come in and to leave, seconds.
const SWITCH_SECONDS: f64 = 0.03;

/// Where a sound is, from the listener.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// From -1, at the left ear, to 1, at the right; 0 ahead.
    pub side: f64,
    /// Metres, [`NEAREST`] to [`FURTHEST`].
    pub distance: f64,
}

impl Place {
    /// The place of a track by its `pan` and its `volume`: half the volume
    /// is twice as far, as in the air.
    #[must_use]
    pub fn of_track(pan: f32, volume: f32) -> Self {
        let distance = (NEAREST / f64::from(volume).max(NEAREST / FURTHEST)).clamp(NEAREST, FURTHEST);
        let pan = f64::from(pan).clamp(-1.0, 1.0);
        Self { side: pan.abs().powf(WIDER).copysign(pan), distance }
    }

    /// `share` of the way to `target`.
    fn toward(self, target: Self, share: f64) -> Self {
        let step = |from: f64, to: f64| from + (to - from) * share;
        Self { side: step(self.side, target.side), distance: step(self.distance, target.distance) }
    }
}

/// How the two ears hear a sound from one direction: left, then right.
#[derive(Debug, Clone, Copy, Default)]
struct Ears {
    /// Seconds after it would reach the middle of the head (under 0: before).
    delay: [f64; 2],
    /// The gain of the highs, the power of both ears 1 on average; the lows' is 1.
    highs: [f64; 2],
}

impl Ears {
    /// `rightward` is the sine of the angle from straight ahead: -1 left, 1 right.
    fn hearing(rightward: f64) -> Self {
        let rightward = rightward.clamp(-1.0, 1.0);
        let angles = [-rightward, rightward].map(f64::acos);
        let highs = angles.map(|angle| {
            let least = SHADE_LEAST / 2.0;
            (1.0 + least + (1.0 - least) * (angle / SHADE_ANGLE * PI).cos()).powf(DEEPER)
        });
        // Never 0: the shade always leaves some.
        let mean = ((highs[0] * highs[0] + highs[1] * highs[1]) / 2.0).sqrt();
        let radius = HEAD_RADIUS / SOUND_SPEED;
        // Straight to the ear on its side, round the head to the other.
        let delay = |angle: f64| if angle < FRAC_PI_2 { -radius * angle.cos() } else { radius * (angle - FRAC_PI_2) };
        Self { delay: angles.map(delay), highs: highs.map(|gain| gain / mean) }
    }
}

/// A way the sound takes to the ears: the frames it is late by and its gain, left then right.
#[derive(Debug, Clone, Copy, Default)]
struct Way {
    delay: [f64; 2],
    gain: [f64; 2],
}

/// All that a place gives, for one block.
#[derive(Debug, Clone, Copy, Default)]
struct Paths {
    direct: Way,
    /// The gain of the highs of the direct way.
    highs: [f64; 2],
    walls: [Way; WALL_COUNT],
}

impl Paths {
    /// The ways from `place`, each `lead` frames later: none is early.
    fn from(place: Place, sample_rate: f64, lead: f64) -> Self {
        let angle = place.side * FRAC_PI_2;
        let (x, y) = (place.distance * angle.sin(), place.distance * angle.cos());
        let ears = Ears::hearing(angle.sin());
        // The sound's image behind each wall.
        let images =
            [(-2.0 * SIDE_WALL - x, y), (2.0 * SIDE_WALL - x, y), (x, 2.0 * FRONT_WALL - y), (x, -2.0 * BACK_WALL - y)];
        let walls = images.map(|(x, y)| {
            // At least the wall's distance: never 0.
            let length = x.hypot(y);
            let ears = Ears::hearing(x / length);
            let late = (length - place.distance) / SOUND_SPEED;
            let gain = WALL_GAIN * place.distance / length;
            Way {
                delay: ears.delay.map(|delay| lead + (late + delay) * sample_rate),
                // Its shade as one gain, between the lows' and the highs'.
                gain: ears.highs.map(|highs| gain * (1.0 + highs) / 2.0),
            }
        });
        let direct = Way { delay: ears.delay.map(|delay| lead + delay * sample_rate), gain: [1.0; 2] };
        Self { direct, highs: ears.highs, walls }
    }
}

/// The last samples of a signal, read a delay ago; a power of two long.
#[derive(Debug, Clone)]
struct History {
    samples: Vec<f32>,
    /// Where the next sample goes.
    at: usize,
}

impl History {
    fn new(frames: usize) -> Self {
        Self { samples: vec![0.0; frames.next_power_of_two()], at: 0 }
    }

    /// Silence.
    fn clear(&mut self) {
        self.samples.fill(0.0);
    }

    fn write(&mut self, block: impl Iterator<Item = f32>) {
        let mask = self.samples.len() - 1;
        for sample in block {
            self.samples[self.at & mask] = sample;
            self.at = (self.at + 1) & mask;
        }
    }

    /// Add to `out` the block written last, late by `delay` frames and at
    /// `gain`, each going from its first value to its second over the block.
    /// Read between samples through a cubic (Catmull-Rom), exact on a whole delay.
    #[inline]
    fn add_to(&self, out: &mut [f64], delay: (f64, f64), gain: (f64, f64)) {
        let mask = self.samples.len() - 1;
        let start = self.at.wrapping_sub(out.len());
        let steps = out.len().max(1) as f64;
        let (delay_step, gain_step) = ((delay.1 - delay.0) / steps, (gain.1 - gain.0) / steps);
        let (mut delay, mut gain) = (delay.0, gain.0);
        for (i, out) in out.iter_mut().enumerate() {
            delay += delay_step;
            gain += gain_step;
            // At least a frame and positive: `as` takes its whole part.
            let whole = delay as usize;
            let part = delay - whole as f64;
            let at = |back: usize| {
                f64::from(
                    self.samples[start.wrapping_add(i).wrapping_sub(whole).wrapping_add(1).wrapping_sub(back) & mask],
                )
            };
            let (next, now, before, older) = (at(0), at(1), at(2), at(3));
            let slope = (before - next) / 2.0;
            let curve = next - 2.5 * now + 2.0 * before - 0.5 * older;
            let bend = 1.5 * (now - before) + 0.5 * (older - next);
            *out += gain * (now + part * (slope + part * (curve + part * bend)));
        }
    }
}

/// The head's shade at one ear, a shelf over the highs, `(highs s + w) / (s + w)`:
/// a lowpass, and `highs` times what it leaves out. Its state does not hang on
/// the place, so that a sound that moves does not click.
#[derive(Debug, Clone, Copy, Default)]
struct Shade {
    state: f64,
}

impl Shade {
    /// Filter `signal`, its highs going from `highs.0` to `highs.1`; its lows stay.
    #[inline]
    fn process(&mut self, signal: &mut [f64], highs: (f64, f64), sample_rate: f64) {
        // The lowpass w / (s + w), through the bilinear transform.
        let w = SOUND_SPEED / HEAD_RADIUS / sample_rate;
        let share = w / (1.0 + w);
        let step = (highs.1 - highs.0) / signal.len().max(1) as f64;
        let mut highs = highs.0;
        for x in signal {
            highs += step;
            let rise = (*x - self.state) * share;
            let lows = self.state + rise;
            self.state = lows + rise;
            flush(&mut self.state);
            *x = lows + highs * (*x - lows);
        }
    }
}

/// The most frames [`Binaural::process`] places at once.
pub const MAX_BLOCK: usize = 128;

/// The placement of one track.
#[derive(Debug, Clone)]
pub struct Binaural {
    sample_rate: f64,
    /// Whole frames every way is late by, so that none is early.
    lead: f64,
    /// What both sides of the track have in common, and half their difference.
    middle: History,
    sides: History,
    shades: [Shade; 2],
    /// The lowpass of the walls, per ear.
    walls: [f64; 2],
    /// How much of the placement is heard, 0 to 1.
    mix: f64,
    place: Option<Place>,
    paths: Paths,
}

impl Binaural {
    /// Allocates the memory of the reflections.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = f64::from(sample_rate);
        // `as`: a small positive number of frames.
        let frames = (LONGEST_SECONDS * sample_rate) as usize + MAX_BLOCK + 4;
        // A frame more: the cubic reads one ahead.
        let lead = (HEAD_RADIUS / SOUND_SPEED * sample_rate).ceil() + 1.0;
        Self {
            sample_rate,
            lead,
            middle: History::new(frames),
            sides: History::new(frames),
            shades: [Shade::default(); 2],
            walls: [0.0; 2],
            mix: 0.0,
            place: None,
            paths: Paths::default(),
        }
    }

    /// How much of the placement is heard: 0 off, 1 on, in between while it switches.
    #[inline]
    #[must_use]
    pub const fn mix(&self) -> f64 {
        self.mix
    }

    /// Go straight to on or off: nothing is playing to be cut.
    pub fn settle(&mut self, is_on: bool) {
        self.clear_before_coming_in(is_on);
        self.mix = if is_on { 1.0 } else { 0.0 };
        self.place = None;
    }

    /// Forget the sound held: the reflections still to come are not heard (a PANIC).
    pub fn silence(&mut self) {
        self.middle.clear();
        self.sides.clear();
        self.shades = [Shade::default(); 2];
        self.walls = [0.0; 2];
    }

    /// Start again from silence when a sample that is not a finite number got
    /// into a lowpass: it would never leave it. Once per block.
    fn recover(&mut self) {
        let states = self.shades.iter().map(|shade| shade.state).chain(self.walls);
        if !states.into_iter().all(f64::is_finite) {
            self.silence();
        }
    }

    /// Coming in from off, forget the sound held from before it went off.
    fn clear_before_coming_in(&mut self, is_on: bool) {
        if is_on && self.mix <= 0.0 {
            self.silence();
        }
    }

    /// Place a block (of [`MAX_BLOCK`] frames at most) at `target`, in
    /// place; toward the sound as it came while `is_on` is false.
    ///
    /// `left` and `right` are the track, not panned: what they have in common
    /// comes from the place, what differs (a stereo reverb) stays around it.
    pub fn process(&mut self, is_on: bool, target: Place, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len()).min(MAX_BLOCK);
        let (left, right) = (&mut left[..frames], &mut right[..frames]);
        self.recover();
        self.clear_before_coming_in(is_on);
        let sample_rate = self.sample_rate;
        let place = match self.place {
            Some(place) => place.toward(target, pole_step(MOVE_SECONDS, sample_rate / frames.max(1) as f64)),
            None => {
                self.paths = Paths::from(target, sample_rate, self.lead);
                target
            }
        };
        self.place = Some(place);
        let (from, to) = (self.paths, Paths::from(place, sample_rate, self.lead));
        self.paths = to;

        self.middle.write(left.iter().zip(right.iter()).map(|(l, r)| (l + r) / 2.0));
        self.sides.write(left.iter().zip(right.iter()).map(|(l, r)| (l - r) / 2.0));
        let mut around = [0.0; MAX_BLOCK];
        self.sides.add_to(&mut around[..frames], (self.lead, self.lead), (1.0, 1.0));

        let mix_step = frames as f64 / (SWITCH_SECONDS * sample_rate);
        let mix_to = if is_on { self.mix + mix_step } else { self.mix - mix_step }.clamp(0.0, 1.0);
        let wall_step = pole_step(1.0 / (2.0 * PI * WALL_HZ), sample_rate);
        for (ear, (out, side)) in [(left, 1.0), (right, -1.0)].into_iter().enumerate() {
            let mut direct = [0.0; MAX_BLOCK];
            let direct = &mut direct[..frames];
            self.middle.add_to(direct, (from.direct.delay[ear], to.direct.delay[ear]), (1.0, 1.0));
            self.shades[ear].process(direct, (from.highs[ear], to.highs[ear]), sample_rate);
            let mut walls = [0.0; MAX_BLOCK];
            let walls = &mut walls[..frames];
            for (from, to) in from.walls.iter().zip(&to.walls) {
                self.middle.add_to(walls, (from.delay[ear], to.delay[ear]), (from.gain[ear], to.gain[ear]));
            }
            let mut mix = self.mix;
            let mix_step = (mix_to - self.mix) / frames.max(1) as f64;
            let dulled = &mut self.walls[ear];
            for (((out, direct), wall), around) in out.iter_mut().zip(direct).zip(walls).zip(&around) {
                *dulled += wall_step * (*wall - *dulled);
                flush(dulled);
                mix += mix_step;
                let heard = *direct + *dulled + side * around;
                *out += (mix * (heard - f64::from(*out))) as f32;
            }
        }
        self.mix = mix_to;
    }
}

#[cfg(test)]
mod tests;
