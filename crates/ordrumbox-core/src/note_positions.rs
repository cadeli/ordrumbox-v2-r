//! Where a note's sub-events fall: its
//! retriggers or arpeggio steps, then its euclidean fills — what the piano
//! roll draws as ghosts and lights while playing.

use crate::pattern_engine::SpanResolver;
use crate::rng::Rng;
use crate::steps::absolute_step;
use crate::sub_events::{SubEvent, sub_events};
use crate::{Note, Track, arp};

/// What a sub-event comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubKind {
    /// A retrigger, or an arpeggio step.
    Retrigger,
    /// A euclidean fill.
    Euclidean,
}

/// One sub-event of a note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubPosition {
    /// Absolute step in the track.
    pub step: i64,
    pub kind: SubKind,
    /// The arpeggio's offset from the note, semitones (0 without one).
    pub pitch_offset: f64,
}

/// The sub-events of `note` before `total_steps`.
/// `span` is the track's (built once per pass); a `random` arpeggio draws
/// its order from `rng`.
pub fn sub_positions(
    note: &Note,
    track: &Track,
    total_steps: i64,
    span: &SpanResolver,
    rng: &mut Rng,
) -> Vec<SubPosition> {
    let base = absolute_step(note.beat, note.step, track.steps_per_beat());
    let sequence = arp::sequence(&note.arp, rng);
    let offset = |index: usize| sequence.as_ref().map_or(0.0, |s| s[index % s.len()]);
    let events = sub_events(note, sequence.as_deref(), span.end(note) - base);
    let positions = events.into_iter().map(|event| match event {
        // The engine plays it on its tick: drawn on the step nearest.
        SubEvent::Repeat { index, offset_steps } => SubPosition {
            step: (base as f64 + offset_steps).round() as i64,
            kind: SubKind::Retrigger,
            pitch_offset: offset(index),
        },
        SubEvent::Fill { index, steps } => {
            SubPosition { step: base + steps, kind: SubKind::Euclidean, pitch_offset: offset(index) }
        }
    });
    positions.filter(|position| position.step < total_steps).collect()
}
