//! The sketches of the demo browser: a pattern as its notes, a line per
//! track, and a song as the ribbon of its clips, a colour per pattern.

use ordrumbox_core::pattern_engine::played_steps;
use ordrumbox_core::steps::{absolute_step, beat_ticks};
use ordrumbox_core::{Pattern, Song, Track};

use crate::canvas::Canvas;
use crate::panel;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, Rgb};

/// The longest part of a pattern a sketch shows, in beats: its notes stay
/// apart in the width of a tile.
const MAX_BEATS: i32 = 16;
/// The highest a track's line and the widest a note get, in scale units.
const MAX_LINE: i32 = 7;
const MAX_NOTE: i32 = 8;

/// The notes of `pattern` in `r`, its first beats when it is long: a line
/// per track that has notes, in the colour `color` gives the track.
pub(super) fn draw_pattern(canvas: &mut Canvas, pattern: &Pattern, r: Rect, color: impl Fn(&Track) -> Rgb, s: Scale) {
    let beat_count = pattern.beat_count().clamp(1, MAX_BEATS);
    let tracks: Vec<&Track> = pattern.tracks.iter().filter(|track| !track.notes.is_empty()).collect();
    // As many lines as fit, each at least a scale unit high.
    let line_count = tracks.len().min(usize::try_from(r.h / s.px().max(1)).unwrap_or(0));
    if line_count == 0 {
        return;
    }
    let line_h = (r.h / line_count as i32).min(MAX_LINE * s).max(1);
    let gap = if line_h > 2 * s.px() { s.px() } else { 0 };
    // Most of a sixteenth, so that two in a row stay apart.
    let sixteenth_w = r.w / (4 * beat_count);
    let note_w = (sixteenth_w * 3 / 4).clamp(s.px(), MAX_NOTE * s);
    for (line, track) in tracks.into_iter().take(line_count).enumerate() {
        let (y, color) = (r.y + line as i32 * line_h, color(track));
        for beat in note_beats(track, beat_count) {
            let x = r.x + (beat / f64::from(beat_count) * f64::from(r.w)) as i32;
            canvas.fill_rect(x, y, note_w.min(r.right() - x), line_h - gap, color);
        }
    }
}

/// Where the notes of `track` play in the first `beat_count` beats, each
/// time its loop does.
fn note_beats(track: &Track, beat_count: i32) -> Vec<f64> {
    let steps_per_beat = track.steps_per_beat();
    let steps = track.notes.iter().flat_map(|note| {
        let step = absolute_step(note.beat, note.step, steps_per_beat);
        played_steps(track, step, beat_ticks(beat_count))
    });
    steps.map(|step| step as f64 / f64::from(steps_per_beat)).collect()
}

/// The clips of `song` in `r`, along its length: each in the colour of its
/// pattern, by the order they come in.
pub(super) fn draw_song(canvas: &mut Canvas, song: &Song, r: Rect, s: Scale) {
    let length = song.length_measures();
    if length <= 0.0 {
        return;
    }
    let x_at = |measure: f64| r.x + ((measure / length).min(1.0) * f64::from(r.w)) as i32;
    let mut seen: Vec<&str> = Vec::new();
    for clip in &song.clips {
        let pattern_id = clip.pattern_id.as_str();
        let index = seen.iter().position(|id| *id == pattern_id).unwrap_or_else(|| {
            seen.push(pattern_id);
            seen.len() - 1
        });
        let (left, right) = (x_at(f64::from(clip.start_measure)), x_at(clip.end_measure()));
        let w = right - left - s.px();
        if w > 0 {
            panel::fill_rounded(canvas, Rect::new(left, r.y, w, r.h), theme::in_turn(index), 2 * s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;

    #[test]
    fn a_short_loop_is_sketched_as_often_as_it_plays() {
        let text = r#"{"patterns":[{"id":"a","beatCount":4,"tracks":[{"name":"KICK","loopLength":4,
            "notes":[{"beat":0,"step":2}]}]}]}"#;
        let library = Library::parse(text).unwrap().0;
        assert_eq!(note_beats(&library.patterns[0].tracks[0], 4), [0.5, 1.5, 2.5, 3.5]);
    }
}
