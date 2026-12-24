//! Where a note's sub-events fall, before any chance is drawn: its repeats
//! (or the steps of its arpeggio) and its euclidean fill. The engine draws
//! its chances on them and the piano roll draws them as ghosts, so what is
//! shown is what plays.

use crate::note::Note;
use crate::num::non_negative;
use crate::{arp, euclidean};

/// A sub-event of a note, from where the note sounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SubEvent {
    /// The `index`-th repeat or arpeggio step, from 1, `offset_steps` after
    /// the note: between two steps where the spacing is fractional.
    Repeat { index: usize, offset_steps: f64 },
    /// An onset of the euclidean fill, `steps` after the note; `index` is its
    /// place in the arpeggio, after the repeats.
    Fill { index: usize, steps: i64 },
}

/// How many times `note` plays from its own step, itself included: the
/// notes of its arpeggio when it has a `sequence`, else its retriggers.
#[must_use]
pub fn played_count(note: &Note, sequence: Option<&[f64]>) -> usize {
    match sequence {
        Some(_) => arp::note_count(note.retrigger_count),
        None => non_negative(note.retrigger_count),
    }
}

/// The sub-events of `note`, played with the arpeggio `sequence` if it has
/// one, its fill over the `span_steps` to the end of its span: the repeats
/// in order, then the fill in order, the order the engine draws them in.
#[must_use]
pub fn sub_events(note: &Note, sequence: Option<&[f64]>, span_steps: i64) -> Vec<SubEvent> {
    let count = played_count(note, sequence);
    let spacing = note.retrigger_spacing.steps();
    let repeats = (1..count).map(|index| SubEvent::Repeat { index, offset_steps: index as f64 * spacing });
    let fills = if note.euclidean_pulses > 0 {
        euclidean::fill_positions(0, span_steps, note.euclidean_pulses, note.euclidean_rotation)
    } else {
        Vec::new()
    };
    let fills = fills.into_iter().enumerate().map(|(k, steps)| SubEvent::Fill { index: count + k, steps });
    repeats.chain(fills).collect()
}
