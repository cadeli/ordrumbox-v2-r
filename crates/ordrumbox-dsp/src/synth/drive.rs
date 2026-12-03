//! The drive: the soft saturation of the oscillators and the noise before the filter.

/// `x` saturated by `drive` (0–1): raised up to 4.5 times, then bent back
/// towards ±1/0.6 by a soft knee.
#[inline]
#[must_use]
pub fn saturate(x: f64, drive: f64) -> f64 {
    let driven = x * (1.0 + drive * 3.5);
    driven / (1.0 + driven.abs() * 0.6)
}
