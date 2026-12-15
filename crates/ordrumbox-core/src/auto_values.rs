//! The generation settings of a track that a file writes as a number, one
//! value of which stands for none: the seed of a drum line, the density of
//! a melodic line.

use crate::json::Value;
use crate::record::{JsonField, MAX_NUMBER};

/// The seed a track's drum line is drawn from, 1–[`LineSeed::MAX`]; none
/// draws a new line each time. A file writes it as a number, 0 for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineSeed(Option<u32>);

impl LineSeed {
    /// The highest seed.
    pub const MAX: u32 = 9999;

    /// Seed `seed`, at most [`Self::MAX`]; 0 is none.
    #[must_use]
    pub fn new(seed: u32) -> Self {
        Self((seed > 0).then(|| seed.min(Self::MAX)))
    }

    /// The seed, if there is one.
    #[must_use]
    pub const fn get(self) -> Option<u32> {
        self.0
    }
}

/// A whole number from 0 to [`LineSeed::MAX`].
impl JsonField for LineSeed {
    fn from_json(value: &Value) -> Option<Self> {
        let seed = i32::from_json(value).and_then(|n| u32::try_from(n).ok()).filter(|&n| n <= Self::MAX)?;
        Some(Self::new(seed))
    }
    fn to_json(&self) -> Value {
        Value::Number(f64::from(self.0.unwrap_or(0)))
    }
}

/// How full a melodic line plays in auto mode, 0–1; none lets the section
/// decide (a chorus fuller than a verse). A file writes it as a number,
/// negative (−1) for none.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AutoDensity(Option<f64>);

impl AutoDensity {
    /// What a file writes for none.
    const NONE: f64 = -1.0;

    /// Density `density`, 0–1 (bounded); a negative one is none.
    #[must_use]
    pub fn new(density: f64) -> Self {
        Self((density >= 0.0).then(|| density.min(1.0)))
    }

    /// The density, if the track sets one.
    #[must_use]
    pub const fn get(self) -> Option<f64> {
        self.0
    }
}

/// A number: 0–1, negative for none; above 1 is refused, not bounded.
impl JsonField for AutoDensity {
    fn from_json(value: &Value) -> Option<Self> {
        value.as_f64().filter(|n| (-MAX_NUMBER..=1.0).contains(n)).map(Self::new)
    }
    fn to_json(&self) -> Value {
        Value::Number(self.0.unwrap_or(Self::NONE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_of_0_is_none_and_reads_back() {
        assert_eq!(LineSeed::from_json(&Value::Number(0.0)), Some(LineSeed::default()));
        assert_eq!(LineSeed::from_json(&Value::Number(42.0)).and_then(LineSeed::get), Some(42));
        for refused in [-1.0, 2.5, 10_000.0] {
            assert_eq!(LineSeed::from_json(&Value::Number(refused)), None, "{refused}");
        }
        assert_eq!(LineSeed::new(42).to_json(), Value::Number(42.0));
        assert_eq!(LineSeed::default().to_json(), Value::Number(0.0));
    }

    #[test]
    fn a_negative_density_is_none() {
        assert_eq!(AutoDensity::from_json(&Value::Number(-0.5)), Some(AutoDensity::default()));
        assert_eq!(AutoDensity::from_json(&Value::Number(0.25)).and_then(AutoDensity::get), Some(0.25));
        assert_eq!(AutoDensity::from_json(&Value::Number(1.0)).and_then(AutoDensity::get), Some(1.0));
        assert_eq!(AutoDensity::from_json(&Value::Number(1.5)), None, "refused, so the load says it");
        assert_eq!(AutoDensity::default().to_json(), Value::Number(-1.0));
        assert_eq!(AutoDensity::new(0.25).to_json(), Value::Number(0.25));
    }
}
