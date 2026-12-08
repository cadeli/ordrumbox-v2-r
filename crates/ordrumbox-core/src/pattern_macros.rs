//! The three generation macros of a pattern (energy, complexity, variation):
//! they move every track at once, over its own settings, and a file holds
//! them as pattern keys.

use crate::json::{Object, Value};

/// The macro value that changes nothing, and that a pattern without the key has.
pub const MACRO_NEUTRAL: f64 = 50.0;
/// The highest value of a macro (the lowest is 0).
pub const MACRO_MAX: f64 = 100.0;

/// One generation macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Macro {
    /// Hits and melodic density.
    Energy,
    /// Complexity and syncopation of every drum part.
    Complexity,
    /// Variation of the lines and of the play.
    Variation,
}

impl Macro {
    /// Every macro, in the order they are shown.
    pub const ALL: [Self; 3] = [Self::Energy, Self::Complexity, Self::Variation];

    /// Its pattern key in a file, as the style and the tracks say it.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Energy => "composeEnergy",
            Self::Complexity => "composeComplexity",
            Self::Variation => "composeVariation",
        }
    }

    /// Its name in messages and MCP calls.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Energy => "energy",
            Self::Complexity => "complexity",
            Self::Variation => "variation",
        }
    }

    /// The macro named `name` (`"energy"`…), if one is.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }

    /// The macro of pattern key `key`, if one is.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }
}

/// The three generation macros of a pattern, each 0–[`MACRO_MAX`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Macros {
    /// Hits and melodic density: ×0.5 at 0, ×1.5 at 100.
    pub energy: f64,
    /// Complexity and syncopation of every drum part: −100 at 0, +100 at 100.
    pub complexity: f64,
    /// Variation of the lines and of the play: none at 0, twice at 100.
    pub variation: f64,
}

impl Default for Macros {
    fn default() -> Self {
        Self { energy: MACRO_NEUTRAL, complexity: MACRO_NEUTRAL, variation: MACRO_NEUTRAL }
    }
}

impl Macros {
    /// The value of macro `m`.
    #[must_use]
    pub const fn get(self, m: Macro) -> f64 {
        match m {
            Macro::Energy => self.energy,
            Macro::Complexity => self.complexity,
            Macro::Variation => self.variation,
        }
    }

    /// Macro `m` set to `value`, as it is (the caller bounds it).
    pub const fn set(&mut self, m: Macro, value: f64) {
        match m {
            Macro::Energy => self.energy = value,
            Macro::Complexity => self.complexity = value,
            Macro::Variation => self.variation = value,
        }
    }

    /// What the hits and densities are multiplied by.
    #[must_use]
    pub fn energy_factor(self) -> f64 {
        0.5 + self.energy / MACRO_MAX
    }

    /// What is added to the complexity and syncopation (0–100 settings).
    #[must_use]
    pub fn complexity_shift(self) -> f64 {
        (self.complexity - MACRO_NEUTRAL) * 2.0
    }

    /// What the variation amounts are multiplied by.
    #[must_use]
    pub fn variation_factor(self) -> f64 {
        self.variation / MACRO_NEUTRAL
    }

    /// Macro `m` read from a file's `value`: a number from 0 to
    /// [`MACRO_MAX`]; anything else leaves it as it is, and the error says so.
    pub(crate) fn read(&mut self, m: Macro, value: &Value) -> Result<(), String> {
        let v = value
            .as_f64()
            .filter(|v| (0.0..=MACRO_MAX).contains(v))
            .ok_or_else(|| format!("not a number from 0 to 100 ({}), {MACRO_NEUTRAL} used", value.to_json()))?;
        self.set(m, v);
        Ok(())
    }

    /// The macros that are not neutral, written into `object` under their keys.
    pub(crate) fn write(self, object: &mut Object) {
        for m in Macro::ALL {
            let value = self.get(m);
            if value != MACRO_NEUTRAL {
                object.insert(m.key(), Value::Number(value));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_macro_is_found_by_its_name_and_its_key() {
        for m in Macro::ALL {
            assert_eq!((Macro::from_name(m.name()), Macro::from_key(m.key())), (Some(m), Some(m)));
        }
        assert_eq!(Macro::from_name("swing"), None);
    }

    #[test]
    fn only_the_macros_set_are_written() {
        let mut macros = Macros::default();
        macros.set(Macro::Variation, 80.0);
        let mut object = Object::new();
        macros.write(&mut object);
        assert_eq!(Value::Object(object).to_json(), r#"{"composeVariation":80}"#);
    }
}
