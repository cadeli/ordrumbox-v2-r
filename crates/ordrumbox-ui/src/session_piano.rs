//! The computer keyboard played as a piano in the kit and synth editors: the
//! key held plays the sound selected, in the octave the user chose.

use super::Session;

/// The lowest and highest octave the keyboard reaches, from the octave of its first key.
const OCTAVES: std::ops::RangeInclusive<i8> = -3..=3;
/// Semitones in an octave.
const OCTAVE_SEMITONES: i8 = 12;

impl Session {
    /// The editors whose sound the keyboard plays: the kit editor (its
    /// sample) and the synth editor (its preset).
    pub fn piano_open(&self) -> bool {
        self.kit_editor_open() || self.synth_open()
    }

    /// A piano key `key` semitones above the first key of the keyboard:
    /// the sound selected, heard at that pitch in the current octave.
    pub fn piano_key(&mut self, key: u8) {
        let semitones = f64::from(self.piano_octave) * f64::from(OCTAVE_SEMITONES) + f64::from(key);
        if self.kit_editor_open() {
            self.kit_audition(semitones);
        } else {
            self.synth_audition(semitones);
        }
    }

    /// The keyboard `delta` octaves higher (lower when negative), within reach.
    pub fn piano_octave_step(&mut self, delta: i8) {
        self.piano_octave = self.piano_octave.saturating_add(delta).clamp(*OCTAVES.start(), *OCTAVES.end());
        self.message = format!("Piano octave {:+}", self.piano_octave);
    }
}
