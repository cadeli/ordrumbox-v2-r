//! Writing chords: one from the piano roll's grid menu, a progression from
//! its keyboard menu, each as one undo step.

use super::notes::new_note;
use super::{Editor, clear};
use crate::composition::{Progression, Voicing, progression_notes};
use ordrumbox_core::{Note, Track};

/// Add to `track` the notes of `chord` at step `at` (its beat, and the step in
/// it) that are not there yet; the indices of those added, the root's first
/// when it was added.
pub fn put_chord(track: &mut Track, (beat, beat_step): (i32, i32), chord: &Voicing) -> Vec<usize> {
    let mut added = Vec::new();
    for &pitch in &chord.pitches {
        let present = track.notes.iter().any(|n| n.is_at(beat, beat_step) && n.pitch == pitch);
        if !present {
            let note = Note { length_steps: chord.length_steps, ..new_note(track, beat, beat_step, pitch) };
            track.notes.push(note);
            added.push(track.notes.len() - 1);
        }
    }
    added
}

impl Editor {
    /// Add `chord` at `at`, as [`put_chord`] does, as one undo step; the
    /// indices of the notes added, none on a step the pattern does not have.
    pub fn add_chord(&mut self, p: usize, t: usize, at: (i32, i32), chord: &Voicing) -> Vec<usize> {
        let Some(pattern) = self.pattern_name(p).filter(|_| self.has_step(p, t, at)) else {
            return Vec::new();
        };
        self.edit_track(
            p,
            t,
            |track| format!("Add {} chord on {} in \"{pattern}\"", chord.name, track.name),
            None,
            |track| put_chord(track, at, chord),
        )
        .unwrap_or_default()
    }

    /// Replace the notes of track `t` by `progression` from `tonic` over the
    /// beats the track plays, its own within the pattern's (see
    /// [`progression_notes`]), its loop over them all, as one undo step; how
    /// many notes it wrote.
    pub fn write_progression(&mut self, p: usize, t: usize, progression: &Progression, tonic: f64) -> usize {
        let Some(pattern) = self.library.patterns.get(p) else { return 0 };
        let Some(track) = pattern.tracks.get(t) else { return 0 };
        let planned = progression_notes(progression, tonic, track.beat_count().min(pattern.beat_count()));
        if planned.is_empty() {
            return 0;
        }
        let pattern = pattern.display_name().to_owned();
        self.edit_track(
            p,
            t,
            |track| format!("Sequence \"{}\" on {} in \"{pattern}\"", progression.name, track.name),
            None,
            |track| {
                clear(track);
                let notes: Vec<_> = planned.iter().map(|&(beat, pitch)| new_note(track, beat, 0, pitch)).collect();
                track.notes.extend(notes);
                planned.len()
            },
        )
        .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use crate::composition::{Chord, PROGRESSIONS, Voicing};
    use crate::editor::Editor;
    use ordrumbox_core::Library;

    fn editor() -> Editor {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"keys","beatCount":8,"tracks":[{"name":"PIANO","beatCount":8,"notes":[{"beat":1,"pitch":4}]}]}]}"#,
        )
        .unwrap();
        Editor::new(library)
    }

    #[test]
    fn a_chord_is_one_undo_step_and_skips_the_pitches_there() {
        let mut e = editor();
        let added = e.add_chord(0, 0, (1, 0), &Voicing::of(Chord::Major7, 0.0));
        assert_eq!(added, [1, 2, 3], "the third was there");
        let pitches: Vec<f64> = e.library().patterns[0].tracks[0].notes.iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, [4.0, 0.0, 7.0, 11.0]);
        assert_eq!(e.history().undo_len(), 1);
        assert_eq!(e.undo().as_deref(), Some("Add major7 chord on PIANO in \"keys\""));
        assert_eq!(e.library().patterns[0].tracks[0].notes.len(), 1);
        assert_eq!(e.add_chord(0, 0, (1, 0), &Voicing::of(Chord::Minor, 4.0)).len(), 2);
        assert!(e.add_chord(0, 0, (1, 0), &Voicing::of(Chord::Minor, 4.0)).is_empty(), "already there");
        assert_eq!(e.history().undo_len(), 1);
    }

    #[test]
    fn a_progression_replaces_the_notes_in_one_undo_step() {
        let mut e = editor();
        let before = e.library().patterns[0].clone();
        let count = e.write_progression(0, 0, &PROGRESSIONS[0], 0.0);
        assert_eq!(count, 6, "two measures of triads");
        let notes = &e.library().patterns[0].tracks[0].notes;
        assert_eq!(notes.len(), 6);
        assert!(notes.iter().all(|n| n.step == 0 && (n.beat == 0 || n.beat == 4)));
        assert_eq!(e.history().undo_len(), 1);
        e.undo();
        assert_eq!(e.library().patterns[0], before);
    }

    #[test]
    fn a_progression_fits_the_beats_its_track_plays() {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"keys","beatCount":8,"tracks":[{"name":"PIANO","beatCount":4,"loopSteps":2}]}]}"#,
        )
        .unwrap();
        let mut e = Editor::new(library);
        assert_eq!(e.write_progression(0, 0, &PROGRESSIONS[0], 0.0), 3, "one measure: the track's four beats");
        let track = &e.library().patterns[0].tracks[0];
        assert!(track.notes.iter().all(|n| n.beat == 0));
        assert_eq!(track.loop_steps, Some(4 * track.steps_per_beat), "the loop over the track, not its old 2 steps");
    }
}
