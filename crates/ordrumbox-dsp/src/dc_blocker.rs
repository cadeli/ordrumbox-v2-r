//! A one-pole high-pass under the audible range, which takes off the constant
//! (DC) a lopsided waveshaper adds.

use crate::denormal::flush_finite;

/// The DC blocker's corner, Hz: under the lowest bass note.
const DC_CORNER_HZ: f64 = 10.0;

/// The share of its last output the DC blocker keeps a sample at `sample_rate`.
pub(crate) fn dc_pole(sample_rate: f64) -> f64 {
    (1.0 - std::f64::consts::TAU * DC_CORNER_HZ / sample_rate).clamp(0.0, 1.0)
}

/// The state of a DC blocker (one channel).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct DcBlocker {
    input: f64,
    output: f64,
}

impl DcBlocker {
    /// One sample `x`, at the `pole` of [`dc_pole`].
    #[inline]
    pub(crate) fn apply(&mut self, x: f64, pole: f64) -> f64 {
        self.output = x - self.input + pole * self.output;
        self.input = x;
        flush_finite(&mut self.output);
        self.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dc_blocker_takes_off_a_constant() {
        let pole = dc_pole(44_100.0);
        let mut blocker = DcBlocker::default();
        let last = (0..44_100).fold(0.0, |_, _| blocker.apply(0.3, pole));
        assert!(last.abs() < 1e-3, "{last}");
    }
}
