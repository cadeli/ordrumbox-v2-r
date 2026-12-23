//! The soft-knee curve of the compressors: the strip's and the master bus's.

/// The share of the excess over the threshold a compressor of `ratio` takes off.
#[inline]
#[must_use]
pub(crate) fn slope(ratio: f64) -> f64 {
    1.0 - 1.0 / ratio
}

/// The gain reduction in dB (positive) for a level `over` dB above the
/// threshold (under 0: below it), at a [`slope`] and a `knee` in dB.
#[inline]
#[must_use]
pub(crate) fn reduction(over: f64, slope: f64, knee: f64) -> f64 {
    if over <= -knee / 2.0 {
        return 0.0;
    }
    if knee > 0.0 && over < knee / 2.0 {
        let d = over + knee / 2.0;
        return slope * d * d / (2.0 * knee);
    }
    over * slope
}

/// The gain reduction in dB (positive) for a level `input_db`: the curve the
/// master bus applies and the output panel draws.
#[must_use]
pub fn gain_reduction(input_db: f64, threshold: f64, ratio: f64, knee: f64) -> f64 {
    reduction(input_db - threshold, slope(ratio), knee)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knee_curve() {
        assert_eq!(gain_reduction(-30.0, -18.0, 8.0, 3.0), 0.0);
        assert!((gain_reduction(-6.0, -18.0, 8.0, 3.0) - 12.0 * 7.0 / 8.0).abs() < 1e-12);
        // Middle of the knee: (1 - 1/R) * (W/2)^2 / (2W).
        assert!((gain_reduction(-18.0, -18.0, 2.0, 4.0) - 0.5 * 4.0 / 8.0).abs() < 1e-12);
    }
}
