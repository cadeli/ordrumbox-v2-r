//! Recording notes while the pattern plays: with recording on, a row key
//! (Q-P, the keys that hear the tracks) or a note played on a MIDI keyboard
//! also puts a note on its track, on the step of the pattern heard the playhead is nearest to
//! (folded into the track's loop when the track starts over within the pass);
//! with "Record off the grid" on, the note keeps how early or late it was
//! played (its shift). Each note is one undo step.

use super::Session;
use super::session_labels::beat_label;
use ordrumbox_core::Track;
use ordrumbox_core::pattern_engine::{loop_restart_step, pattern_pass_ticks, pattern_ticks};
use ordrumbox_core::steps::{TICK, step_to_beat};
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
    /// While the pattern shown waits for its turn, the note goes to the track
    /// of the same instrument in the one heard.
    pub fn record_note(&mut self, t: usize) {
        let heard = self.playback.playing_pattern().filter(|&p| p != self.pattern_index);
        let Some(heard) = heard.and_then(|p| self.editor.library().patterns.get(p)) else {
            return self.record_at(t, 0.0, None);
        };
        let Some(name) = self.track(t).map(|track| track.name.as_str()) else { return };
        match heard.tracks.iter().position(|track| track.name == name) {
            Some(t) => self.record_at(t, 0.0, None),
            None if self.transport.is_recording => {
                self.message = format!("recording: \"{}\" plays, it has no {name}", heard.display_name());
            }
            None => {}
        }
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
        if self.is_song_mode() || !self.playback.is_pattern_mode() {
            self.message = "recording: the pattern must play, in pattern mode".into();
            return;
        }
        let Some(playing) = self.playback.pattern_playing() else {
            self.message = "recording: Space plays the pattern first".into();
            return;
        };
        let (p, tick, end) = (playing.pattern_index(), playing.exact_tick(), playing.end_tick());
        let Some(pattern) = self.editor.library().patterns.get(p) else { return };
        let Some(track) = pattern.tracks.get(t) else { return };
        let steps_per_beat = track.steps_per_beat();
        // Where the next pass starts: its loop's start, or the pattern's.
        let own_loop = self.pattern_loop_region().filter(|l| l.pattern() == p).map(|l| l.first());
        let next = own_loop.filter(|&first| first < pattern_pass_ticks(pattern)).unwrap_or(0);
        let (nearest, late_steps) = playhead_step(tick, (next, end), steps_per_beat);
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

/// The step nearest to `tick` of a pattern, on a track of `steps_per_beat`
/// steps to a beat, and how late `tick` is on it, in steps (below 0: early).
/// The end of the pass, at tick `end`, is the start of the one after, at tick `next`.
fn playhead_step(tick: f64, (next, end): (u32, u32), steps_per_beat: i32) -> (i64, f64) {
    let steps_at = |tick: f64| tick * f64::from(steps_per_beat) / f64::from(TICK);
    let steps = steps_at(tick);
    let nearest = steps.round();
    let step = if nearest >= steps_at(f64::from(end)) { steps_at(f64::from(next)).ceil() } else { nearest };
    (step as i64, steps - nearest)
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
        // 4 beats of 4 steps, played whole.
        let at = |steps: f64| playhead_step(steps * f64::from(TICK) / 4.0, (0, 4 * TICK), 4);
        assert_eq!(at(0.0), (0, 0.0));
        assert_eq!(at(0.25), (0, 0.25));
        assert_eq!(at(0.75), (1, -0.25));
        assert_eq!(at(10.0), (10, 0.0));
        assert_eq!(beat_and_step(10, 4), (2, 2));
        assert_eq!(at(15.75), (0, -0.25), "nearer the next loop's start");
        // Another track's steps: three to a beat.
        assert_eq!(beat_and_step(playhead_step(1.75 * f64::from(TICK), (0, 4 * TICK), 3).0, 3), (1, 2));
        // A loop of beats 3 and 4: its end is its start.
        assert_eq!(playhead_step(3.99 * f64::from(TICK), (2 * TICK, 4 * TICK), 4).0, 8);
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
