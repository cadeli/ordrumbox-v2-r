//! Recording notes while the pattern plays: with recording on, a row key
//! (Q-P, the keys that hear the tracks) or a note played on a MIDI keyboard
//! also puts a note on its track, on the step the playhead is nearest to
//! (folded into the track's loop when the track starts over within the pass);
//! with "Record off the grid" on, the note keeps how early or late it was
//! played (its shift). Each note is one undo step.

use super::Session;
use super::session_labels::beat_label;
use ordrumbox_core::Track;
use ordrumbox_core::pattern_engine::{loop_restart_step, pattern_ticks};
use ordrumbox_core::steps::step_to_beat;
use ordrumbox_engine::Mode;
use ordrumbox_logic::Played;

impl Session {
    /// Whether the keys and MIDI notes played are recorded.
    pub fn is_recording(&self) -> bool {
        self.transport.is_recording
    }

    /// Ctrl+R: recording on or off.
    pub fn toggle_record(&mut self) {
        self.transport.is_recording = !self.transport.is_recording;
        self.message = match (self.transport.is_recording, self.is_playing()) {
            (false, _) => "recording off".into(),
            (true, true) => "recording: hit Q-P for the tracks, each key puts a note on the step".into(),
            (true, false) => "recording: Space plays, then hit Q-P for the tracks".into(),
        };
    }

    /// Play > Record off the grid: recorded notes keep the timing played, or
    /// go on the step.
    pub fn toggle_record_timing(&mut self) {
        self.transport.keeps_record_timing = !self.transport.keeps_record_timing;
        self.message = if self.transport.keeps_record_timing {
            "recording off the grid: a note keeps how early or late it was played".into()
        } else {
            "recording on the grid: a note goes on the nearest step".into()
        };
    }

    /// A row key hit while recording: a note on track `t` at the playhead.
    /// Nothing happens when recording is off; hitting it with nothing
    /// playing, in the song panel, or on a step that has a note says so.
    pub fn record_note(&mut self, t: usize) {
        self.record_at(t, 0.0, None);
    }

    /// A MIDI note played (key `key` of channel `channel`, `velocity` 0–1):
    /// recorded on the track of the pattern that key plays, at its pitch and
    /// its velocity, when recording.
    pub fn midi_note(&mut self, channel: u8, key: u8, velocity: f32) {
        if !self.transport.is_recording {
            return;
        }
        match self.playback.midi_track(&self.editor, channel, key) {
            Some((t, pitch)) => self.record_at(t, pitch, Some(f64::from(velocity))),
            None => self.message = format!("recording: no track plays MIDI key {key}"),
        }
    }

    fn record_at(&mut self, t: usize, pitch: f64, velocity: Option<f64>) {
        if !self.transport.is_recording {
            return;
        }
        let p = match self.playback.mode() {
            Some(Mode::Pattern(p)) if !self.is_song_mode() => p,
            _ => {
                self.message = "recording: the pattern must play, in pattern mode".into();
                return;
            }
        };
        let Some(position) = self.playback.position().filter(|_| self.is_playing()) else {
            self.message = "recording: Space plays the pattern first".into();
            return;
        };
        let Some(pattern) = self.editor.library().patterns.get(p) else { return };
        let Some(track) = pattern.tracks.get(t) else { return };
        let steps_per_beat = track.steps_per_beat();
        let total_steps = i64::from(pattern.beat_count()) * i64::from(steps_per_beat);
        let (nearest, late_steps) = playhead_step(position.frame, position.frames, total_steps);
        let (beat, step) = beat_and_step(in_loop(nearest, track, pattern_ticks(pattern)), steps_per_beat);
        if track.notes.iter().any(|n| n.is_at(beat, step) && n.pitch == pitch) {
            self.message = format!("{} at {}: a note is there already", track.name, beat_label(beat, step));
            return;
        }
        let name = track.name.clone();
        let shift_steps = if self.transport.keeps_record_timing { late_steps } else { 0.0 };
        if self.editor.add_note_played(p, t, beat, step, Played { pitch, velocity, shift_steps }).is_some() {
            self.edited();
            self.message = format!("recorded {name} at {}", beat_label(beat, step));
        }
    }
}

/// The step of a track nearest to `frame` of a pass of `frames` over `total`
/// steps, and how late `frame` is on that step, in steps (below 0: early):
/// the end of the pass is the first step of the next one.
fn playhead_step(frame: u64, frames: u64, total: i64) -> (i64, f64) {
    if frames == 0 {
        return (0, 0.0);
    }
    // Rounded to the nearest step, in integers: (2·frame·total + frames) / 2·frames.
    let scaled = (2 * u128::from(frame) * total as u128 + u128::from(frames)) / (2 * u128::from(frames));
    let nearest = i64::try_from(scaled).unwrap_or(0);
    let late_steps = frame as f64 * total as f64 / frames as f64 - nearest as f64;
    (nearest.rem_euclid(total), late_steps)
}

/// `step` of a pass of `pattern_ticks` taken into `track`'s loop when the
/// track starts over within the pass: written there, every loop plays it.
fn in_loop(step: i64, track: &Track, pattern_ticks: i64) -> i64 {
    loop_restart_step(track, pattern_ticks).map_or(step, |loop_steps| step.rem_euclid(loop_steps))
}

/// The beat and the step in its beat of absolute `step`, on a grid of `steps_per_beat`.
fn beat_and_step(step: i64, steps_per_beat: i32) -> (i32, i32) {
    let (beat, beat_step) = step_to_beat(step, steps_per_beat);
    (i32::try_from(beat).unwrap_or(0), i32::try_from(beat_step).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::steps::beat_ticks;

    #[test]
    fn the_playhead_snaps_to_the_nearest_step_and_the_end_wraps() {
        // 4 beats of 4 steps over 1600 frames: a step is 100 frames.
        assert_eq!(playhead_step(0, 1600, 16), (0, 0.0));
        assert_eq!(playhead_step(49, 1600, 16), (0, 0.49));
        assert_eq!(playhead_step(51, 1600, 16), (1, -0.49));
        assert_eq!(playhead_step(1000, 1600, 16), (10, 0.0));
        assert_eq!(beat_and_step(10, 4), (2, 2));
        assert_eq!(playhead_step(1590, 1600, 16).0, 0, "nearer the next loop's start");
        assert!((playhead_step(1590, 1600, 16).1 + 0.1).abs() < 1e-9, "a tenth of a step early");
        assert_eq!(playhead_step(100, 0, 16), (0, 0.0));
        // Another track's steps: three to a beat.
        assert_eq!(beat_and_step(playhead_step(700, 1600, 12).0, 3), (1, 2));
    }

    #[test]
    fn a_note_played_past_a_short_loop_goes_into_it() {
        let ticks = beat_ticks(4);
        // A loop of 2 beats in a pattern of 4: step 13 (beat 3) is step 5 of the loop.
        let two = Track { beat_count: 4, steps_per_beat: 4, loop_steps: Some(8), ..Track::default() };
        assert_eq!(in_loop(13, &two, ticks), 5);
        // A track of 3 beats, no loop point: it starts over at step 12.
        let short = Track { beat_count: 3, loop_steps: None, ..two.clone() };
        assert_eq!(in_loop(13, &short, ticks), 1);
        // A loop over the whole pattern keeps the step.
        let whole = Track { loop_steps: Some(16), ..two };
        assert_eq!(in_loop(13, &whole, ticks), 13);
    }
}
