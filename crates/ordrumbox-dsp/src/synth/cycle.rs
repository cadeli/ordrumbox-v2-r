//! One cycle of a wave held in a table, and how it is read: the sine every
//! oscillator reads, and the factory wavetables.

use std::f64::consts::TAU;
use std::sync::OnceLock;

pub(super) const SINE_TABLE_SIZE: usize = 4096;
pub(super) type SineTable = [f32; SINE_TABLE_SIZE];

/// Narrowest and widest pulse, share of a cycle: the edges stay apart, so
/// the band-limiting corrections of the two never overlap.
pub const WIDTH_MIN: f64 = 0.02;
pub const WIDTH_MAX: f64 = 0.98;

// audit: allow(globals): the sine table is a constant, computed once and only read
// after (by every voice, on the audio thread); `const` cannot compute `sin`.
/// The sine table, built on first use: [`super::SynthVoice::default`] asks
/// for it, so the audio thread only reads it.
pub(super) fn sine_table() -> &'static SineTable {
    static TABLE: OnceLock<SineTable> = OnceLock::new();
    TABLE.get_or_init(|| sine_cycle().map(|value| value as f32))
}

/// One cycle of the sine in `N` samples: the sine table, and what the
/// factory wavetables are summed from.
pub(super) fn sine_cycle<const N: usize>() -> [f64; N] {
    std::array::from_fn(|i| (TAU * i as f64 / N as f64).sin())
}

/// `cycle`, `N` samples (a power of two), at `phase` cycles (wrapped to
/// 0–1), linearly interpolated: the sine table and the wavetables' cycles.
#[inline]
pub(super) fn cycle_lookup<const N: usize>(cycle: &[f32; N], phase: f64) -> f64 {
    const { assert!(N.is_power_of_two()) };
    let index = crate::wrap(phase, 1.0) * N as f64;
    let i = index as usize;
    let fraction = index - i as f64;
    f64::from(cycle[i & (N - 1)]) * (1.0 - fraction) + f64::from(cycle[(i + 1) & (N - 1)]) * fraction
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_table_lookup() {
        let table = sine_table();
        assert!((cycle_lookup(table, 0.25) - 1.0).abs() < 1e-6);
        assert!((cycle_lookup(table, -0.25) + 1.0).abs() < 1e-6);
    }
}
