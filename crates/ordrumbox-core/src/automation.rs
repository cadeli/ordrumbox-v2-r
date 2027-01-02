//! Song automation: lanes that set a control of an instrument along a
//! song, at the resolution of a step (a sixteenth note): switch it on
//! and off (mute, solo) or set its level (volume, pan, filter cutoff and Q,
//! sends, effect amounts; transpose, probability and groove, which act on
//! each note as it starts: [`AutomationTarget`]).
//!
//! Every lane holds values from 0 to 1: a switch is off below one half and
//! on from it, a level is a control's position (a volume's top is 0 dB, a
//! pan's middle is the center, a cutoff's travel is logarithmic).
//!
//! A point sets its value from its step until the next point, or gives the
//! control back to the pattern. A level glides over a point's step to the
//! next point when that point is on the next step and the two are part of a
//! run of three points or more on adjacent steps (a drawn line): a drawn
//! line is smooth, while a level held then changed, or set on one step
//! alone, holds for its step. Before its first point a lane leaves the
//! control as the pattern has it.
//!
//! An instrument is named as its tracks are (KICK, SNARE...), so a lane
//! follows it through every pattern of the song.

mod file;
mod shift;
mod target;

pub use target::{hertz_label, pan_label, percent_label};

use crate::num::{db_to_gain, floor_u32, gain_to_db};
use crate::steps::{BEATS_PER_MEASURE, TICK};
use crate::switch::is_silenced;
use crate::{Switch, Track};

/// Steps of a beat on an automation lane.
pub const STEPS_PER_BEAT: u32 = 4;
/// Steps of a 4/4 measure on an automation lane.
pub const STEPS_PER_MEASURE: u32 = STEPS_PER_BEAT * BEATS_PER_MEASURE;
/// Ticks of a step of an automation lane (or of a song loop's end).
pub const STEP_TICKS: u32 = TICK / STEPS_PER_BEAT;
/// The tick step `step` of an automation lane (or a song loop's end) starts at.
#[must_use]
pub fn step_tick(step: u32) -> u64 {
    u64::from(step) * u64::from(STEP_TICKS)
}

/// The quietest a volume lane's level sets above silence, at its bottom.
const VOLUME_FLOOR_DB: f64 = -60.0;

/// The values a lane keeps apart: finer ones are rounded to it, so that a
/// drawn line does not leave a point on each step for nothing.
const VALUE_RESOLUTION: f64 = 1000.0;

/// The control a lane sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationTarget {
    Mute,
    Solo,
    Volume,
    Pan,
    /// The filter's cutoff.
    Cutoff,
    /// The filter's Q (resonance).
    Q,
    /// The send to the shared echo return.
    EchoSend,
    /// The send to the shared reverb return.
    ReverbSend,
    /// The track's own reverb: its amount.
    ReverbMix,
    /// The track's own delay: its amount.
    DelayMix,
    DelayFeedback,
    /// The saturation's amount.
    Saturation,
    Bitcrush,
    HardClip,
    /// The compressor's dry/wet.
    CompMix,
    /// The track's transpose, in whole semitones: set on each note as it starts.
    Transpose,
    /// The track's probability: whether each note plays.
    Probability,
    /// The track's groove amount: how much of its timing and accents play (a
    /// straight track swings in pairs of steps).
    Groove,
}

impl From<Switch> for AutomationTarget {
    /// The control a lane sets for a track's switch.
    fn from(switch: Switch) -> Self {
        match switch {
            Switch::Mute => Self::Mute,
            Switch::Solo => Self::Solo,
        }
    }
}

/// How a lane's values act on its control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationKind {
    /// Off below one half, on from it.
    Switch,
    /// The control's level, 0 to 1.
    Level,
}

/// `step` as shown: `measure.step`, both from 1.
#[must_use]
pub fn step_label(step: u32) -> String {
    format!("{}.{}", step / STEPS_PER_MEASURE + 1, step % STEPS_PER_MEASURE + 1)
}

/// The decibels a volume lane's `level` sets, as a fader's curve has them:
/// 0 dB at the top, finer near it, [`VOLUME_FLOOR_DB`] just above the
/// bottom; `None` (silent) at the bottom.
#[must_use]
pub fn volume_db(level: f64) -> Option<f64> {
    // Plus zero: the top is 0 dB, not -0 dB.
    (level > 0.0).then(|| VOLUME_FLOOR_DB * (1.0 - level.min(1.0)).powi(2) + 0.0)
}

/// The gain a volume lane's `level` sets ([`volume_db`]).
#[must_use]
pub fn volume_gain(level: f64) -> f64 {
    volume_db(level).map_or(0.0, db_to_gain)
}

/// The level of a volume lane that sets `gain` (the inverse of
/// [`volume_gain`]); 0 for a gain at or under [`VOLUME_FLOOR_DB`].
#[must_use]
pub fn volume_level(gain: f64) -> f64 {
    if gain <= 0.0 {
        return 0.0;
    }
    let db = gain_to_db(gain).clamp(VOLUME_FLOOR_DB, 0.0);
    1.0 - (db / VOLUME_FLOOR_DB).sqrt()
}

/// Whether a switch's `value` is on.
#[must_use]
pub fn is_on(value: f64) -> bool {
    value >= 0.5
}

/// The value a switch has when `is_on`.
#[must_use]
pub fn switch_value(is_on: bool) -> f64 {
    if is_on { 1.0 } else { 0.0 }
}

/// `value` as a lane keeps it: 0 to 1, rounded to [`VALUE_RESOLUTION`].
fn kept(value: f64) -> f64 {
    (value.clamp(0.0, 1.0) * VALUE_RESOLUTION).round() / VALUE_RESOLUTION
}

/// A point of a lane: from `step` on, the control has `value`, or is as the
/// pattern has it (`None`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    /// Steps from the start of the song.
    pub step: u32,
    pub value: Option<f64>,
}

/// What a press paints over a zone of a lane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutomationStroke {
    /// One value over the whole zone; `None` erases it (as the pattern has it).
    Fill(Option<f64>),
    /// A line from a step's value to another's, held level past its ends.
    Line((u32, f64), (u32, f64)),
}

impl AutomationStroke {
    /// The value it paints at `step`.
    #[must_use]
    pub fn value_at(self, step: u32) -> Option<f64> {
        match self {
            Self::Fill(value) => value,
            Self::Line((a, from), (b, to)) => {
                let ((a, from), (b, to)) = if a <= b { ((a, from), (b, to)) } else { ((b, to), (a, from)) };
                let share = if b == a { 1.0 } else { f64::from(step.clamp(a, b) - a) / f64::from(b - a) };
                Some(from + (to - from) * share)
            }
        }
    }

    /// The last step where what it paints can change: past it, it paints
    /// the same value.
    fn last_change(self) -> u32 {
        match self {
            Self::Fill(_) => 0,
            Self::Line((a, _), (b, _)) => a.max(b),
        }
    }
}

/// One lane: a control of an instrument, set by its points.
#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    /// The track name it acts on, in every pattern of the song.
    instrument: String,
    target: AutomationTarget,
    /// Sorted by step, one per step at most.
    points: Vec<AutomationPoint>,
    /// How many of the song's rows it is drawn over,
    /// 1..=[`AutomationLane::MAX_ROWS`].
    row_count: u32,
    /// Kept but not played: the control stays as the pattern has it.
    is_bypassed: bool,
}

impl AutomationLane {
    /// The most rows a lane is drawn over.
    pub const MAX_ROWS: u32 = 4;

    /// An empty lane of `target` for the tracks named `instrument`, one row high.
    #[must_use]
    pub fn new(instrument: &str, target: AutomationTarget) -> Self {
        Self { instrument: instrument.to_owned(), target, points: Vec::new(), row_count: 1, is_bypassed: false }
    }

    /// The track name it acts on, in every pattern of the song.
    #[must_use]
    pub fn instrument(&self) -> &str {
        &self.instrument
    }

    /// The control it sets.
    #[must_use]
    pub fn target(&self) -> AutomationTarget {
        self.target
    }

    /// How many of the song's rows it is drawn over.
    #[must_use]
    pub fn row_count(&self) -> u32 {
        self.row_count
    }

    /// Drawn over `rows` rows, kept within 1..=[`Self::MAX_ROWS`].
    pub fn set_row_count(&mut self, rows: u32) {
        self.row_count = rows.clamp(1, Self::MAX_ROWS);
    }

    /// Whether it is kept but not played.
    #[must_use]
    pub fn is_bypassed(&self) -> bool {
        self.is_bypassed
    }

    /// Played again (`false`) or only kept (`true`).
    pub fn set_bypassed(&mut self, is_bypassed: bool) {
        self.is_bypassed = is_bypassed;
    }

    /// Whether it sets `target` of `instrument` as the song plays: the lane
    /// for them, not bypassed.
    #[must_use]
    pub fn plays_for(&self, instrument: &str, target: AutomationTarget) -> bool {
        self.plays(target) && self.instrument == instrument
    }

    /// Whether it sets `target`, of whichever instrument, as the song plays: not bypassed.
    #[must_use]
    pub fn plays(&self, target: AutomationTarget) -> bool {
        !self.is_bypassed && self.target == target
    }

    /// Its points, by step.
    #[must_use]
    pub fn points(&self) -> &[AutomationPoint] {
        &self.points
    }

    /// Whether this lane sets `target` of `instrument`.
    #[must_use]
    pub fn is_for(&self, instrument: &str, target: AutomationTarget) -> bool {
        self.target == target && self.instrument == instrument
    }

    /// What the lane sets at `step`: the last point at or before it; `None`
    /// before the first one, or where a point gives the control back to the
    /// pattern.
    #[must_use]
    pub fn value_at(&self, step: u32) -> Option<f64> {
        let after = self.points.partition_point(|point| point.step <= step);
        after.checked_sub(1).and_then(|i| self.points[i].value)
    }

    /// What the lane sets at `position` (steps from the start of the song,
    /// with their fractions): a level glides from a point to the next one
    /// when they are on adjacent steps of a run of three points or more (a
    /// drawn line); a switch, or a level set on one step alone, holds.
    #[must_use]
    pub fn value_at_position(&self, position: f64) -> Option<f64> {
        let step = floor_u32(position);
        let value = self.value_at(step)?;
        let at = self.points.partition_point(|point| point.step < step);
        // Whether step `b` comes right after step `a`.
        let follows = |a: u32, b: u32| a.checked_add(1) == Some(b);
        let next = match self.points.get(at..) {
            Some([here, next, rest @ ..]) if here.step == step && follows(step, next.step) => {
                let is_after_one = at.checked_sub(1).is_some_and(|i| follows(self.points[i].step, step));
                let is_before_one = rest.first().is_some_and(|after| follows(next.step, after.step));
                if is_after_one || is_before_one { next.value } else { None }
            }
            _ => None,
        };
        match (self.target.kind(), next) {
            (AutomationKind::Level, Some(to)) => Some(value + (to - value) * (position - f64::from(step))),
            _ => Some(value),
        }
    }

    /// Whether the lane switches its control on at `step`; `None` where it
    /// leaves it to the pattern.
    #[must_use]
    pub fn is_on_at(&self, step: u32) -> Option<bool> {
        self.value_at(step).map(is_on)
    }

    /// The steps `from` to `to` (either way round) painted with `stroke`,
    /// the lane going back after them to what it set there before. No point
    /// is left that repeats the value before it.
    pub fn paint(&mut self, from: u32, to: u32, stroke: AutomationStroke) {
        let (from, to) = (from.min(to), from.max(to));
        let resume = to.checked_add(1).map(|next| (next, self.value_at(next)));
        let mut previous = from.checked_sub(1).and_then(|step| self.value_at(step));
        let end = resume.map_or(to, |(next, _)| next);
        self.points.retain(|point| point.step < from || point.step > end);
        // Past its last change the stroke paints one value: one point at most.
        for step in from..=stroke.last_change().clamp(from, to) {
            let value = stroke.value_at(step).map(kept);
            if value != previous {
                self.points.push(AutomationPoint { step, value });
                previous = value;
            }
        }
        if let Some((next, resume)) = resume.filter(|&(_, resume)| resume != previous) {
            self.points.push(AutomationPoint { step: next, value: resume });
        }
        self.points.sort_by_key(|point| point.step);
    }

    /// The segment at `step`, its first and its last step (both in it): from
    /// the point at or before it (else the song's start) to the step before
    /// the next point (else the last of the song's `step_count` steps).
    #[must_use]
    pub fn segment_at(&self, step: u32, step_count: u32) -> (u32, u32) {
        let after = self.points.partition_point(|point| point.step <= step);
        let first = after.checked_sub(1).map_or(0, |i| self.points[i].step);
        let end = self.points.get(after).map_or(step_count, |point| point.step);
        (first, end.saturating_sub(1).max(step))
    }

    /// Every point removed: the lane sets nothing.
    pub fn clear(&mut self) {
        self.points.clear();
    }
}

/// What `lanes` set `target` of `instrument` to at `step`: the first lane
/// for it that sets it, `None` when none does.
#[must_use]
pub fn lanes_value_at(lanes: &[AutomationLane], instrument: &str, target: AutomationTarget, step: u32) -> Option<f64> {
    lanes.iter().filter(|lane| lane.plays_for(instrument, target)).find_map(|lane| lane.value_at(step))
}

/// What `lanes` set `target` of `instrument` to at `position` (steps, with
/// their fractions: [`AutomationLane::value_at_position`]).
#[must_use]
pub fn lanes_value_at_position(
    lanes: &[AutomationLane],
    instrument: &str,
    target: AutomationTarget,
    position: f64,
) -> Option<f64> {
    lanes.iter().filter(|lane| lane.plays_for(instrument, target)).find_map(|lane| lane.value_at_position(position))
}

/// Whether track `t` of `tracks` is silent at `step` of a song with
/// `lanes`: muted, or silenced by a solo. A solo lane that is on silences
/// every instrument not soloed, in every pattern; without lanes this is the
/// pattern's own mute and solo ([`crate::Pattern::is_track_silent`]).
#[must_use]
pub fn is_silent(tracks: &[Track], t: usize, lanes: &[AutomationLane], step: u32) -> bool {
    let Some(track) = tracks.get(t) else { return true };
    let solo =
        |track: &Track| lanes_value_at(lanes, &track.name, AutomationTarget::Solo, step).map_or(track.solo, is_on);
    let song_solo = lanes.iter().any(|lane| lane.plays(AutomationTarget::Solo) && lane.is_on_at(step) == Some(true));
    is_silenced(is_muted(track, lanes, step), solo(track), song_solo || tracks.iter().any(solo))
}

/// Whether `track` is muted at `step` of a song with `lanes`, the solos
/// aside: by its lane, else by itself.
#[must_use]
pub fn is_muted(track: &Track, lanes: &[AutomationLane], step: u32) -> bool {
    lanes_value_at(lanes, &track.name, AutomationTarget::Mute, step).map_or(track.mute, is_on)
}

#[cfg(test)]
mod tests;
