//! The chords that fit a key: one built on each degree of its scale, by
//! thirds, with its name and how it feels in that key.

use ordrumbox_core::midi_keys::{MIDDLE_C_KEY, pitch_class_name};
use ordrumbox_core::scales::{MAJOR, OCTAVE};

/// The degrees of a scale that chords are built on.
pub const DEGREE_COUNT: usize = 7;

/// How many notes a chord of the wheel can have.
pub const CHORD_SIZES: [usize; 3] = [3, 4, 5];

/// The scale the chords come from when the key's has too few degrees, or too
/// many, to build on every one, and has a minor third.
const NATURAL_MINOR: [i32; DEGREE_COUNT] = [0, 2, 3, 5, 7, 8, 10];

/// The root of a chord is at most this far under middle C, else within the octave from there.
const ROOTS_UNDER_MIDDLE_C: i32 = 5;

/// How a major and a minor chord feels on each degree of the scale.
const MAJOR_MOODS: [&str; DEGREE_COUNT] = ["home", "bright", "bright", "warm", "lift", "warm", "lift"];
const MINOR_MOODS: [&str; DEGREE_COUNT] = ["home", "soft", "sad", "soft", "sad", "sad", "dark"];
/// How a diminished or an augmented one feels, whatever its degree.
const TENSE: &str = "tense";

/// A chord of a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WheelChord {
    /// `Em7`: its root and its kind.
    pub name: String,
    /// How it feels in the key, in a word.
    pub mood: &'static str,
    /// The MIDI key of its root, near middle C.
    pub root: i32,
    /// Its notes, in semitones from its root, going up.
    pub intervals: Vec<i32>,
}

/// The degrees chords are built on for a scale of `steps`: its own when it
/// has seven; for a pentatonic or a blues scale, those of the minor or the
/// major scale round it, by its third.
fn chord_degrees(steps: &[i32]) -> [i32; DEGREE_COUNT] {
    let is_minor = steps.contains(&3) && !steps.contains(&4);
    steps.try_into().unwrap_or(if is_minor { NATURAL_MINOR } else { MAJOR })
}

/// The chords of `note_count` notes on each degree of the key `key`
/// semitones above C, in the scale of `steps`: the key's own first.
#[must_use]
pub fn wheel_chords(key: i32, steps: &[i32], note_count: usize) -> [WheelChord; DEGREE_COUNT] {
    let degrees = chord_degrees(steps);
    std::array::from_fn(|degree| {
        // Every other degree up the scale, over the octaves.
        let at = |i: usize| degrees[i % DEGREE_COUNT] + (i / DEGREE_COUNT) as i32 * OCTAVE;
        let intervals: Vec<i32> = (0..note_count).map(|third| at(degree + 2 * third) - degrees[degree]).collect();
        let above = (key + degrees[degree] + ROOTS_UNDER_MIDDLE_C).rem_euclid(OCTAVE);
        let root = MIDDLE_C_KEY - ROOTS_UNDER_MIDDLE_C + above;
        let mood = match intervals.as_slice() {
            [_, 3, 7, ..] => MINOR_MOODS[degree],
            [_, 4, 7, ..] => MAJOR_MOODS[degree],
            _ => TENSE,
        };
        WheelChord { name: format!("{}{}", pitch_class_name(root), kind_name(&intervals)), mood, root, intervals }
    })
}

/// What a chord of these notes is called after its root: nothing for a major
/// triad, `m7`, `maj9`…
fn kind_name(intervals: &[i32]) -> String {
    let triad = match intervals {
        [_, 3, 6, ..] => "dim",
        [_, 3, _, ..] => "m",
        [_, _, 8, ..] => "+",
        _ => "",
    };
    let Some(&seventh) = intervals.get(3) else { return triad.to_owned() };
    // A chord with a ninth is called by it: `Em9`, but `Em7b9`, as its ninth is not the usual one.
    let (number, ninth) = match intervals.get(4) {
        Some(14) => ("9", ""),
        Some(13) => ("7", "b9"),
        Some(15) => ("7", "#9"),
        _ => ("7", ""),
    };
    let (kind, fifth) = match (triad, seventh) {
        ("dim", 10) => ("m", "b5"),
        ("m", 11) => ("mM", ""),
        (triad, 11) => (if triad == "+" { "+maj" } else { "maj" }, ""),
        (triad, _) => (triad, ""),
    };
    format!("{kind}{number}{fifth}{ninth}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HARMONIC_MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];

    fn names(key: i32, steps: &[i32], note_count: usize) -> Vec<String> {
        wheel_chords(key, steps, note_count).into_iter().map(|chord| chord.name).collect()
    }

    #[test]
    fn the_chords_of_a_key_are_called_as_musicians_do() {
        assert_eq!(names(0, &MAJOR, 3), ["C", "Dm", "Em", "F", "G", "Am", "Bdim"]);
        assert_eq!(names(4, &NATURAL_MINOR, 3), ["Em", "F#dim", "G", "Am", "Bm", "C", "D"]);
        assert_eq!(names(0, &MAJOR, 4), ["Cmaj7", "Dm7", "Em7", "Fmaj7", "G7", "Am7", "Bm7b5"]);
        assert_eq!(names(0, &MAJOR, 5), ["Cmaj9", "Dm9", "Em7b9", "Fmaj9", "G9", "Am9", "Bm7b5b9"]);
        assert_eq!(names(9, &HARMONIC_MINOR, 4), ["AmM7", "Bm7b5", "C+maj7", "Dm7", "E7", "Fmaj7", "G#dim7"]);
    }

    #[test]
    fn a_scale_without_seven_degrees_borrows_the_chords_round_it() {
        let (blues, pentatonic) = ([0, 3, 5, 6, 7, 10], [0, 2, 4, 7, 9]);
        assert_eq!(names(9, &blues, 3), names(9, &NATURAL_MINOR, 3));
        assert_eq!(names(9, &pentatonic, 3), names(9, &MAJOR, 3));
        assert_eq!(names(0, &[0], 3), names(0, &MAJOR, 3));
    }

    #[test]
    fn every_root_is_near_middle_c_and_the_key_s_own_is_home() {
        for key in 0..OCTAVE {
            for note_count in CHORD_SIZES {
                let chords = wheel_chords(key, &NATURAL_MINOR, note_count);
                assert_eq!(chords[0].mood, "home");
                assert_eq!(chords[1].mood, TENSE);
                for chord in chords {
                    assert!((55..67).contains(&chord.root), "{chord:?}");
                    assert_eq!(chord.intervals.len(), note_count);
                    assert!(chord.intervals.is_sorted_by(|a, b| a < b), "{chord:?}");
                }
            }
        }
    }
}
