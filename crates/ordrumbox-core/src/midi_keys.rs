//! Pitch: MIDI key numbers and their names, the key pitch 0 sounds at, the
//! piano roll's range, and the playback rate of a transposition.

/// Names of the twelve pitch classes, from C, sharps for the black keys.
pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// The key of pitch 0 without a root note: C3, as MIDI files are read and
/// written and as a sample or a synth plays it at its own rate.
pub const C3_KEY: f64 = 48.0;

/// The General MIDI drum channel (channel 10, 9 from 0).
pub const DRUM_CHANNEL: u8 = 9;

/// The keys a MIDI note can name.
pub const MIDI_KEYS: std::ops::RangeInclusive<i32> = 0..=127;

/// Middle C (C4), as a MIDI key.
pub const MIDDLE_C_KEY: i32 = 60;
/// Middle C (C4): the key the piano roll shows pitch 0 at.
pub const MIDDLE_C: f64 = MIDDLE_C_KEY as f64;
/// Lowest key of the piano roll (C0), as a MIDI key.
pub const ROLL_LOWEST_KEY: i32 = 12;
/// Lowest key of the piano roll (C0).
pub const ROLL_KEY_MIN: f64 = ROLL_LOWEST_KEY as f64;
/// Highest key of the piano roll (C8).
pub const ROLL_KEY_MAX: f64 = 108.0;
/// Keys of the piano roll, both ends included.
pub const ROLL_KEY_COUNT: i32 = (ROLL_KEY_MAX - ROLL_KEY_MIN) as i32 + 1;

/// The name of the pitch class of `key` (`C#` for 61).
#[must_use]
pub fn pitch_class_name(key: i32) -> &'static str {
    // `rem_euclid(12)` is in 0..12: a valid index.
    NOTE_NAMES[key.rem_euclid(12) as usize]
}

/// The octave of `key`, C4 = 60 (MIDI 0 is in octave −1).
#[must_use]
pub fn octave(key: i32) -> i32 {
    key.div_euclid(12) - 1
}

/// The name of `key` with its octave: `C4` for 60, `A#-1` for 10.
#[must_use]
pub fn key_name(key: i32) -> String {
    format!("{}{}", pitch_class_name(key), octave(key))
}

/// The key of a name such as `C3` or `f#2` (any case), C4 = 60; an octave
/// whose key would not fit an `i32` is refused.
pub fn parse_key_name(text: &str) -> Result<i32, String> {
    let split = text.find(|c: char| c.is_ascii_digit() || c == '-').ok_or_else(|| format!("{text} has no octave"))?;
    let (name, octave) = text.split_at(split);
    let semitone = NOTE_NAMES
        .iter()
        .zip(0..)
        .find_map(|(n, semitone)| n.eq_ignore_ascii_case(name).then_some(semitone))
        .ok_or_else(|| format!("{name} is not a note name"))?;
    let octave: i32 = octave.parse().map_err(|_| format!("{octave} is not an octave"))?;
    octave
        .checked_add(1)
        .and_then(|octave| octave.checked_mul(12))
        .and_then(|key| key.checked_add(semitone))
        .ok_or_else(|| format!("octave {octave} is out of range"))
}

/// Playback-rate ratio of a transposition in semitones.
#[must_use]
pub fn semitone_ratio(semitones: f64) -> f64 {
    (semitones / 12.0).exp2()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_named_with_their_octave() {
        let names = [
            (-2, "A#-2"),
            (0, "C-1"),
            (1, "C#-1"),
            (11, "B-1"),
            (12, "C0"),
            (21, "A0"),
            (48, "C3"),
            (59, "B3"),
            (60, "C4"),
            (61, "C#4"),
            (69, "A4"),
            (108, "C8"),
            (127, "G9"),
        ];
        for (key, name) in names {
            assert_eq!(key_name(key), name);
        }
    }

    #[test]
    fn names_read_back_as_their_keys() {
        for key in -12..128 {
            assert_eq!(parse_key_name(&key_name(key)), Ok(key));
        }
        assert_eq!(parse_key_name("f#2"), Ok(42));
        assert!(parse_key_name("H2").is_err());
        assert!(parse_key_name("C").is_err());
        assert!(parse_key_name("C999999999").is_err());
        assert!(parse_key_name("C-999999999").is_err());
    }

    #[test]
    fn the_roll_spans_c0_to_c8() {
        assert_eq!(ROLL_KEY_COUNT, 97);
        assert_eq!((key_name(ROLL_KEY_MIN as i32), key_name(ROLL_KEY_MAX as i32)), ("C0".to_owned(), "C8".to_owned()));
        assert_eq!(key_name(C3_KEY as i32), "C3");
    }
}
