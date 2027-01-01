//! The warm main filter: the state-variable filter of `svf.rs` with a soft
//! clipper inside its resonance. The resonance is fed back through the clipper,
//! so a weak signal rings at the filter's own Q and a strong one is damped, down
//! to no resonance at all; the cut itself and the low end stay. Near the top Q
//! it is fed back more than the filter loses, and the filter sounds by itself,
//! at the level the clipper holds it to.
//!
//! The clipper only ever adds damping (from the filter's own up to
//! [`NO_RESONANCE`]), so the filter cannot blow up, however it is modulated.
//! It runs at twice the sample rate against its aliasing, a few samples late.

use super::drive::soft_clip;
use super::filter::cutoff_coefficient;
use super::oversampling::{self, FLUSH_EVERY, Twice};
use crate::denormal::flush_finite;
use crate::slope::{self, FilterMode};
use crate::svf::tap;

/// The damping (1/Q) of a stage with no resonance: what a loud signal is brought to.
const NO_RESONANCE: f64 = 2.0;
/// The damping under which the resonance is raised, a Q of 10: at half of it, a
/// Q of 20, the filter starts to sound by itself.
const RAISED_UNDER: f64 = 0.1;

/// How far the resonance is raised before it is clipped: the lower the level from which it is damped.
const CLIP_GAIN: f64 = 3.0;

/// The share of `x` the clipper lets through, 0–1.
#[inline]
fn clip_share(x: f64) -> f64 {
    let x = CLIP_GAIN * x;
    // At rest the clipper lets everything through.
    if x.abs() < 1e-9 { 1.0 } else { soft_clip(x) / x }
}

/// One stage: its coefficient `g` at the rate it runs at, and its damping at rest.
#[derive(Debug, Clone, Copy)]
struct Stage {
    g: f64,
    k: f64,
}

/// The state of one stage.
#[derive(Debug, Clone, Copy, Default)]
struct WarmSvf {
    z1: f64,
    z2: f64,
}

impl WarmSvf {
    /// One sample `x` through the stage: (lowpass, highpass, bandpass).
    #[inline]
    fn step(&mut self, x: f64, stage: Stage) -> [f64; 3] {
        let Stage { g, k } = stage;
        let clipped = (NO_RESONANCE - k).max(0.0);
        let damping = |bandpass: f64| k + clipped * (1.0 - clip_share(bandpass));
        let bandpass = |damping: f64| (self.z1 + g * (x - self.z2)) / (1.0 + g * (g + damping));
        // The damping depends on the output it makes: guessed from the last one, then corrected once.
        let guess = bandpass(damping(self.z1));
        let damping = damping(guess);
        let v1 = bandpass(damping);
        let v2 = self.z2 + g * v1;
        self.z1 = 2.0 * v1 - self.z1;
        self.z2 = 2.0 * v2 - self.z2;
        flush_finite(&mut self.z1);
        flush_finite(&mut self.z2);
        [v2, x - damping * v1 - v2, v1]
    }
}

/// The coefficients of the warm filter at one cutoff and Q.
#[derive(Debug, Clone, Copy)]
pub(super) struct WarmStages {
    first: Stage,
    /// The second stage and its output gain, for 24 dB/oct.
    second: Option<(Stage, f64)>,
    weights: [f64; 3],
    is_oversampled: bool,
}

impl WarmStages {
    /// The filter at `cutoff` Hz and `q` (held to a synth's range), its output
    /// taken with the `weights` of `mode`.
    pub(super) fn new(
        cutoff: f64,
        q: f64,
        mode: FilterMode,
        weights: [f64; 3],
        is_steep: bool,
        sample_rate: f64,
    ) -> Self {
        let is_oversampled = oversampling::is_useful(sample_rate);
        let g = cutoff_coefficient(cutoff, if is_oversampled { 2.0 * sample_rate } else { sample_rate });
        let k = 1.0 / q;
        let raised = k - (RAISED_UNDER - k).max(0.0);
        if !is_steep {
            return Self { first: Stage { g, k: raised }, second: None, weights, is_oversampled };
        }
        let (k1, k2, _) = slope::stages(raised, mode);
        // The gain of the filter's own damping: the raised one may be negative.
        let (_, _, gain) = slope::stages(k, mode);
        Self { first: Stage { g, k: k1 }, second: Some((Stage { g, k: k2 }, gain)), weights, is_oversampled }
    }
}

/// The warm filter of one channel.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct WarmFilter {
    first: WarmSvf,
    second: WarmSvf,
    rate: Twice,
    /// The higher rate alone, for what goes beside the filter ([`Self::beside`]).
    beside: Twice,
    /// Samples since the higher rates were last flushed.
    since_flush: u8,
}

impl WarmFilter {
    /// `x` through the filter.
    #[inline]
    pub(super) fn step(&mut self, x: f64, stages: &WarmStages) -> f64 {
        self.since_flush += 1;
        if self.since_flush == FLUSH_EVERY {
            self.flush();
        }
        let Self { first, second, rate, .. } = self;
        let mut filter = |x: f64| {
            let y = tap(first.step(x, stages.first), stages.weights);
            match stages.second {
                Some((stage, gain)) => tap(second.step(y, stage), stages.weights) * gain,
                None => y,
            }
        };
        if stages.is_oversampled { rate.apply(x, filter) } else { filter(x) }
    }

    /// `x` unfiltered, as late as [`Self::step`] makes it: what is mixed with
    /// the filter's output stays in phase with it.
    #[inline]
    pub(super) fn beside(&mut self, x: f64, stages: &WarmStages) -> f64 {
        if stages.is_oversampled { self.beside.apply(x, |x| x) } else { x }
    }

    /// Zero what has faded to nothing.
    fn flush(&mut self) {
        self.since_flush = 0;
        self.rate.flush();
        self.beside.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svf::tap_weights;

    const RATE: f64 = 48_000.0;

    /// The peak of the last half of a second of a sine of `hz` and `level`, lowpassed at 1 kHz and `q`.
    fn peak_of(hz: f64, level: f64, q: f64, is_steep: bool) -> f64 {
        let mode = FilterMode::Lowpass;
        let stages = WarmStages::new(1_000.0, q, mode, tap_weights(mode), is_steep, RATE);
        let mut filter = WarmFilter::default();
        (0..48_000)
            .map(|i| filter.step(level * (std::f64::consts::TAU * hz * f64::from(i) / RATE).sin(), &stages))
            .skip(24_000)
            .fold(0.0, |peak, y| peak.max(y.abs()))
    }

    #[test]
    fn a_weak_signal_rings_and_a_strong_one_is_damped() {
        for is_steep in [false, true] {
            let gain = |level: f64| peak_of(1_000.0, level, 8.0, is_steep) / level;
            assert!((gain(0.001) / 8.0 - 1.0).abs() < 0.05, "the filter's own Q: {}", gain(0.001));
            assert!(gain(0.1) < 0.8 * gain(0.001) && gain(1.0) < 0.3 * gain(0.001), "{} {}", gain(0.1), gain(1.0));
            // What is far under the cutoff goes through at its level.
            assert!((peak_of(50.0, 0.5, 8.0, is_steep) / 0.5 - 1.0).abs() < 0.03);
        }
    }

    #[test]
    fn it_sounds_by_itself_at_the_top_q_only_and_stays_bounded() {
        let tail = |q: f64| {
            let mode = FilterMode::Lowpass;
            let stages = WarmStages::new(1_000.0, q, mode, tap_weights(mode), false, RATE);
            let mut filter = WarmFilter::default();
            filter.step(1.0, &stages);
            (1..96_000).map(|_| filter.step(0.0, &stages)).skip(48_000).fold(0.0, |peak: f64, y| peak.max(y.abs()))
        };
        assert!(tail(12.0) < 1e-6, "{}", tail(12.0));
        let top = tail(crate::MAX_SYNTH_Q);
        assert!((0.02..0.5).contains(&top), "{top}");
    }

    #[test]
    fn what_goes_beside_the_filter_stays_in_phase_with_it() {
        let mode = FilterMode::Lowpass;
        // Wide open and too weak to saturate: the filter leaves the sine as it is.
        let stages = WarmStages::new(20_000.0, 0.7, mode, tap_weights(mode), false, RATE);
        let mut filter = WarmFilter::default();
        let largest = (0..4_800)
            .map(|i| 0.001 * (std::f64::consts::TAU * 500.0 * f64::from(i) / RATE).sin())
            .map(|x| (filter.step(x, &stages) - filter.beside(x, &stages)).abs())
            .skip(480)
            .fold(0.0, f64::max);
        assert!(largest < 0.00005, "{largest}");
    }

    #[test]
    fn a_wild_modulation_does_not_blow_it_up() {
        let mode = FilterMode::Lowpass;
        let mut filter = WarmFilter::default();
        let mut peak = 0.0_f64;
        for i in 0..96_000_u32 {
            let cutoff = if i % 3 == 0 { 20_000.0 } else { 30.0 + f64::from(i % 977) * 9.0 };
            let stages = WarmStages::new(cutoff, crate::MAX_SYNTH_Q, mode, tap_weights(mode), i % 2 == 0, RATE);
            let x = if i % 200 < 100 { 1.0 } else { -1.0 };
            peak = peak.max(filter.step(x, &stages).abs());
        }
        assert!(peak < 20.0, "{peak}");
        filter.step(f64::NAN, &WarmStages::new(1_000.0, 1.0, mode, tap_weights(mode), false, RATE));
        filter.flush();
        filter.step(0.0, &WarmStages::new(1_000.0, 1.0, mode, tap_weights(mode), false, RATE));
        filter.flush();
        assert!(filter.step(0.1, &WarmStages::new(1_000.0, 1.0, mode, tap_weights(mode), false, RATE)).is_finite());
    }
}
