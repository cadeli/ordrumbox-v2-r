//! Orbit: the pattern on a record. A ring per track, the first in the
//! middle, a turn for the beats shown, and an arm that goes round as it
//! plays; beside it, a line per track with its switches and its loop length.

use std::f64::consts::{FRAC_1_SQRT_2, TAU};
use std::ops::Range;

use ordrumbox_core::pattern_engine::loop_restart_step;
use ordrumbox_core::steps::{absolute_step, beat_ticks};
use ordrumbox_core::{Pattern, Track};
use ordrumbox_logic::block::StepAt;

use crate::canvas::text_width;
use crate::control::{Spec, Style};
use crate::font;
use crate::panel::{Id, Item, Kind, Rect, Skin, Step};
use crate::scale::Scale;
use crate::theme;
use crate::track_list::{CONTROL_H, SWITCH_W, TrackList, fitting};
use crate::view::{MuteSolo, Spot};

mod draw;
pub use draw::{OrbitView, draw};

/// A control of Orbit that is no setting of a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrbitControl {
    /// The DJ in the middle: plays or stops.
    Play,
    /// The beats before, or after, those of the turn shown.
    Turn(Step),
}

/// The beats a turn shows at most, as many as read well on a ring, unless
/// the zoom says otherwise.
const TURN_BEATS: i32 = 8;

/// The beats a turn shows of a pattern of `total`.
#[must_use]
pub fn turn_beats(total: i32) -> i32 {
    total.min(TURN_BEATS)
}

/// The room round the record for the beats' numbers (at scale 1).
const RIM: i32 = 16;
/// The part of the record's radius its middle takes.
const HUB: f64 = 0.22;
/// The width of a ring: at least, and at most (at scale 1).
const MIN_RING: i32 = 8;
const MAX_RING: i32 = 44;

/// What of the pattern a record shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn {
    /// The first beat, at the top, how many the turn has, and the pattern's.
    pub first_beat: i32,
    pub beats: i32,
    pub total_beats: i32,
}

/// The place of a note on its ring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotePlace {
    pub center: (f64, f64),
    pub radius: f64,
}

/// Where Orbit's parts are.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitLayout {
    scale: Scale,
    turn: Turn,
    /// The ground of the record.
    stage: Rect,
    /// The tracks shown, a line each, and a ring.
    list: TrackList,
    center: (f64, f64),
    /// The radius of the middle, and the width of a ring.
    hub: f64,
    ring: f64,
}

impl OrbitLayout {
    /// Orbit in `area`, on the tracks from `first_track` on.
    #[must_use]
    pub fn new(area: Rect, (track_count, first_track): (usize, usize), turn: Turn, scale: Scale) -> Self {
        let (list, stage) = TrackList::split(area, scale);
        let record = f64::from((stage.w.min(stage.h) / 2 - RIM * scale).max(1));
        let hub = record * HUB;
        let rings = fitting((record - hub) as i32, MIN_RING * scale);
        let list = TrackList::new(list, (track_count, first_track), rings, scale);
        let ring = (record - hub) / list.tracks().len().max(1) as f64;
        Self {
            scale,
            turn,
            stage,
            list,
            center: (f64::from(stage.x) + f64::from(stage.w) / 2.0, f64::from(stage.y) + f64::from(stage.h) / 2.0),
            hub,
            ring: ring.min(f64::from(MAX_RING * scale)),
        }
    }

    /// The tracks shown, of [`Self::track_count`].
    #[must_use]
    pub fn tracks(&self) -> Range<usize> {
        self.list.tracks()
    }

    #[must_use]
    pub const fn track_count(&self) -> usize {
        self.list.track_count()
    }

    #[must_use]
    pub const fn turn(&self) -> Turn {
        self.turn
    }

    /// The line of track `t` in the list, when it is shown.
    #[must_use]
    pub fn row(&self, t: usize) -> Option<Rect> {
        self.list.row(t)
    }

    /// The outer radius of the last ring.
    fn rim(&self) -> f64 {
        self.hub + self.ring * self.tracks().len() as f64
    }

    /// The point `radius` from the centre, `along` a turn from the top (0 to 1, clockwise).
    fn point(&self, radius: f64, along: f64) -> (f64, f64) {
        let (sin, cos) = (along * TAU).sin_cos();
        (self.center.0 + radius * sin, self.center.1 - radius * cos)
    }

    /// How far along the turn step `step` of `track` is; `None` off the turn.
    fn along(&self, track: &Track, step: i64) -> Option<f64> {
        let steps_per_beat = i64::from(track.steps_per_beat());
        let local = step - i64::from(self.turn.first_beat) * steps_per_beat;
        let count = i64::from(self.turn.beats) * steps_per_beat;
        (0..count).contains(&local).then(|| local as f64 / count as f64)
    }

    /// The place of note `i` of the `count` on step `step` of `track`, the
    /// pattern's track `t`; several share the ring's width, from its inside.
    #[must_use]
    pub fn note_place(&self, (t, track): (usize, &Track), step: i64, (i, count): (usize, usize)) -> Option<NotePlace> {
        /// The part of its room a note takes, and that of one alone the notes of a chord keep, overlapping.
        const FILL: f64 = 0.82;
        const CHORD: f64 = 0.6;
        let line = t.checked_sub(self.tracks().start).filter(|_| self.tracks().contains(&t))?;
        let along = self.along(track, step)?;
        let inside = self.hub + self.ring * line as f64;
        let apart = TAU * (inside + self.ring / 2.0) / f64::from(self.turn.beats * track.steps_per_beat());
        let alone = self.ring.min(apart) / 2.0 * FILL;
        let share = self.ring / count.max(1) as f64;
        let radius = if count > 1 { (share / 2.0).clamp(alone * CHORD, alone) } else { alone };
        Some(NotePlace { center: self.point(inside + share * (i as f64 + 0.5), along), radius })
    }

    /// The step at `(x, y)`, or the nearest one with `nearest`: its track,
    /// the step, and how far across the ring (0 to 1, from its inside).
    fn step_at(&self, pattern: &Pattern, (x, y): (i32, i32), nearest: bool) -> Option<(usize, i64, f64)> {
        let (dx, dy) = (f64::from(x) + 0.5 - self.center.0, f64::from(y) + 0.5 - self.center.1);
        let across = (dx.hypot(dy) - self.hub) / self.ring;
        let last = self.tracks().len().checked_sub(1)?;
        if !nearest && !(0.0..=last as f64 + 1.0).contains(&across) {
            return None;
        }
        let line = (across.max(0.0) as usize).min(last);
        let t = self.tracks().start + line;
        let steps_per_beat = i64::from(pattern.tracks.get(t)?.steps_per_beat());
        let count = i64::from(self.turn.beats) * steps_per_beat;
        let along = dx.atan2(-dy).rem_euclid(TAU) / TAU;
        let local = (along * count as f64).round() as i64 % count.max(1);
        let step = i64::from(self.turn.first_beat) * steps_per_beat + local;
        (step < i64::from(self.turn.total_beats) * steps_per_beat).then_some((t, step, across - line as f64))
    }

    /// What is at `(x, y)`: a track's line, or a step of its ring. A step
    /// of a loop's next turns is the one it repeats, unless a note is written there.
    #[must_use]
    pub fn spot_at(&self, pattern: &Pattern, x: i32, y: i32) -> Option<Spot> {
        if let Some(t) = self.list.track_at(x, y) {
            return Some(Spot::Name(t));
        }
        let (t, step, _) = self.step_at(pattern, (x, y), false)?;
        let StepAt { track, beat, step } = written_step(pattern, t, step)?;
        Some(Spot::Cell { track, beat, step })
    }

    /// The step nearest to `(x, y)`, where a note dragged there goes.
    #[must_use]
    pub fn nearest_step(&self, pattern: &Pattern, x: i32, y: i32) -> Option<StepAt> {
        let (t, step, _) = self.step_at(pattern, (x, y), true)?;
        written_step(pattern, t, step)
    }

    /// Which of the `count` notes of a step `(x, y)` is on.
    #[must_use]
    pub fn note_under(&self, pattern: &Pattern, (x, y): (i32, i32), count: usize) -> Option<usize> {
        let (.., across) = self.step_at(pattern, (x, y), false)?;
        Some(((across * count as f64) as usize).min(count.checked_sub(1)?))
    }

    /// Whether `(x, y)` is on Orbit: the wheel there is its own.
    #[must_use]
    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.stage.contains(x, y) || self.list.contains(x, y)
    }

    /// The controls: the DJ, the turn shown, and each track's.
    #[must_use]
    pub fn items(&self, pattern: &Pattern, switches: &[MuteSolo]) -> Vec<Item> {
        let half = (self.hub * FRAC_1_SQRT_2) as i32;
        let (x, y) = (self.center.0 as i32, self.center.1 as i32);
        let hub = Rect::new(x - half, y - half, 2 * half, 2 * half);
        let mut items = vec![Item::new(Some(Id::Orbit(OrbitControl::Play)), hub, Kind::Drawn)];
        self.push_turn(&mut items);
        for (t, track) in pattern.tracks.iter().enumerate() {
            let Some(row) = self.row(t) else { continue };
            self.push_track(&mut items, row, (t, track), switches.get(t).copied().unwrap_or_default());
        }
        items
    }

    /// The beats shown and the arrows to the others, greyed out at the ends.
    fn push_turn(&self, items: &mut Vec<Item>) {
        let (s, Turn { first_beat, beats, total_beats }) = (self.scale, self.turn);
        let last = (first_beat + beats).min(total_beats);
        let head = self.list.head();
        let y = head.y + (head.h - CONTROL_H * s) / 2 - s.px();
        let arrow = |x: i32, way: Step, label: &str, is_on_offer: bool| {
            let kind = if is_on_offer {
                Kind::Button { label: label.to_owned(), on: false }
            } else {
                Kind::Disabled { label: label.to_owned(), style: Style::Stepper }
            };
            let rect = Rect::new(x, y, SWITCH_W * s, CONTROL_H * s);
            Item::new(Some(Id::Orbit(OrbitControl::Turn(way))), rect, kind).skinned(Skin::Card)
        };
        let next_x = head.right() - SWITCH_W * s;
        items.push(arrow(head.x, Step::Previous, font::PREVIOUS, first_beat > 0));
        items.push(arrow(next_x, Step::Next, font::NEXT, last < total_beats));
        let text = format!("beats {}-{last} of {total_beats}", first_beat + 1);
        let x = head.x + (head.w - text_width(&text, s)) / 2;
        let text_y = Rect::new(0, y, 0, CONTROL_H * s).text_top(s);
        items.push(Item::text(x, text_y, text, theme::text(), s));
    }

    /// The switches and the loop length of a track, at the right of its line.
    fn push_track(&self, items: &mut Vec<Item>, row: Rect, (t, track): (usize, &Track), switches: MuteSolo) {
        let whole = f64::from(track.whole_loop_steps());
        let value = track.loop_steps.map_or(whole, |steps| f64::from(steps).clamp(1.0, whole));
        let kind = Kind::Value {
            spec: Spec::stepper(1.0, whole, 1.0, whole),
            value,
            label: None,
            text: format!("{value}"),
            lfo: false,
        };
        items.push(Item::new(Some(Id::OrbitLoop(t)), self.list.controls(row), kind).skinned(Skin::Card));
        self.list.push_switches(items, (t, row), switches);
    }
}

/// The step to write on for step `step` of track `t`: itself, or the one it
/// repeats when it is one of the loop's next turns and has no note of its own.
fn written_step(pattern: &Pattern, t: usize, step: i64) -> Option<StepAt> {
    let track = pattern.tracks.get(t)?;
    let steps_per_beat = track.steps_per_beat();
    let is_written = track.notes.iter().any(|note| absolute_step(note.beat, note.step, steps_per_beat) == step);
    let restart = loop_restart_step(track, beat_ticks(pattern.beat_count())).filter(|_| !is_written);
    let step = restart.map_or(step, |loop_steps| step % loop_steps.max(1));
    let place = |at: i64| i32::try_from(at).ok();
    let steps_per_beat = i64::from(steps_per_beat);
    Some(StepAt { track: t, beat: place(step / steps_per_beat)?, step: place(step % steps_per_beat)? })
}

#[cfg(test)]
mod tests;
