//! What the strip's compressor and the master bus's share: how far down a
//! level asks the gain to go, and the gain that follows it.

use crate::denormal::flush;
use crate::{db_to_gain, gain_to_db, knee, pole_step};

/// Level the detector reads silence as, dB: the logarithm of 0 is minus
/// infinity. Under every threshold and its knee, so nothing is taken off.
const FLOOR_DB: f64 = -120.0;

/// The settings of a feed-forward peak compressor for one block, without its
/// make-up gain.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Compressor {
    threshold_db: f64,
    /// [`knee::slope`] of the ratio.
    slope: f64,
    knee_db: f64,
    /// The share of the way to its target the reduction covers each sample,
    /// falling (attack) and rising (release).
    attack: f64,
    release: f64,
}

impl Compressor {
    /// The curve `(threshold_db, ratio, knee_db)`, followed in `(attack,
    /// release)` seconds at `sample_rate`.
    pub(crate) fn new(
        (threshold_db, ratio, knee_db): (f64, f64, f64),
        (attack, release): (f64, f64),
        sample_rate: f64,
    ) -> Self {
        Self {
            threshold_db,
            slope: knee::slope(ratio),
            knee_db,
            attack: pole_step(attack, sample_rate),
            release: pole_step(release, sample_rate),
        }
    }

    /// The linear gain for one frame whose level is `peak`, `reduction_db`
    /// (0 or less) moving toward what that level asks for.
    #[inline]
    pub(crate) fn gain(&self, reduction_db: &mut f64, peak: f64) -> f64 {
        db_to_gain(self.follow(reduction_db, peak))
    }

    /// The same gain in dB.
    #[inline]
    pub(crate) fn follow(&self, reduction_db: &mut f64, peak: f64) -> f64 {
        let level_db = if peak > 0.0 { gain_to_db(peak).max(FLOOR_DB) } else { FLOOR_DB };
        let target = -knee::reduction(level_db - self.threshold_db, self.slope, self.knee_db);
        // Deeper reduction is the attack, less is the release.
        let speed = if target < *reduction_db { self.attack } else { self.release };
        *reduction_db += speed * (target - *reduction_db);
        flush(reduction_db);
        *reduction_db
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_under_the_lowest_threshold_and_the_widest_knee() {
        // The bounds of `MasterSettings`: threshold -60 dB, knee 40 dB.
        let compressor = Compressor::new((-60.0, 20.0, 40.0), (0.001, 0.01), 48_000.0);
        let mut reduction_db = 0.0;
        for peak in [0.0, 1e-12, 1e-6] {
            assert_eq!(compressor.gain(&mut reduction_db, peak), 1.0, "{peak}");
        }
        assert!(compressor.gain(&mut reduction_db, 1.0) < 1.0);
    }
}
