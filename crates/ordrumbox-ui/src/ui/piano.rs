//! The piano keyboard: which keys play which note. Keys are read by their
//! place on the keyboard, not by the letter they print, so the same two rows
//! are the piano on QWERTY, AZERTY, QWERTZ or any other layout.

use crate::ui_input::Key;

/// The lower row, from its first key: Z S X D C V G B H N J M , L . are
/// C C# D D# E F F# G G# A A# B C C# D (the white keys of the bottom row, the
/// black ones of the row above).
const LOWER_ROW: [Key; 15] = [
    Key::Letter('Z'),
    Key::Letter('S'),
    Key::Letter('X'),
    Key::Letter('D'),
    Key::Letter('C'),
    Key::Letter('V'),
    Key::Letter('G'),
    Key::Letter('B'),
    Key::Letter('H'),
    Key::Letter('N'),
    Key::Letter('J'),
    Key::Letter('M'),
    Key::Comma,
    Key::Letter('L'),
    Key::Period,
];

/// The upper row, an octave above the lower one: Q 2 W 3 E R 5 T 6 Y 7 U I 9 O 0 P.
const UPPER_ROW: [Key; 17] = [
    Key::Letter('Q'),
    Key::Digit(2),
    Key::Letter('W'),
    Key::Digit(3),
    Key::Letter('E'),
    Key::Letter('R'),
    Key::Digit(5),
    Key::Letter('T'),
    Key::Digit(6),
    Key::Letter('Y'),
    Key::Digit(7),
    Key::Letter('U'),
    Key::Letter('I'),
    Key::Digit(9),
    Key::Letter('O'),
    Key::Digit(0),
    Key::Letter('P'),
];

/// Semitones from the first key of the lower row to the first of the upper one.
const UPPER_ROW_START: usize = 12;

/// The piano key a physical key is: its semitones above the keyboard's first.
pub(super) fn piano_key(code: Key) -> Option<u8> {
    let key = LOWER_ROW
        .iter()
        .position(|&k| k == code)
        .or_else(|| UPPER_ROW.iter().position(|&k| k == code).map(|i| i + UPPER_ROW_START))?;
    u8::try_from(key).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_rows_are_one_chromatic_scale_an_octave_apart() {
        assert_eq!(piano_key(Key::Letter('Z')), Some(0));
        assert_eq!(piano_key(Key::Letter('M')), Some(11));
        assert_eq!(piano_key(Key::Comma), Some(12));
        assert_eq!(piano_key(Key::Letter('Q')), Some(12));
        assert_eq!(piano_key(Key::Digit(2)), Some(13));
        assert_eq!(piano_key(Key::Letter('P')), Some(28));
        assert_eq!(piano_key(Key::Letter('A')), None);
        assert_eq!(piano_key(Key::Space), None);
    }
}
