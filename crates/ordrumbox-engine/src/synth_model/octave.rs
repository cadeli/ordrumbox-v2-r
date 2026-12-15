//! The preset's octave as one setting: oscillator 1's octave, the other
//! oscillators following it, so that the stack keeps its intervals.

use ordrumbox_core::json::{Object, Value};

use super::{OSCILLATORS, number, set};
use crate::synth_preset::OCTAVE_RANGE;

/// The path of the octave the preset is moved by: oscillator 1's.
pub const PRESET_OCTAVE: &str = "vco1.octave";

/// Move the whole preset to `octave` (oscillator 1's octave): every
/// oscillator shifts by as many octaves as oscillator 1, each held to
/// [`OCTAVE_RANGE`]. Whether the draft changed.
pub fn set_preset_octave(draft: &mut Object, octave: f64) -> bool {
    let octave = octave.round().clamp(OCTAVE_RANGE.0, OCTAVE_RANGE.1);
    let shift = octave - number(draft, PRESET_OCTAVE).unwrap_or(0.0);
    if shift == 0.0 {
        return false;
    }
    let mut changed = false;
    for vco in OSCILLATORS {
        let path = format!("{vco}.octave");
        let shifted = (number(draft, &path).unwrap_or(0.0) + shift).clamp(OCTAVE_RANGE.0, OCTAVE_RANGE.1);
        changed |= set(draft, &path, Value::from(shifted));
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth_model::{defaults, hydrate};

    fn octaves(draft: &Object) -> [Option<f64>; 3] {
        OSCILLATORS.map(|vco| number(draft, &format!("{vco}.octave")))
    }

    #[test]
    fn the_oscillators_keep_their_intervals() {
        let mut draft = defaults();
        set(&mut draft, "vco2.octave", Value::from(-1.0));
        set(&mut draft, "vco3.octave", Value::from(-2.0));
        assert!(set_preset_octave(&mut draft, 1.0));
        assert_eq!(octaves(&draft), [Some(1.0), Some(0.0), Some(-1.0)]);
        assert!(!set_preset_octave(&mut draft, 1.0), "the same octave changes nothing");
        // Held to the range, each on its own.
        assert!(set_preset_octave(&mut draft, -4.0));
        assert_eq!(octaves(&draft), [Some(-4.0), Some(-4.0), Some(-4.0)]);
    }

    #[test]
    fn a_preset_without_octaves_starts_from_zero() {
        let mut draft = Object::default();
        draft.insert("vco1", Value::Object(Object::default()));
        hydrate(&mut draft);
        assert!(set_preset_octave(&mut draft, -1.0));
        assert_eq!(octaves(&draft), [Some(-1.0); 3]);
    }
}
