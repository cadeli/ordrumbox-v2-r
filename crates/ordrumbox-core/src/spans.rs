//! How far each note of a track reaches: the span its euclidean fill covers,
//! and the hits that makes. What plays, what varies and what the piano roll
//! draws read it here.

use crate::note::Note;
use crate::num::non_negative;
use crate::steps::absolute_step;
use crate::track::Track;

/// End (exclusive step) of the span a note's euclidean fill covers: the next
/// occupied step of the track, the loop point if it comes first, else the
/// track end. Built once per track and pass.
#[derive(Debug)]
pub struct SpanResolver {
    /// The steps with a note, in order.
    occupied: Vec<i64>,
    last: i64,
    loop_at: Option<i64>,
    steps_per_beat: i32,
}

impl SpanResolver {
    /// The resolver of `track`'s notes.
    pub fn new(track: &Track) -> Self {
        let steps_per_beat = track.steps_per_beat();
        let mut occupied: Vec<i64> =
            track.notes.iter().map(|n| absolute_step(n.beat, n.step, steps_per_beat)).collect();
        occupied.sort_unstable();
        Self { occupied, last: track.step_count(), loop_at: track.loop_steps.map(i64::from), steps_per_beat }
    }

    /// End (exclusive step) of the span of `note`, a note of the track.
    pub fn end(&self, note: &Note) -> i64 {
        let first = absolute_step(note.beat, note.step, self.steps_per_beat);
        let next = self.occupied.get(self.occupied.partition_point(|&step| step <= first));
        let end = next.copied().filter(|&step| step < self.last).unwrap_or(self.last);
        match self.loop_at {
            Some(loop_at) if loop_at > first && loop_at < end => loop_at,
            _ => end,
        }
    }

    /// The hits of a euclidean fill of `pulses` on `note`, itself included:
    /// one a step at most, up to the end of its span.
    pub(crate) fn onset_count(&self, note: &Note, pulses: i32) -> i64 {
        let span = self.end(note) - absolute_step(note.beat, note.step, self.steps_per_beat);
        i64::from(pulses).min(span).max(1)
    }

    /// The most hits `note` plays each time it sounds: itself, its repeats
    /// and its fill.
    pub(crate) fn hit_count(&self, note: &Note) -> usize {
        let fill_count = self.onset_count(note, note.euclidean_pulses) - 1;
        non_negative(note.retrigger_count.max(1)).saturating_add(usize::try_from(fill_count).unwrap_or(usize::MAX))
    }
}
