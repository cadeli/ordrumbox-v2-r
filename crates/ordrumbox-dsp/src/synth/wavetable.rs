//! The factory wavetables: single cycles in frames that a position moves
//! through, each frame kept band-limited at every octave (mip-maps), built
//! once, on first use, off the audio thread.

use std::sync::OnceLock;

use super::oscillator::{WIDTH_MAX, WIDTH_MIN};
use crate::lfo::Wave;

mod recipes;

use recipes::{RECIPES, Recipe, sampled};
pub use recipes::{SAMPLED_LEVEL_STEP_DB, SampledFrames, SampledLevels};

/// Samples in a cycle: a power of two, eight a cycle of the highest harmonic.
const CYCLE_SIZE: usize = 2048;
/// Frames of a table: a position between two of them reads both.
pub(super) const FRAME_COUNT: usize = 8;
/// Harmonics of the richest level, the one low notes read.
const MAX_HARMONICS: usize = 256;
/// Levels of a frame: [`MAX_HARMONICS`], half as many, … down to the fundamental alone.
const LEVEL_COUNT: usize = MAX_HARMONICS.ilog2() as usize + 1;
/// The tables, one a wave from [`Wave::Vowel`] on.
const TABLE_COUNT: usize = RECIPES.len();

type Cycle = [f32; CYCLE_SIZE];

/// What a table reads where none is: silence (never, the indices are bounded).
const SILENT_CYCLE: Cycle = [0.0; CYCLE_SIZE];

/// Every level of every frame of every factory table.
pub(super) struct Wavetables {
    /// By table, then frame, then level (the richest first).
    cycles: Box<[Cycle]>,
}

impl std::fmt::Debug for Wavetables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wavetables").field("cycles", &self.cycles.len()).finish()
    }
}

// audit: allow(globals): the factory wavetables are constants, computed once
// and only read after, by every voice on the audio thread; `const` cannot compute them,
// and one bank handed to each voice would be the same bank by a longer way.
/// The factory wavetables, built on first use: [`super::SynthVoice::default`]
/// asks for them, so the audio thread only reads them.
pub(super) fn wavetables() -> &'static Wavetables {
    static BANK: OnceLock<Wavetables> = OnceLock::new();
    BANK.get_or_init(Wavetables::build)
}

/// The table `wave` plays: its place from [`Wave::Vowel`] on.
#[inline]
pub(super) fn table_index(wave: Wave) -> usize {
    usize::from(wave.code().saturating_sub(Wave::Vowel.code()))
}

/// Where an oscillator's `width` (from `WIDTH_MIN` to `WIDTH_MAX`) puts a
/// table's position, 0 (the first frame) to 1 (the last).
#[inline]
fn position(width: f64) -> f64 {
    super::within((width - WIDTH_MIN) / (WIDTH_MAX - WIDTH_MIN), 0.0, 1.0)
}

/// The level an oscillator moving by `dt` a sample reads: the richest whose
/// highest harmonic stays under half the sample rate.
#[inline]
fn level(dt: f64) -> usize {
    // `as` saturates, and maps NaN to 0: the clamp keeps one harmonic at least.
    let harmonics = ((0.5 / dt) as u32).clamp(1, MAX_HARMONICS as u32);
    (LEVEL_COUNT - 1).saturating_sub(harmonics.ilog2() as usize)
}

/// `cycle` at `phase` (wrapped to 0–1), linearly interpolated.
#[inline]
fn lookup(cycle: &Cycle, phase: f64) -> f64 {
    let index = crate::wrap(phase, 1.0) * CYCLE_SIZE as f64;
    let i = index as usize;
    let fraction = index - i as f64;
    f64::from(cycle[i & (CYCLE_SIZE - 1)]) * (1.0 - fraction) + f64::from(cycle[(i + 1) & (CYCLE_SIZE - 1)]) * fraction
}

impl Wavetables {
    /// Table `table` at `phase` (0–1), for an oscillator moving by `dt` a
    /// sample, between its frames where `width` puts it.
    #[inline]
    pub(super) fn read(&self, table: usize, phase: f64, dt: f64, width: f64) -> f64 {
        self.read_level(table, phase, level(dt), width)
    }

    #[inline]
    fn read_level(&self, table: usize, phase: f64, level: usize, width: f64) -> f64 {
        let place = position(width) * (FRAME_COUNT - 1) as f64;
        // `as` truncates a place in 0..=7: the frame before it.
        let frame = (place as usize).min(FRAME_COUNT - 2);
        let mix = place - frame as f64;
        let before = lookup(self.cycle(table, frame, level), phase);
        let after = lookup(self.cycle(table, frame + 1, level), phase);
        before + (after - before) * mix
    }

    #[inline]
    fn cycle(&self, table: usize, frame: usize, level: usize) -> &Cycle {
        self.cycles.get((table * FRAME_COUNT + frame) * LEVEL_COUNT + level).unwrap_or(&SILENT_CYCLE)
    }

    /// Every table, each frame's levels summed harmonic by harmonic from its
    /// recipe, and scaled together so that none peaks over 1.
    fn build() -> Self {
        let sine: Box<[f64; CYCLE_SIZE]> =
            Box::new(std::array::from_fn(|i| (std::f64::consts::TAU * i as f64 / CYCLE_SIZE as f64).sin()));
        let mut cycles = vec![SILENT_CYCLE; TABLE_COUNT * FRAME_COUNT * LEVEL_COUNT].into_boxed_slice();
        let tables = cycles.as_chunks_mut::<{ FRAME_COUNT * LEVEL_COUNT }>().0;
        for (recipe, frames) in RECIPES.iter().zip(tables) {
            for (frame, levels) in frames.as_chunks_mut::<LEVEL_COUNT>().0.iter_mut().enumerate() {
                let at = frame as f64 / (FRAME_COUNT - 1) as f64;
                fill_levels(levels, &harmonics(recipe, at, &sine), &sine);
            }
        }
        Self { cycles }
    }
}

/// The cosine and sine amounts of harmonics 0 to [`MAX_HARMONICS`] of
/// `recipe` at position `at`; `sine` is one cycle of the sine.
fn harmonics(recipe: &Recipe, at: f64, sine: &[f64; CYCLE_SIZE]) -> Vec<(f64, f64)> {
    match recipe {
        Recipe::Spectrum(amplitude) => {
            (0..=MAX_HARMONICS).map(|k| (0.0, if k == 0 { 0.0 } else { amplitude(at, k) })).collect()
        }
        Recipe::Sampled(frames) => {
            (0..=MAX_HARMONICS).map(|k| if k == 0 { (0.0, 0.0) } else { sampled(frames, at, k) }).collect()
        }
        Recipe::Shape(shape) => {
            let values: Vec<f64> = (0..CYCLE_SIZE).map(|i| shape(at, i as f64 / CYCLE_SIZE as f64)).collect();
            let scale = 2.0 / CYCLE_SIZE as f64;
            (0..=MAX_HARMONICS)
                .map(|k| {
                    // The DC (k = 0) is left out.
                    if k == 0 {
                        return (0.0, 0.0);
                    }
                    values.iter().enumerate().fold((0.0, 0.0), |(c, s), (i, x)| {
                        let (cos, sin) = harmonic_at(sine, k, i);
                        (c + x * cos * scale, s + x * sin * scale)
                    })
                })
                .collect()
        }
    }
}

/// The cosine and sine of harmonic `k` at sample `i` of a cycle, exact from `sine`.
#[inline]
fn harmonic_at(sine: &[f64; CYCLE_SIZE], k: usize, i: usize) -> (f64, f64) {
    let at = k.wrapping_mul(i);
    (sine[(at + CYCLE_SIZE / 4) & (CYCLE_SIZE - 1)], sine[at & (CYCLE_SIZE - 1)])
}

/// The levels of a frame from its `harmonics` (cosine, sine amounts): the
/// last the fundamental alone, each one before it twice as many harmonics.
fn fill_levels(levels: &mut [Cycle], harmonics: &[(f64, f64)], sine: &[f64; CYCLE_SIZE]) {
    let mut sum = vec![0.0_f64; CYCLE_SIZE];
    let mut summed = 0;
    for (n, level) in levels.iter_mut().enumerate().rev() {
        let top = 1 << (LEVEL_COUNT - 1 - n);
        for (k, (c, s)) in harmonics.iter().enumerate().take(top + 1).skip(summed + 1) {
            for (i, value) in sum.iter_mut().enumerate() {
                let (cos, sin) = harmonic_at(sine, k, i);
                *value += c * cos + s * sin;
            }
        }
        summed = top;
        for (out, value) in level.iter_mut().zip(&sum) {
            // Table samples are f32, as every sample is.
            *out = *value as f32;
        }
    }
    let peak = levels.iter().flatten().fold(0.0_f32, |peak, x| peak.max(x.abs()));
    if peak > 0.0 {
        levels.iter_mut().flatten().for_each(|x| *x /= peak);
    }
}

/// A picture of table `wave` at `phase` (0–1) where `width` puts it, at its
/// richest level; 0 for a wave that is no table.
#[must_use]
pub fn table_value(wave: Wave, phase: f64, width: f64) -> f64 {
    if wave.code() < Wave::Vowel.code() {
        return 0.0;
    }
    wavetables().read_level(table_index(wave), phase, 0, width)
}

#[cfg(test)]
mod tests;
