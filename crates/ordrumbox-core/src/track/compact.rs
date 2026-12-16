//! Shortening a track to the shortest loop its notes repeat (the tools
//! panel's Compact Tracks).

use std::collections::HashMap;

use super::Track;
use crate::json::Value;
use crate::note::Note;
use crate::steps::absolute_step;

/// What a note sounds like, wherever it is:
/// every field but its beat and step — its `stepPercent` included, as in
/// the app every note has one, so only notes on the same step
/// of their beat compare equal.
fn audible_signature(note: &Note, steps_per_beat: i32) -> String {
    let mut signature: Vec<String> = note
        .table_fields()
        .into_iter()
        .filter(|field| !matches!(field.key, "beat" | "step"))
        .map(|field| format!("{}={}", field.key, field.value.to_json()))
        .collect();
    signature.push(format!("stepPercent={}", Value::from(note.step_percent(steps_per_beat)).to_json()));
    signature.join(",")
}

impl Track {
    /// Steps the track spans: its beats, widened to its last note.
    fn step_length(&self) -> i64 {
        let steps_per_beat = self.steps_per_beat();
        let last = self.notes.iter().map(|n| absolute_step(n.beat, n.step, steps_per_beat) + 1).max().unwrap_or(0);
        self.step_count().max(last)
    }

    /// The signatures of the notes on each step, `map` folding the steps.
    fn step_signatures<'a>(
        notes: impl Iterator<Item = &'a Note>,
        steps_per_beat: i32,
        map: impl Fn(i64) -> i64,
    ) -> HashMap<i64, String> {
        let mut steps: HashMap<i64, Vec<String>> = HashMap::new();
        for note in notes {
            let step = map(absolute_step(note.beat, note.step, steps_per_beat));
            if step >= 0 {
                steps.entry(step).or_default().push(audible_signature(note, steps_per_beat));
            }
        }
        steps
            .into_iter()
            .map(|(step, mut signatures)| {
                signatures.sort();
                (step, signatures.join("|"))
            })
            .collect()
    }

    /// Shorten the track to its shortest loop, when its notes repeat one
    /// (the tools panel's Compact Tracks): the
    /// loop point set, the notes past it removed, the rest sorted by step.
    /// The loop is taken only when it removes a note. Whether it changed.
    pub fn compact_loop(&mut self) -> bool {
        let steps_per_beat = self.steps_per_beat();
        let total = self.step_length();
        if total <= 1 || self.notes.is_empty() {
            return false;
        }
        let current = self.loop_steps.map(i64::from).filter(|&l| l > 0).unwrap_or(total);
        let step_of = |n: &Note| absolute_step(n.beat, n.step, steps_per_beat);
        let original = Self::step_signatures(self.notes.iter(), steps_per_beat, |s| s);
        let Some(loop_at) = (1..current).find(|&loop_at| {
            let looped =
                Self::step_signatures(self.notes.iter().filter(|n| step_of(n) < loop_at), steps_per_beat, |s| {
                    s % loop_at
                });
            (0..total).all(|step| original.get(&step) == looped.get(&(step % loop_at)))
        }) else {
            return false;
        };
        // A loop past every note (notes gathered at the track end) would
        // only move the loop point: nothing to compact.
        if self.notes.iter().all(|n| step_of(n) < loop_at) {
            return false;
        }
        // Below the loop already set, or below the track's steps: an `i32`.
        let Ok(loop_steps) = i32::try_from(loop_at) else {
            return false;
        };
        self.notes.retain(|n| step_of(n) < loop_at);
        self.notes.sort_by_key(step_of);
        self.loop_steps = Some(loop_steps);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A track of `beat_count` beats on a grid of `steps_per_beat`, a note on each of `steps`.
    fn with_notes(beat_count: i32, steps_per_beat: i32, steps: impl IntoIterator<Item = i32>) -> Track {
        let mut track = Track::new("KICK", beat_count, steps_per_beat);
        track.notes = steps
            .into_iter()
            .map(|s| Note { beat: s / steps_per_beat, step: s % steps_per_beat, ..Note::default() })
            .collect();
        track
    }

    #[test]
    fn a_loop_may_last_a_fractional_number_of_ticks() {
        // Every 4 steps at 5 a beat repeats (one `stepPercent` for all, so
        // swing does not tell them apart). 4 steps are 76.8 ticks: the
        // engine rounds each repeat from its own step, so the loop is exact.
        let mut track = with_notes(8, 5, (0..40).step_by(4));
        track.notes.iter_mut().for_each(|n| n.step_percent = Some(0.0));
        assert!(track.compact_loop());
        assert_eq!(track.loop_steps, Some(4));
        assert_eq!(track.notes.len(), 1);
    }

    #[test]
    fn a_loop_that_removes_no_note_is_not_set() {
        // Notes gathered at the end: a loop just past them would repeat
        // nothing, only move the loop point.
        let mut track = with_notes(4, 4, [12, 13]);
        let before = track.clone();
        assert!(!track.compact_loop());
        assert_eq!(track, before);
    }
}
