//! Chords and chord progressions: what the piano roll's grid menu adds with
//! "Add … chord", and its keyboard menu writes with "Add sequence", one chord
//! per 4/4 measure.

use Chord::{Major, Minor};
use ordrumbox_core::num::step_index;
use ordrumbox_core::steps::BEATS_PER_MEASURE;

/// A chord: the piano roll's grid menu adds one, a progression is made of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chord {
    Minor,
    Major,
    Diminished,
    Major7,
    Minor7,
    Sus4,
    Seventh,
}

impl Chord {
    /// The chords the grid menu offers, in its order: the common triads
    /// first, then the enriched (seventh) ones.
    pub const ALL: [Self; 7] =
        [Self::Minor, Self::Major, Self::Diminished, Self::Major7, Self::Minor7, Self::Sus4, Self::Seventh];

    /// Its name in the menu and in messages (`Added minor chord`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Minor => "minor",
            Self::Major => "major",
            Self::Diminished => "diminished",
            Self::Major7 => "major7",
            Self::Minor7 => "minor7",
            Self::Sus4 => "sus4",
            Self::Seventh => "seventh",
        }
    }

    /// Its intervals in semitones from the root.
    #[must_use]
    pub const fn intervals(self) -> &'static [f64] {
        match self {
            Self::Minor => &[0.0, 3.0, 7.0],
            Self::Major => &[0.0, 4.0, 7.0],
            Self::Diminished => &[0.0, 3.0, 6.0],
            Self::Major7 => &[0.0, 4.0, 7.0, 11.0],
            Self::Minor7 => &[0.0, 3.0, 7.0, 10.0],
            Self::Sus4 => &[0.0, 5.0, 7.0],
            Self::Seventh => &[0.0, 4.0, 7.0, 10.0],
        }
    }
}

/// A chord as it is written on a track: what it is called, and its notes.
#[derive(Debug, Clone, PartialEq)]
pub struct Voicing {
    pub name: String,
    /// Its pitches, relative to the track, the root's first.
    pub pitches: Vec<f64>,
    /// How long its notes are held.
    pub length_steps: f64,
}

impl Voicing {
    /// `chord` from `root`, its notes a step long.
    #[must_use]
    pub fn of(chord: Chord, root: f64) -> Self {
        let pitches = chord.intervals().iter().map(|interval| root + interval).collect();
        Self { name: chord.name().to_owned(), pitches, length_steps: 1.0 }
    }
}

/// A progression: its chords as (chord, root in semitones from the tonic).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progression {
    pub id: &'static str,
    pub name: &'static str,
    pub chords: &'static [(Chord, i32)],
}

/// The standard progressions, which "Add sequence" offers.
pub const PROGRESSIONS: [Progression; 6] = [
    Progression { id: "pop", name: "I-V-vi-IV", chords: &[(Major, 0), (Major, 7), (Minor, 9), (Major, 5)] },
    Progression { id: "doo-wop", name: "I-vi-IV-V", chords: &[(Major, 0), (Minor, 9), (Major, 5), (Major, 7)] },
    Progression {
        id: "minor-natural",
        name: "i-VI-III-VII",
        chords: &[(Minor, 0), (Major, 8), (Major, 3), (Major, 10)],
    },
    Progression { id: "andalusian", name: "i-VII-VI-V", chords: &[(Minor, 0), (Major, 10), (Major, 8), (Major, 7)] },
    Progression { id: "canon", name: "I-V-vi-iii", chords: &[(Major, 0), (Major, 7), (Minor, 9), (Minor, 4)] },
    Progression { id: "ii-V-I", name: "ii-V-I", chords: &[(Minor, 2), (Major, 7), (Major, 0)] },
];

/// Progression `index`, wrapping both ways.
#[must_use]
pub fn progression(index: isize) -> &'static Progression {
    &PROGRESSIONS[step_index(0, index, PROGRESSIONS.len())]
}

/// The notes of `progression` from `tonic` (a pitch relative to the track)
/// over `beat_count` beats: each chord's notes on the first step of its
/// measure, as (beat, pitch). A progression without a chord has no note.
#[must_use]
pub fn progression_notes(progression: &Progression, tonic: f64, beat_count: i32) -> Vec<(i32, f64)> {
    let mut notes = Vec::new();
    let measures = (0..beat_count.max(0)).step_by(BEATS_PER_MEASURE as usize);
    for (beat, &(chord, root)) in measures.zip(progression.chords.iter().cycle()) {
        let root = tonic + f64::from(root);
        notes.extend(chord.intervals().iter().map(|interval| (beat, root + interval)));
    }
    notes
}
