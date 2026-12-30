//! The note a generator writes, whichever writes it.

use ordrumbox_core::steps::step_percent;
use ordrumbox_core::{Note, Track};

/// A note added with the generator's velocity: a default note at
/// `beat`/`beat_step` with its `stepPercent` on the track's current grid.
pub(crate) fn add_note(track: &mut Track, beat: i32, beat_step: i32, pitch: f64, velocity: f64) -> &mut Note {
    let step_percent = step_percent(beat_step, track.steps_per_beat());
    track.notes.push(Note {
        velocity,
        beat,
        step: beat_step,
        pitch,
        step_percent: Some(step_percent),
        ..Note::default()
    });
    let last = track.notes.len() - 1;
    &mut track.notes[last]
}
