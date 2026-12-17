//! The loop and the play cursor of a pattern, set on the ruler of the grid
//! and of the piano roll as the song's are on its ruler: a drag selects the
//! steps it plays (and turns the loop on), a drag on one of its ends moves
//! that end, and a click without a drag puts the play cursor on the step
//! clicked (the pattern goes on from there at once when it plays, and plays
//! from there next time). A right-click opens the loop's menu.

use super::Session;
use super::session_transport::LoopSpan;
use crate::edge::Edge;
use crate::gesture::is_drag_start_along;
use crate::menu_action::LoopTarget;
use crate::pattern_ruler::{LoopMarks, PatternRuler, RulerMarks, step_tick};
use crate::scale::Scale;
use ordrumbox_core::Track;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::track::DEFAULT_STEPS_PER_BEAT;
use ordrumbox_engine::{Mode, PatternLoop};

/// A press on a pattern's ruler, held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PatternLoopDrag {
    /// A new loop from step `anchor`, pressed at `press_x`; `started` once the pointer has really moved.
    New { anchor: u32, press_x: i32, is_started: bool },
    /// An end of the loop, moved.
    End(Edge),
}

/// A position in a pattern, as beats and steps: `2` for a beat's start, `2.3` for its third step.
fn position_text(tick: u32, steps_per_beat: i32) -> String {
    let (beat, in_beat) = (tick / TICK + 1, tick % TICK);
    if in_beat == 0 {
        return beat.to_string();
    }
    let step = in_beat * u32::try_from(steps_per_beat.max(1)).unwrap_or(1) / TICK + 1;
    format!("{beat}.{step}")
}

impl Session {
    /// The loop of the pattern shown, on or off.
    pub(super) fn pattern_loop_marks(&self) -> Option<LoopMarks> {
        let LoopSpan { of: id, first, end } = self.transport.pattern_loop.as_ref()?;
        (self.is_shown_pattern(id) && first < end).then_some(LoopMarks {
            first: *first,
            end: *end,
            is_on: self.transport.is_loop_on,
        })
    }

    /// Whether pattern `id` is the one shown.
    fn is_shown_pattern(&self, id: &str) -> bool {
        self.pattern().is_some_and(|p| p.id == id)
    }

    /// The tick of the pattern shown its play cursor is at: where it plays
    /// from. 0 when the cursor is on another pattern, or past the end of this one.
    pub(super) fn pattern_cursor(&self) -> u32 {
        let total = self.pattern().map_or(0, |p| p.beat_count().unsigned_abs() * TICK);
        self.transport
            .pattern_cursor
            .as_ref()
            .filter(|(id, tick)| self.is_shown_pattern(id) && *tick < total)
            .map_or(0, |(_, tick)| *tick)
    }

    /// The loop the engine plays, with the pattern it is of: none while it is off.
    pub(super) fn pattern_loop_region(&self) -> Option<PatternLoop> {
        let LoopSpan { of: id, first, end } =
            self.transport.pattern_loop.as_ref().filter(|_| self.transport.is_loop_on)?;
        PatternLoop::new(self.editor.library().pattern_index(id)?, *first, *end)
    }

    /// What the ruler of the pattern shows besides its beats: the loop and,
    /// while the pattern does not play, where it plays from.
    pub(super) fn ruler_marks(&self) -> RulerMarks {
        let tick = self.pattern_cursor();
        let cursor = (tick > 0 && !self.playback.plays(Mode::Pattern(self.pattern_index))).then_some(tick);
        RulerMarks { marks: self.pattern_loop_marks(), cursor }
    }

    /// The ruler of the view that shows the pattern (the piano roll or the
    /// grid), `None` in song mode, where the song's ruler is the one.
    pub(super) fn pattern_ruler(&self, size: (i32, i32, Scale)) -> Option<PatternRuler> {
        if self.is_song_mode() {
            return None;
        }
        if self.piano_roll_open() {
            let layout = self.roll_layout(size);
            return Some(layout.pattern_ruler(&self.roll_view(&layout)?));
        }
        let layout = self.grid_layout(size)?;
        let steps_per_beat = self.selection.cursor.and_then(|c| self.track(c.track)).or(self.pattern()?.tracks.first());
        Some(layout.ruler(steps_per_beat.map_or(DEFAULT_STEPS_PER_BEAT, Track::steps_per_beat)))
    }

    /// The steps of the pattern shown, counted by the ruler's lines.
    fn pattern_step_count(&self, ruler: &PatternRuler) -> u32 {
        let beats = self.pattern().map_or(1, |p| p.beat_count());
        u32::try_from(beats).unwrap_or(1) * u32::try_from(ruler.steps_per_beat).unwrap_or(1)
    }

    /// A press at `(x, y)` on the ruler of the pattern: a new loop or an end
    /// of the loop held; whether it was on it.
    pub fn press_pattern_ruler(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(ruler) = self.pattern_ruler(size).filter(|ruler| ruler.rect.contains(x, y)) else { return false };
        let end = self.pattern_loop_marks().and_then(|marks| ruler.end_at(marks, x, y));
        let anchor = ruler.step_at(x, self.pattern_step_count(&ruler));
        self.transport.loop_drag = Some(match end {
            Some(edge) => PatternLoopDrag::End(edge),
            None => PatternLoopDrag::New { anchor, press_x: x, is_started: false },
        });
        true
    }

    /// The pointer at `x` while the ruler is pressed: the loop selected, or
    /// its end moved, on the steps' lines; whether it changed.
    pub(super) fn pattern_loop_move(&mut self, size: (i32, i32, Scale), x: i32) -> bool {
        let (Some(drag), Some(ruler)) = (self.transport.loop_drag, self.pattern_ruler(size)) else { return false };
        let step_count = self.pattern_step_count(&ruler);
        let steps_per_beat = ruler.steps_per_beat;
        let total = self.pattern().map_or(1, |p| p.beat_count()).unsigned_abs() * TICK;
        let before = self.pattern_loop_marks().map(|m| (m.first, m.end));
        let region = match drag {
            PatternLoopDrag::New { anchor, press_x, is_started } => {
                let is_started = is_started || is_drag_start_along(press_x, x);
                self.transport.loop_drag = Some(PatternLoopDrag::New { anchor, press_x, is_started });
                if !is_started {
                    return false;
                }
                let step = ruler.step_at(x, step_count);
                let (low, high) = (anchor.min(step), anchor.max(step));
                Some((step_tick(low, steps_per_beat), step_tick(high + 1, steps_per_beat).min(total)))
            }
            PatternLoopDrag::End(edge) => before.and_then(|(start, end)| {
                let line = step_tick(ruler.line_at(x, step_count), steps_per_beat).min(total);
                let (start, end, edge) = edge.moved_to((start, end), line);
                self.transport.loop_drag = Some(PatternLoopDrag::End(edge));
                (start < end).then_some((start, end))
            }),
        };
        let Some((first, end)) = region.filter(|&region| Some(region) != before) else { return false };
        if matches!(drag, PatternLoopDrag::New { .. }) {
            self.transport.is_loop_on = true;
        }
        self.move_pattern_loop(first, end, steps_per_beat);
        true
    }

    /// The pattern shown loops over ticks `first..end`, on or off as it was; said as beats and steps.
    fn move_pattern_loop(&mut self, first: u32, end: u32, steps_per_beat: i32) {
        let Some(id) = self.pattern().map(|p| p.id.clone()) else { return };
        self.transport.pattern_loop = Some(LoopSpan { of: id, first, end });
        let state = if self.transport.is_loop_on { "Ctrl+L turns it off" } else { "off, Ctrl+L turns it on" };
        let at = |tick| position_text(tick, steps_per_beat);
        self.message = format!("loop: {} to {}, {state}", at(first), at(end));
    }

    /// The ruler released: a click without a drag puts the play cursor on its step.
    pub fn pattern_loop_release(&mut self, size: (i32, i32, Scale)) -> bool {
        let Some(drag) = self.transport.loop_drag.take() else { return false };
        let PatternLoopDrag::New { anchor, is_started: false, .. } = drag else { return true };
        let Some(ruler) = self.pattern_ruler(size) else { return true };
        let tick = step_tick(anchor, ruler.steps_per_beat);
        self.transport.pattern_cursor = self.pattern().map(|p| (p.id.clone(), tick));
        self.message = format!("play from {}", position_text(tick, ruler.steps_per_beat));
        if self.playback.plays(Mode::Pattern(self.pattern_index)) {
            self.playback.seek_pattern(&self.editor, tick);
        }
        true
    }

    /// A right-click at `(x, y)` on the ruler of the pattern: the loop's menu; whether it was on it.
    pub fn pattern_ruler_menu(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        if !self.pattern_ruler(size).is_some_and(|ruler| ruler.rect.contains(x, y)) {
            return false;
        }
        self.loop_menu(LoopTarget::Pattern, None, x, y);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::test_support::SIZE;

    /// A pattern of eight beats, on the grid or the piano roll.
    fn session(roll: bool) -> Session {
        let (library, _) = ordrumbox_core::Library::parse(
            r#"{"patterns":[{"name":"p","beatCount":8,"tracks":[{"name":"KICK","notes":[{}]},
                {"name":"BASS","pitch":-12,"beatCount":8,"notes":[{"beat":1,"pitch":3}]}]}]}"#,
        )
        .unwrap();
        let mut s = Session::new(library, crate::kits::KitSet::empty(), Vec::new());
        s.set_size(SIZE);
        if roll {
            s.select_roll_track(1);
            s.toggle_piano_roll();
        }
        s
    }

    /// The x and y on the ruler of the line before step `step` (+2 px: inside the step).
    fn at_step(s: &Session, step: u32) -> (i32, i32) {
        let ruler = s.pattern_ruler(SIZE).expect("a ruler");
        let tick = step_tick(step, ruler.steps_per_beat);
        (ruler.x_of(tick) + 2, ruler.rect.y + ruler.rect.h / 2)
    }

    fn drag(s: &mut Session, from: (i32, i32), to_x: i32) {
        assert!(s.press_pattern_ruler(SIZE, from.0, from.1));
        s.mouse_move(SIZE, to_x, from.1, false);
        s.mouse_up();
        s.pattern_loop_release(SIZE);
    }

    #[test]
    fn a_drag_on_the_ruler_sets_a_loop_and_a_click_the_play_cursor() {
        for roll in [false, true] {
            ruler_loop_and_cursor(&mut session(roll));
        }
    }

    fn ruler_loop_and_cursor(s: &mut Session) {
        let s = &mut *s;
        let steps_per_beat = s.pattern_ruler(SIZE).expect("a ruler").steps_per_beat;
        let ((from, y), (to, _)) = (at_step(s, 2), at_step(s, 5));
        drag(s, (from, y), to);
        let marks = s.pattern_loop_marks().expect("a loop");
        assert_eq!(
            (marks.first, marks.end, marks.is_on),
            (step_tick(2, steps_per_beat), step_tick(6, steps_per_beat), true)
        );
        assert!(s.pattern_loop_region().is_some());

        // A click: the play cursor, the loop kept.
        let (x, y) = at_step(s, 3);
        assert!(s.press_pattern_ruler(SIZE, x, y));
        s.pattern_loop_release(SIZE);
        assert_eq!(s.pattern_cursor(), step_tick(3, steps_per_beat));
        assert_eq!(s.pattern_loop_marks().map(|m| m.first), Some(step_tick(2, steps_per_beat)));

        // Its end, dragged to another line.
        let end_x = s.pattern_ruler(SIZE).expect("a ruler").x_of(step_tick(6, steps_per_beat));
        let to = at_step(s, 9).0 - 2;
        drag(s, (end_x, y), to);
        assert_eq!(s.pattern_loop_marks().map(|m| m.end), Some(step_tick(9, steps_per_beat)));

        // A right-click: the loop's menu, then off.
        assert!(s.pattern_ruler_menu(SIZE, x, y));
        s.toggle_loop(LoopTarget::Pattern);
        assert_eq!((s.pattern_loop_region(), s.pattern_loop_marks().map(|m| m.is_on)), (None, Some(false)));
        s.clear_loop(LoopTarget::Pattern);
        assert_eq!(s.pattern_loop_marks(), None);
    }
}
