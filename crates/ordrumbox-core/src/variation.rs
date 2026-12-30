//! The two variation layers of a track.
//!
//! - **Notes** (`note_variation`): before expansion, some written notes get new
//!   repeats, euclidean fill, probability or arpeggio span ([`vary_notes`]).
//! - **Hits** (`hit_variation`): after expansion, notes are silenced,
//!   re-velocitied, re-pitched, or anticipations, doubles and ghosts are added
//!   ([`apply`]).
//!
//! Each candidate operation first passes its own chance (an `auto*Chance` slider in
//! auto mode, 50 % otherwise); the survivors are shuffled and applied while the
//! budget bought by the amount slider lasts.

use crate::spans::SpanResolver;
use std::collections::HashMap;

use crate::arp::spanned;
use crate::chance::Chance;
use crate::drum_taxonomy::instrument_family;
use crate::hit::{Hit, Hits};
use crate::json::Value;
use crate::note::Note;
use crate::num::round2;
use crate::retrigger_spacing::RetriggerSpacing;
use crate::rng::Rng;
use crate::scales::Scales;
use crate::steps::{TICK, step_to_beat, step_to_tick};
use crate::track::Track;

/// Chance every operation gets outside auto mode, where the per-kind
/// sliders are hidden.
const DEFAULT_CHANCE: Chance = Chance::new(0.5);

/// Share of its velocity a generated drum note keeps at least when varied.
const DRUM_VELOCITY_FLOOR: f64 = 0.75;

/// Lowest play probability the note-probability operation can draw (at depth 100).
const NOTE_PROBABILITY_FLOOR: f64 = 0.2;

/// The cost units an amount slider at 100 buys.
const FULL_BUDGET: f64 = 16.0;

/// The share of the velocity of the note it comes from that an added
/// anticipation takes, and the least velocity it takes.
const ANTICIPATION_SHARE: f64 = 0.7;
const ANTICIPATION_FLOOR: f64 = 0.2;
/// The share of the velocity of the note it comes from that an added
/// double takes.
const DOUBLE_SHARE: f64 = 0.8;
/// The share of the velocity of the note it comes from that an added ghost
/// note takes.
const GHOST_SHARE: f64 = 0.5;

/// Budget (cost units, [`FULL_BUDGET`] at 100) bought by an amount slider
/// (0–100). Any non-zero amount buys at least one unit.
fn budget_for(amount: f64) -> i32 {
    if amount <= 0.0 { 0 } else { ((amount * FULL_BUDGET / 100.0).round() as i32).max(1) }
}

/// The share of `budget` one loop of the track spends: a short loop repeats
/// over the pattern, and the amount slider buys variation for the whole pattern.
fn loop_budget(budget: i32, loop_count: i64) -> i32 {
    if budget <= 0 { 0 } else { ((f64::from(budget) / loop_count.max(1) as f64).round() as i32).max(1) }
}

/// Keep each candidate with its chance, then shuffle the survivors.
fn select<T>(candidates: Vec<T>, chance: impl Fn(&T) -> Chance, rng: &mut Rng) -> Vec<T> {
    let mut kept: Vec<T> = candidates.into_iter().filter(|c| rng.chance(chance(c).fraction())).collect();
    rng.shuffle(&mut kept);
    kept
}

// ── Notes layer (`note_variation`) ────────────────────────────────────────────

enum NoteOp {
    RetriggerRate {
        retrigger_count: i32,
        rate: f64,
    },
    EuclideanFill(i32),
    Probability(f64),
    /// The arpeggio made to span this many semitones (`arp::spanned`).
    ArpSpan(f64),
}

impl NoteOp {
    fn cost(&self, budget: i32) -> i32 {
        match self {
            Self::RetriggerRate { .. } => 2,
            Self::EuclideanFill(fill) => (*fill).min(budget),
            Self::Probability(_) | Self::ArpSpan(_) => 1,
        }
    }

    fn chance(&self, track: &Track) -> Chance {
        if !track.auto_mode {
            return DEFAULT_CHANCE;
        }
        match self {
            Self::RetriggerRate { .. } => track.auto_retrigger_chance,
            Self::EuclideanFill(_) => track.auto_euclidean_chance,
            Self::Probability(_) => track.auto_note_probability_chance,
            Self::ArpSpan(_) => track.auto_arp_chance,
        }
    }

    /// Whether `note` plays otherwise with it: not a single hit where there
    /// was one, a fill with no free step to fall on, the value it has.
    fn changes(&self, note: &Note, spans: &SpanResolver) -> bool {
        match self {
            Self::RetriggerRate { retrigger_count, rate } => {
                *retrigger_count != note.retrigger_count.max(1)
                    || (*retrigger_count > 1 && note.retrigger_spacing != RetriggerSpacing::Eighths(*rate))
            }
            Self::EuclideanFill(fill) => {
                spans.onset_count(note, *fill) != spans.onset_count(note, note.euclidean_pulses)
            }
            Self::Probability(probability) => *probability != note.probability,
            Self::ArpSpan(span) => note.arp.as_array().is_some_and(|intervals| spanned(intervals, *span) != intervals),
        }
    }
}

/// The varied copies of a track's notes, by note index; notes not varied are
/// absent, and the track itself is never modified. `spans` is the track's.
pub(crate) fn vary_notes(
    track: &Track,
    spans: &SpanResolver,
    macro_factor: f64,
    rng: &mut Rng,
) -> HashMap<usize, Note> {
    // The pattern's variation macro moves the auto amounts only.
    let amount =
        if track.auto_mode { (track.auto_note_amount() * macro_factor).min(100.0) } else { track.note_variation };
    let budget = budget_for(amount);
    let mut varied = HashMap::new();
    if budget <= 0 || track.notes.is_empty() {
        return varied;
    }
    let depth = track.auto_note_probability_range;
    let mut candidates = Vec::new();
    for (index, note) in track.notes.iter().enumerate() {
        let retrigger_count = rng.below(4) as i32 + 1;
        let max_rate = (4 - retrigger_count).max(1);
        let rate = (rng.below(max_rate as u64) + 1) as f64;
        candidates.push((index, NoteOp::RetriggerRate { retrigger_count, rate }));
        candidates.push((index, NoteOp::EuclideanFill(rng.below(2) as i32 + 1)));
        // Depth 0 cannot move the probability: not drawn.
        if depth > 0.0 {
            let floor = 1.0 - (1.0 - NOTE_PROBABILITY_FLOOR) * depth / 100.0;
            candidates.push((index, NoteOp::Probability(round2(floor + rng.next_f64() * (1.0 - floor)))));
        }
        if note.arp.as_array().is_some_and(|intervals| intervals.len() >= 2) {
            candidates.push((index, NoteOp::ArpSpan((rng.below(7) + 6) as f64)));
        }
    }
    // A variation nobody would hear is not offered: its cost stays free.
    candidates.retain(|(index, op)| op.changes(&track.notes[*index], spans));

    let mut remaining = budget;
    for (index, op) in select(candidates, |(_, op)| op.chance(track), rng) {
        let cost = op.cost(budget);
        if cost > remaining {
            continue;
        }
        remaining -= cost;
        let note = varied.entry(index).or_insert_with(|| track.notes[index].clone());
        match op {
            NoteOp::RetriggerRate { retrigger_count, rate } => {
                note.retrigger_count = retrigger_count;
                note.retrigger_spacing = RetriggerSpacing::Eighths(rate);
            }
            NoteOp::EuclideanFill(fill) => note.euclidean_pulses = fill,
            NoteOp::Probability(prob) => note.probability = prob,
            NoteOp::ArpSpan(span) => {
                if let Value::Array(intervals) = &note.arp {
                    note.arp = Value::Array(spanned(intervals, span));
                }
            }
        }
    }
    varied
}

// ── Flat-notes layer (`hit_variation`) ────────────────────────────────────────

/// A hit found by the scan: its tick and its index in that tick's list.
/// Removals are deferred to the end of the loop, and additions are appended,
/// so these stay valid while operations apply.
type Slot = (u32, usize);

/// Where an added note goes.
#[derive(Clone, Copy)]
struct Target {
    tick: u32,
    beat: i32,
    beat_step: i32,
}

enum HitOp {
    Silence(Slot),
    Velocity(Slot),
    Pitch(Slot),
    /// A softer copy on the next step, after a note with none just before it.
    Anticipation(Slot, Target),
    /// A copy on the next step, after a note that has no neighbour.
    Double(Slot, Target),
    /// A quiet copy in the middle of a gap of 3 steps or more.
    Ghost(Slot, Target),
}

impl HitOp {
    /// The tick the operation adds a note on, if it adds one.
    fn target_tick(&self) -> Option<u32> {
        match self {
            Self::Anticipation(_, target) | Self::Double(_, target) | Self::Ghost(_, target) => Some(target.tick),
            Self::Silence(_) | Self::Velocity(_) | Self::Pitch(_) => None,
        }
    }

    fn cost(&self) -> i32 {
        match self {
            Self::Velocity(_) | Self::Pitch(_) => 1,
            Self::Silence(_) | Self::Anticipation(..) | Self::Double(..) | Self::Ghost(..) => 3,
        }
    }

    fn chance(&self, track: &Track) -> Chance {
        if !track.auto_mode {
            return DEFAULT_CHANCE;
        }
        match self {
            Self::Silence(_) => track.auto_silence_chance,
            Self::Velocity(_) => track.auto_velocity_chance,
            Self::Pitch(_) => track.auto_pitch_chance,
            Self::Anticipation(..) | Self::Double(..) => track.auto_fill_chance,
            Self::Ghost(..) => track.auto_ghost_chance,
        }
    }
}

/// The track a variation works on: its place in the pattern, and whether it
/// is a generated drum line, which keeps its sound and its accents.
struct Line<'a> {
    index: usize,
    track: &'a Track,
    is_drum: bool,
}

/// Apply the flat-notes layer of one track, loop by loop.
pub(crate) fn apply(
    flat: &mut Hits,
    track_index: usize,
    track: &Track,
    (steps_in_loop, pattern_ticks): (i64, i64),
    macro_factor: f64,
    rng: &mut Rng,
    scales: &Scales,
) {
    // The pattern's variation macro moves the auto amounts only.
    let amount =
        if track.auto_mode { (track.auto_hit_amount() * macro_factor).min(100.0) } else { track.hit_variation };
    let budget = budget_for(amount);
    if budget <= 0 || steps_in_loop <= 0 {
        return;
    }
    let steps_per_beat = track.steps_per_beat();
    let loop_ticks = steps_in_loop as f64 * f64::from(TICK) / f64::from(steps_per_beat);
    let loop_count = ((pattern_ticks as f64 / loop_ticks).ceil() as i64).max(1);
    let budget = loop_budget(budget, loop_count);
    // The notes that play off the grid are found by their place on it.
    let is_shifted = track.notes.iter().any(|n| n.late_steps() != 0.0);
    let reach = if is_shifted { TICK.div_ceil(steps_per_beat.unsigned_abs()) } else { 0 };
    let line = Line { index: track_index, track, is_drum: track.auto_mode && instrument_family(&track.name).is_drum() };

    for loop_index in 0..loop_count {
        // Rounded from the step itself, as the engine places the repeats.
        let tick_of = |step: i64| step_to_tick(loop_index * steps_in_loop + step, steps_per_beat);
        let target = |step: i64| {
            let (beat, beat_step) = step_to_beat(step, steps_per_beat);
            Some(Target {
                tick: u32::try_from(tick_of(step)).ok()?,
                beat: i32::try_from(beat).ok()?,
                beat_step: i32::try_from(beat_step).ok()?,
            })
        };
        let played = first_hits(flat, (track_index, reach), steps_in_loop, pattern_ticks, tick_of);
        if played.is_empty() {
            continue;
        }
        let ops = candidate_ops(&played, steps_in_loop, line.is_drum, target);
        run_ops(flat, &line, ops, budget, rng, scales);
    }
}

/// The steps of a loop where the track plays, with its first note there
/// (`tick_of` gives the tick of a step of the loop), which plays at most
/// `reach` ticks off it.
fn first_hits(
    flat: &Hits,
    (track_index, reach): (usize, u32),
    steps_in_loop: i64,
    pattern_ticks: i64,
    tick_of: impl Fn(i64) -> i64,
) -> Vec<(i64, Slot)> {
    let mut played = Vec::new();
    for step in 0..steps_in_loop {
        let Ok(tick) = u32::try_from(tick_of(step)) else { continue };
        if i64::from(tick) >= pattern_ticks {
            continue;
        }
        let is_there = |hit: &Hit| hit.track == track_index && hit.grid_tick == tick;
        let mut near = flat.range(tick.saturating_sub(reach)..=tick.saturating_add(reach));
        let found = near.find_map(|(&at, hits)| Some((at, hits.iter().position(is_there)?)));
        played.extend(found.map(|slot| (step, slot)));
    }
    played
}

/// What a loop could do to its `played` steps: silence one between two
/// others, anticipate or double a hit onto the free step after it, accent
/// and transpose, add a ghost in a gap of three steps or more.
fn candidate_ops(
    played: &[(i64, Slot)],
    steps_in_loop: i64,
    is_drum_line: bool,
    target: impl Fn(i64) -> Option<Target>,
) -> Vec<HitOp> {
    let is_played = |step: i64| played.binary_search_by_key(&step, |&(s, _)| s).is_ok();
    let mut ops = Vec::new();
    for &(step, slot) in played {
        let next = (step < steps_in_loop - 1).then_some(step + 1);
        let has_prev = step > 0 && is_played(step - 1);
        let next_free = next.filter(|&n| !is_played(n));
        if let (false, Some(next)) = (has_prev, next_free)
            && let Some(target) = target(next)
        {
            ops.push(HitOp::Anticipation(slot, target));
        }
        if has_prev && next.is_some_and(is_played) {
            ops.push(HitOp::Silence(slot));
        }
        ops.push(HitOp::Velocity(slot));
        if !is_drum_line {
            ops.push(HitOp::Pitch(slot));
        }
        if let Some(next) = next_free
            && let Some(target) = target(next)
        {
            ops.push(HitOp::Double(slot, target));
        }
    }
    for pair in played.windows(2) {
        let ((step, slot), (next_step, _)) = (pair[0], pair[1]);
        let gap = next_step - step;
        if gap >= 3
            && let Some(target) = target(step + gap / 2)
        {
            ops.push(HitOp::Ghost(slot, target));
        }
    }
    ops
}

/// Run the operations that `ops` selects, as long as the loop's `budget`
/// pays for them; the notes they silence go last. A step gets one added
/// note at most: an anticipation, a double and a ghost may aim at the same.
#[expect(clippy::expect_used, reason = "the slots it changes were scanned from `flat`")]
fn run_ops(flat: &mut Hits, line: &Line, ops: Vec<HitOp>, budget: i32, rng: &mut Rng, scales: &Scales) {
    let mut silenced = Vec::new();
    let mut remaining = budget;
    let mut aimed = Vec::new();
    for op in select(ops, |op| op.chance(line.track), rng) {
        if op.cost() > remaining || op.target_tick().is_some_and(|tick| aimed.contains(&tick)) {
            continue;
        }
        aimed.extend(op.target_tick());
        remaining -= op.cost();
        let note_at = |flat: &Hits, (tick, index): Slot| flat[&tick][index].clone();
        match op {
            HitOp::Silence(slot) => silenced.push(slot),
            HitOp::Velocity((tick, index)) => {
                let note = &mut flat.get_mut(&tick).expect("scanned tick")[index];
                note.velocity = if line.is_drum {
                    round2(note.velocity * (DRUM_VELOCITY_FLOOR + rng.next_f64() * (1.0 - DRUM_VELOCITY_FLOOR)))
                } else {
                    round2(rng.next_f64())
                };
            }
            HitOp::Pitch((tick, index)) => {
                let pitch = pick_pitch(line.track, rng, scales);
                flat.get_mut(&tick).expect("scanned tick")[index].pitch = pitch;
            }
            HitOp::Anticipation(slot, target) => {
                let from = note_at(flat, slot);
                add(
                    flat,
                    line.index,
                    &from,
                    target,
                    round2((from.velocity * ANTICIPATION_SHARE).max(ANTICIPATION_FLOOR)),
                );
            }
            HitOp::Double(slot, target) => {
                let from = note_at(flat, slot);
                add(flat, line.index, &from, target, round2(from.velocity * DOUBLE_SHARE));
            }
            HitOp::Ghost(slot, target) => {
                let from = note_at(flat, slot);
                add(flat, line.index, &from, target, round2(from.velocity * GHOST_SHARE));
            }
        }
    }
    remove_silenced(flat, silenced);
}

/// Remove the silenced notes, the highest index first in each tick, and the
/// ticks left empty.
fn remove_silenced(flat: &mut Hits, mut silenced: Vec<Slot>) {
    silenced.sort_unstable_by(|a, b| b.cmp(a));
    for (tick, index) in silenced {
        let Some(notes) = flat.get_mut(&tick) else { continue };
        notes.remove(index);
        if notes.is_empty() {
            flat.remove(&tick);
        }
    }
}

/// A note added by the variation: pitch, pan and length of `from`, default everything else.
fn add(flat: &mut Hits, track_index: usize, from: &Hit, target: Target, velocity: f64) {
    flat.entry(target.tick).or_default().push(Hit {
        track: track_index,
        beat: target.beat,
        step: target.beat_step,
        grid_tick: target.tick,
        pitch: from.pitch,
        velocity,
        pan: from.pan,
        length_steps: from.length_steps,
        ..Hit::default()
    });
}

/// Largest transposition of the variation either way, in semitones: the MIDI range.
const MAX_PITCH_RANGE: f64 = 127.0;

/// A random transposition within ±`pitch_range` (±12 outside auto mode),
/// snapped to the nearest pitch of the track scale within that range when
/// `pitch_scale_lock` is on in auto mode (a tie goes to the one nearer the
/// root).
fn pick_pitch(track: &Track, rng: &mut Rng, scales: &Scales) -> f64 {
    let range = if track.auto_mode { track.pitch_range.clamp(0.0, MAX_PITCH_RANGE).floor() } else { 12.0 };
    let raw = rng.whole_within(range);
    if !track.auto_mode || !track.pitch_scale_lock {
        return raw;
    }
    let degrees = scales.steps_or_major(track.scale_name.as_deref());
    // Whole and within ±127: the cast is exact.
    let limit = range as i32;
    let in_scale = |pitch: &i32| degrees.contains(&pitch.rem_euclid(12));
    // The nearest to the raw pitch, the one nearer 0 on a tie.
    let nearest = (-limit..=limit)
        .filter(in_scale)
        .map(|pitch| ((f64::from(pitch) - raw).abs(), pitch))
        .min_by(|(a, a_pitch), (b, b_pitch)| a.total_cmp(b).then(a_pitch.abs().cmp(&b_pitch.abs())));
    nearest.map_or(0.0, |(_, pitch)| f64::from(pitch))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pattern, expand_hits};

    #[test]
    fn budget_buys_at_least_one_unit() {
        assert_eq!(budget_for(0.0), 0);
        assert_eq!(budget_for(1.0), 1);
        assert_eq!(budget_for(50.0), 8);
        assert_eq!(budget_for(100.0), 16);
    }

    #[test]
    fn the_budget_is_shared_between_the_loops_of_a_pattern() {
        assert_eq!(loop_budget(8, 1), 8);
        assert_eq!(loop_budget(8, 4), 2);
        assert_eq!(loop_budget(5, 16), 1);
        assert_eq!(loop_budget(0, 4), 0);
    }

    #[test]
    fn locked_pitch_stays_in_the_scale() {
        let track = Track {
            auto_mode: true,
            pitch_scale_lock: true,
            pitch_range: 24.0,
            scale_name: Some("dorian".into()),
            ..Track::default()
        };
        let (scales, _) =
            Scales::from_json(&crate::json::parse(r#"{"dorian":{"scaleSteps":[0,2,3,5,7,9,10]}}"#).unwrap());
        let mut rng = Rng::new(3);
        for _ in 0..500 {
            let pitch = pick_pitch(&track, &mut rng, &scales);
            assert!((-24.0..=24.0).contains(&pitch));
            assert!([0, 2, 3, 5, 7, 9, 10].contains(&(pitch as i32).rem_euclid(12)), "{pitch}");
        }
        // A degree past the range is not taken: 3 snaps to 0, not to 4.
        let (triad, _) = Scales::from_json(&crate::json::parse(r#"{"triad":{"scaleSteps":[0,4,7]}}"#).unwrap());
        let narrow = Track { pitch_range: 3.0, scale_name: Some("triad".into()), ..track };
        for _ in 0..500 {
            let pitch = pick_pitch(&narrow, &mut rng, &triad);
            assert_eq!(pitch, 0.0, "the root: the triad's only pitch within ±3");
        }
    }

    #[test]
    fn a_step_gets_one_added_note_at_most() {
        let track = Track {
            auto_mode: true,
            auto_fill_chance: Chance::new(1.0),
            auto_ghost_chance: Chance::new(1.0),
            ..Track::default()
        };
        let hit = Hit { source: Some(0), ..Hit::default() };
        let mut flat = Hits::from([(0, vec![hit])]);
        let target = Target { tick: 12, beat: 0, beat_step: 1 };
        let ops =
            vec![HitOp::Anticipation((0, 0), target), HitOp::Double((0, 0), target), HitOp::Ghost((0, 0), target)];
        let line = Line { index: 0, track: &track, is_drum: false };
        run_ops(&mut flat, &line, ops, 16, &mut Rng::new(1), &Scales::default());
        assert_eq!(flat[&12].len(), 1, "one copy on the step, not three");
    }

    #[test]
    fn note_probability_never_falls_below_the_floor() {
        let track = Track {
            auto_mode: true,
            auto_note_variation: Some(100.0),
            auto_retrigger_chance: Chance::new(0.0),
            auto_euclidean_chance: Chance::new(0.0),
            auto_note_probability_chance: Chance::new(1.0),
            auto_note_probability_range: 100.0,
            notes: vec![Note::default(); 4],
            ..Track::default()
        };
        let mut rng = Rng::new(2);
        let probs: Vec<f64> = (0..50)
            .flat_map(|_| {
                vary_notes(&track, &SpanResolver::new(&track), 1.0, &mut rng).into_values().map(|n| n.probability)
            })
            .collect();
        assert!(probs.iter().any(|&p| p < 0.5));
        assert!(probs.iter().all(|&p| (NOTE_PROBABILITY_FLOOR..=1.0).contains(&p)), "{probs:?}");
    }

    #[test]
    fn no_amount_no_draw() {
        let track = Track { notes: vec![Note::default()], ..Track::default() };
        let mut rng = Rng::new(1);
        let before = rng.clone().next_u64();
        assert!(vary_notes(&track, &SpanResolver::new(&track), 1.0, &mut rng).is_empty());
        let mut flat = Hits::new();
        apply(&mut flat, 0, &track, (128, 128), 1.0, &mut rng, &Scales::default());
        assert_eq!(rng.next_u64(), before);
    }

    #[test]
    fn a_note_off_the_grid_varies_as_one_on_it() {
        let hits = |shift_steps: f64| {
            let note = |step| Note { step, shift_steps, ..Note::default() };
            let mut track = Track::new("PERC", 1, 4);
            track.hit_variation = 100.0;
            track.notes = (0..4).map(note).collect();
            let pattern = Pattern { beat_count: 1, tracks: vec![track], ..Pattern::default() };
            let hits = expand_hits(&pattern, 0, &mut Rng::new(3), &Scales::default());
            let mut hits: Vec<_> = hits.into_values().flatten().map(|h| (h.grid_tick, h.velocity, h.pitch)).collect();
            hits.sort_by_key(|h| h.0);
            hits
        };
        let on_the_grid = hits(0.0);
        assert!(on_the_grid.iter().any(|&(_, velocity, _)| velocity != Note::default().velocity), "varied");
        assert_eq!(hits(0.1), on_the_grid, "late");
        assert_eq!(hits(-0.1), on_the_grid, "early");
    }

    /// Note variation at 100 on `track` in auto mode, with the retrigger and
    /// Euclidean chances alone: what it does to its notes, over many draws.
    fn repeats_drawn(track: &Track) -> Vec<Note> {
        let track = Track {
            auto_mode: true,
            auto_note_variation: Some(100.0),
            auto_retrigger_chance: Chance::new(1.0),
            auto_euclidean_chance: Chance::new(1.0),
            auto_note_probability_chance: Chance::new(0.0),
            ..track.clone()
        };
        let (spans, mut rng) = (SpanResolver::new(&track), Rng::new(4));
        (0..100).flat_map(|_| vary_notes(&track, &spans, 1.0, &mut rng).into_values()).collect()
    }

    #[test]
    fn a_plain_note_is_only_varied_into_one_that_plays_otherwise() {
        let mut track = Track::new("PERC", 4, 4);
        track.notes = (0..4).map(|beat| Note { beat, ..Note::default() }).collect();
        let varied = repeats_drawn(&track);
        assert!(varied.iter().any(|n| n.retrigger_count > 1) && varied.iter().any(|n| n.euclidean_pulses == 2));
        assert!(varied.iter().all(|n| n.retrigger_count > 1 || n.euclidean_pulses > 1), "{varied:?}");
        // No free step before the next note: no fill.
        track.beat_count = 1;
        track.notes = (0..4).map(|step| Note { step, ..Note::default() }).collect();
        assert!(repeats_drawn(&track).iter().all(|n| n.retrigger_count > 1 && n.euclidean_pulses == 0));
        // A repeated note may still go back to a single hit.
        track.notes[0].retrigger_count = 3;
        assert!(repeats_drawn(&track).iter().any(|n| n.retrigger_count == 1));
    }

    #[test]
    fn a_variation_macro_at_0_stops_the_auto_mode() {
        let track = Track { auto_mode: true, auto_hit_variation: Some(100.0), ..Track::default() };
        let written = Hits::from([(0, vec![Hit::default()])]);
        let varied = |macro_factor: f64| {
            let (mut flat, mut rng) = (written.clone(), Rng::new(1));
            for _ in 0..20 {
                apply(&mut flat, 0, &track, (128, 128), macro_factor, &mut rng, &Scales::default());
            }
            flat
        };
        assert_eq!(varied(0.0), written);
        assert_ne!(varied(1.0), written);
    }

    #[test]
    fn a_varied_drum_is_softer_down_to_the_floor() {
        let track = Track::default();
        let line = Line { index: 0, track: &track, is_drum: true };
        let mut rng = Rng::new(1);
        for _ in 0..50 {
            let mut flat = Hits::from([(0, vec![Hit { velocity: 0.8, ..Hit::default() }])]);
            run_ops(&mut flat, &line, vec![HitOp::Velocity((0, 0))], 16, &mut rng, &Scales::default());
            let velocity = flat[&0][0].velocity;
            assert!((round2(0.8 * DRUM_VELOCITY_FLOOR)..=0.8).contains(&velocity), "{velocity}");
        }
    }
}
