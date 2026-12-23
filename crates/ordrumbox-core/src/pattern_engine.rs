//! The pattern engine: one pass of a
//! pattern projected onto a flat timeline of ticks, with every repeat,
//! arpeggio note, euclidean fill and variation resolved.
//!
//! All randomness (probabilities, `random` arpeggios, variations) is drawn
//! from the [`Rng`] passed in: same seed, same pass. A pass whose notes are
//! all certain draws nothing.

use std::collections::BTreeMap;

use crate::arp;
use crate::euclidean;
use crate::hit::Hit;
use crate::note::{MIN_LENGTH_STEPS, Note};
use crate::num::non_negative;
use crate::pattern::Pattern;
use crate::rng::Rng;
use crate::scales::Scales;
use crate::steps::{TICK, absolute_step, beat_ticks, position_to_tick, step_to_tick};
use crate::track::Track;
use crate::variation;

/// The most hits a pass plays, far past what an edit makes: what a file may
/// give is bounded setting by setting (beats, steps, repeats), their product here.
pub const MAX_PASS_HITS: usize = 1 << 20;

/// The hits of one pass (the notes expanded into what plays), by tick (a beat is [`TICK`] ticks).
pub type Hits = BTreeMap<u32, Vec<Hit>>;

/// Length of one pattern pass, in ticks: its beats, at least one.
#[must_use]
pub fn pattern_ticks(pattern: &Pattern) -> i64 {
    beat_ticks(pattern.beat_count())
}

/// [`pattern_ticks`] as the player counts ticks, in a `u32`.
#[must_use]
pub fn pattern_pass_ticks(pattern: &Pattern) -> u32 {
    TICK.saturating_mul(pattern.beat_count().unsigned_abs())
}

/// Length of one loop of a track, in steps: `loopAtStep` when set, else the
/// track's own `beatCount`.
#[must_use]
pub fn track_loop_steps(track: &Track) -> i64 {
    match track.loop_steps {
        Some(steps) if steps > 0 => i64::from(steps),
        _ => track.step_count(),
    }
}

/// The step where `track` starts over in a pass of `pattern_ticks`; `None`
/// when its loop is as long as the pass or longer, and it plays once.
#[must_use]
pub fn loop_restart_step(track: &Track, pattern_ticks: i64) -> Option<i64> {
    let loop_steps = track_loop_steps(track);
    (step_to_tick(loop_steps, track.steps_per_beat()) < pattern_ticks).then_some(loop_steps)
}

/// Absolute steps where a note written at `step` of `track` plays in a pass
/// of `pattern_ticks`: none past the pass end, every loop when it sits
/// inside the loop, once otherwise. What plays, and what the grid and the
/// piano roll light.
#[must_use]
pub fn played_steps(track: &Track, step: i64, pattern_ticks: i64) -> Vec<i64> {
    steps_in_pass(step, track_loop_steps(track), track.steps_per_beat(), pattern_ticks)
}

/// [`played_steps`] of a track of `steps_per_beat` that loops every `loop_steps`.
pub(crate) fn steps_in_pass(step: i64, loop_steps: i64, steps_per_beat: i32, pattern_ticks: i64) -> Vec<i64> {
    if step_to_tick(step, steps_per_beat) >= pattern_ticks {
        return Vec::new();
    }
    loop_occurrences(step, loop_steps, steps_per_beat, pattern_ticks)
}

/// Does a note with this `cycle`/`cycle_offset` fire on pass `pass`? It fires
/// once every `cycle` passes, on the pass where `(pass + offset) % cycle == 0`.
/// A `cycle` of 0 never fires.
pub fn fires_on_pass(offset: i32, cycle: i32, pass: u32) -> bool {
    if cycle == 0 {
        return false;
    }
    let cycle = i64::from(cycle);
    (i64::from(pass) + i64::from(offset)).rem_euclid(cycle) == 0
}

/// Compute pass `pass` (0-based, it selects the notes by `cycle`/`cycle_offset`) of a
/// pattern. Within a tick, notes come in track order,
/// then note order, then repeats. The notes past [`MAX_PASS_HITS`] are left out.
pub fn expand_hits(pattern: &Pattern, pass: u32, rng: &mut Rng, scales: &Scales) -> Hits {
    let mut flat = Hits::new();
    let pattern_ticks = pattern_ticks(pattern);
    let macro_factor = pattern.macros.variation_factor();
    let mut room = MAX_PASS_HITS;
    for (track_index, track) in pattern.tracks.iter().enumerate() {
        let spans = SpanResolver::new(track);
        let varied = variation::vary_notes(track, &spans, macro_factor, rng);
        // In auto mode only note.probability gates.
        let track_probability = track.effective_probability();

        for (note_index, source) in track.notes.iter().enumerate() {
            let note = varied.get(&note_index).unwrap_or(source);
            if !fires_on_pass(note.cycle_offset, note.cycle, pass) || !rng.chance(track_probability * note.probability)
            {
                continue;
            }
            let step = absolute_step(note.beat, note.step, track.steps_per_beat());
            let late_ticks = position_to_tick(note.late_steps(), track.steps_per_beat());
            let note_context = NoteContext { track_index, track, note, note_index, pattern_ticks, late_ticks };
            let occurrences = played_steps(track, step, pattern_ticks);
            let Some(left) = room.checked_sub(occurrences.len().saturating_mul(spans.hit_count(note))) else {
                room = 0;
                break;
            };
            room = left;
            let fills = note_context.euclidean_fills(&spans);
            for at in occurrences {
                note_context.add_sub_notes(&mut flat, at, rng);
                note_context.add_euclidean_fill(&mut flat, at, &fills, rng);
            }
        }
        let loop_steps = track_loop_steps(track);
        variation::apply(&mut flat, track_index, track, (loop_steps, pattern_ticks), macro_factor, rng, scales);
    }
    for (track_index, track) in pattern.tracks.iter().enumerate().filter(|(_, t)| t.legato) {
        extend_to_next_note(&mut flat, track_index, track.steps_per_beat(), pattern_ticks);
    }
    flat
}

/// Whether a pass of `pattern` where every note plays holds more than
/// [`MAX_PASS_HITS`], and so leaves notes out.
#[must_use]
pub(crate) fn is_over_pass_hits(pattern: &Pattern) -> bool {
    let pattern_ticks = pattern_ticks(pattern);
    let mut room = MAX_PASS_HITS;
    pattern.tracks.iter().any(|track| {
        let spans = SpanResolver::new(track);
        track.notes.iter().any(|note| {
            let step = absolute_step(note.beat, note.step, track.steps_per_beat());
            let count = played_steps(track, step, pattern_ticks).len().saturating_mul(spans.hit_count(note));
            let is_over = count > room;
            room = room.saturating_sub(count);
            is_over
        })
    })
}

/// Make every hit of `track_index` last until the next tick where that track
/// plays (the last ones, until the pass end): a legato line.
fn extend_to_next_note(flat: &mut Hits, track_index: usize, steps_per_beat: i32, pattern_ticks: i64) {
    let step_ticks = f64::from(TICK) / f64::from(steps_per_beat);
    let mut next_tick = pattern_ticks;
    for (&tick, hits) in flat.iter_mut().rev() {
        let mut played = false;
        for hit in hits.iter_mut().filter(|h| h.track == track_index) {
            hit.length_steps = ((next_tick - i64::from(tick)) as f64 / step_ticks).max(MIN_LENGTH_STEPS);
            played = true;
        }
        if played {
            next_tick = i64::from(tick);
        }
    }
}

/// Absolute steps where a note at `step` sounds: repeated every loop when it
/// sits inside the loop, once otherwise. Each one is turned into a tick from
/// its own step, so a loop of a fractional tick length (4 steps at 5 a beat,
/// 76.8 ticks) does not drift.
fn loop_occurrences(step: i64, loop_steps: i64, steps_per_beat: i32, pattern_ticks: i64) -> Vec<i64> {
    let tick = |step: i64| step_to_tick(step, steps_per_beat);
    if step >= loop_steps || loop_steps <= 0 || tick(loop_steps) >= pattern_ticks {
        return vec![step];
    }
    (0..).map(|i| step + i * loop_steps).take_while(|&s| tick(s) < pattern_ticks).collect()
}

/// End (exclusive step) of the span a note's euclidean fill covers: the next
/// occupied step of the track, the loop point if it comes first, else the
/// track end. Built once per track and pass.
#[derive(Debug)]
pub struct SpanResolver {
    /// The steps with a note, in order.
    occupied: Vec<i64>,
    last: i64,
    loop_at: Option<i64>,
    steps_per_beat: i32,
}

impl SpanResolver {
    /// The resolver of `track`'s notes.
    pub fn new(track: &Track) -> Self {
        let steps_per_beat = track.steps_per_beat();
        let mut occupied: Vec<i64> =
            track.notes.iter().map(|n| absolute_step(n.beat, n.step, steps_per_beat)).collect();
        occupied.sort_unstable();
        Self { occupied, last: track.step_count(), loop_at: track.loop_steps.map(i64::from), steps_per_beat }
    }

    /// End (exclusive step) of the span of `note`, a note of the track.
    pub fn end(&self, note: &Note) -> i64 {
        let first = absolute_step(note.beat, note.step, self.steps_per_beat);
        let next = self.occupied.get(self.occupied.partition_point(|&step| step <= first));
        let end = next.copied().filter(|&step| step < self.last).unwrap_or(self.last);
        match self.loop_at {
            Some(loop_at) if loop_at > first && loop_at < end => loop_at,
            _ => end,
        }
    }

    /// The hits of a euclidean fill of `pulses` on `note`, itself included:
    /// one a step at most, up to the end of its span.
    pub(crate) fn onset_count(&self, note: &Note, pulses: i32) -> i64 {
        let span = self.end(note) - absolute_step(note.beat, note.step, self.steps_per_beat);
        i64::from(pulses).min(span).max(1)
    }

    /// The most hits `note` plays each time it sounds: itself, its repeats
    /// and its fill.
    fn hit_count(&self, note: &Note) -> usize {
        let fill_count = self.onset_count(note, note.euclidean_pulses) - 1;
        non_negative(note.retrigger_count.max(1)).saturating_add(usize::try_from(fill_count).unwrap_or(usize::MAX))
    }
}

/// One written (or varied) note being expanded.
struct NoteContext<'a> {
    track_index: usize,
    track: &'a Track,
    note: &'a Note,
    note_index: usize,
    pattern_ticks: i64,
    /// How late every hit of the note is, in ticks (its `shiftSteps`).
    late_ticks: i64,
}

impl NoteContext<'_> {
    fn push(&self, flat: &mut Hits, tick: i64, pitch_offset: f64, is_repeat: bool) {
        self.push_at(flat, tick, pitch_offset, self.note.velocity, is_repeat);
    }

    /// A hit at `tick` and the note's shift: one shifted before the pattern
    /// start plays on its first tick, one shifted past its end is left out.
    fn push_at(&self, flat: &mut Hits, tick: i64, pitch_offset: f64, velocity: f64, is_repeat: bool) {
        let Ok(grid_tick) = u32::try_from(tick) else { return }; // before the pattern start
        let shifted = (i64::from(grid_tick) + self.late_ticks).max(0);
        if shifted >= self.pattern_ticks {
            return;
        }
        let Ok(tick) = u32::try_from(shifted) else { return };
        flat.entry(tick).or_default().push(Hit {
            track: self.track_index,
            source: Some(self.note_index),
            beat: self.note.beat,
            step: self.note.step,
            grid_tick,
            is_repeat,
            pitch: self.note.pitch + pitch_offset,
            velocity,
            pan: self.note.pan,
            length_steps: self.note.held_steps(),
        });
    }

    /// Tick of the `i`-th repeat / arpeggio note of the note sounding at
    /// absolute step `at`: rounded from its exact place, so the repeats keep
    /// their spacing where a step is a fractional number of ticks.
    fn repeat_tick(&self, at: i64, i: usize) -> i64 {
        let offset = i as f64 * self.note.retrigger_spacing.steps();
        position_to_tick(at as f64 + offset, self.track.steps_per_beat())
    }

    /// The note sounding at absolute step `at` and its repeats, or its
    /// arpeggio. Every arpeggio note, the first included, and every repeat
    /// after the first pass `retriggerProbability`; the repeats fade by
    /// `retriggerFade`.
    fn add_sub_notes(&self, flat: &mut Hits, at: i64, rng: &mut Rng) {
        let note = self.note;
        let trigger = note.retrigger_probability;
        if let Some(sequence) = arp::sequence(&note.arp, rng) {
            for i in 0..arp::note_count(note.retrigger_count) {
                let tick = self.repeat_tick(at, i);
                if rng.chance(trigger) && tick < self.pattern_ticks {
                    self.push(flat, tick, sequence[i % sequence.len()], i > 0);
                }
            }
        } else {
            self.push(flat, step_to_tick(at, self.track.steps_per_beat()), 0.0, false);
            for i in 1..non_negative(note.retrigger_count) {
                let tick = self.repeat_tick(at, i);
                if rng.chance(trigger) && tick < self.pattern_ticks {
                    self.push_at(flat, tick, 0.0, note.velocity * note.retrigger_gain(i), true);
                }
            }
        }
    }

    /// The note's euclidean onsets over the span to the next note, in steps
    /// after it: the same each time it sounds.
    fn euclidean_fills(&self, spans: &SpanResolver) -> Vec<i64> {
        let note = self.note;
        let span = spans.end(note) - absolute_step(note.beat, note.step, self.track.steps_per_beat());
        euclidean::fill_positions(0, span, note.euclidean_pulses, note.euclidean_rotation)
    }

    /// The euclidean onsets `fills` of the note sounding at absolute step `at`; with an arpeggio they continue its sequence
    /// after the arpeggio notes.
    fn add_euclidean_fill(&self, flat: &mut Hits, at: i64, fills: &[i64], rng: &mut Rng) {
        let note = self.note;
        if note.euclidean_pulses <= 0 {
            return;
        }
        let sequence = arp::sequence(&note.arp, rng);
        let steps_per_beat = self.track.steps_per_beat();
        for (i, step) in fills.iter().enumerate() {
            // From the onset's own step, as a note written there would be.
            let tick = step_to_tick(at + step, steps_per_beat);
            if tick >= self.pattern_ticks || !rng.chance(note.retrigger_probability) {
                continue;
            }
            let offset = sequence.as_ref().map_or(0.0, |seq| {
                let index = arp::note_count(note.retrigger_count) + i;
                seq[index % seq.len()]
            });
            self.push(flat, tick, offset, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;
    use crate::library::Library;

    fn pattern(text: &str) -> Pattern {
        let (library, report) = Library::parse(&format!(r#"{{"patterns":[{text}]}}"#)).unwrap();
        assert!(report.issues.is_empty(), "{:?}", report.issues);
        library.patterns.into_iter().next().unwrap()
    }

    fn ticks(pattern: &Pattern, pass: u32) -> Vec<(u32, f64)> {
        let flat = expand_hits(pattern, pass, &mut Rng::new(0), &Scales::default());
        flat.iter().flat_map(|(&tick, notes)| notes.iter().map(move |n| (tick, n.pitch))).collect()
    }

    #[test]
    fn every_and_pos_select_passes() {
        assert!(fires_on_pass(0, 1, 7));
        assert!(fires_on_pass(0, 2, 2) && !fires_on_pass(0, 2, 1));
        assert!(fires_on_pass(1, 2, 1) && !fires_on_pass(1, 2, 2));
        assert!(fires_on_pass(1, 4, 3) && fires_on_pass(1, 4, 7));
        assert!(!fires_on_pass(0, 0, 0));
    }

    #[test]
    fn retriggers_follow_the_rate_code() {
        let p = pattern(r#"{"tracks":[{"notes":[{"retriggerCount":4,"rate":8}]}]}"#);
        assert_eq!(ticks(&p, 0), [(0, 0.0), (24, 0.0), (48, 0.0), (72, 0.0)]);
        let p = pattern(r#"{"tracks":[{"notes":[{"retriggerCount":3,"rate":4}]}]}"#);
        assert_eq!(ticks(&p, 0), [(0, 0.0), (12, 0.0), (24, 0.0)]);
    }

    #[test]
    fn repeats_fade_towards_silence() {
        let velocities = |text: &str| {
            let p = pattern(text);
            let flat = expand_hits(&p, 0, &mut Rng::new(0), &Scales::default());
            flat.values().flatten().map(|hit| (hit.velocity * 100.0).round() / 100.0).collect::<Vec<_>>()
        };
        let notes = r#"{"tracks":[{"notes":[{"velocity":1,"retriggerCount":4,"rate":8"#;
        assert_eq!(velocities(&format!("{notes}}}]}}]}}")), [1.0, 0.85, 0.7, 0.55]);
        assert_eq!(velocities(&format!(r#"{notes},"retriggerFade":0}}]}}]}}"#)), [1.0; 4]);
        assert_eq!(velocities(&format!(r#"{notes},"retriggerFade":1}}]}}]}}"#)), [1.0, 0.75, 0.5, 0.25]);
        // An arpeggio does not fade.
        assert_eq!(velocities(&format!(r#"{notes},"arp":[0,4]}}]}}]}}"#)), [1.0; 4]);
    }

    #[test]
    fn notes_inside_the_loop_repeat() {
        let p = pattern(r#"{"tracks":[{"loopAtStep":4,"notes":[{"beatStep":1},{"beat":2}]}]}"#);
        assert_eq!(ticks(&p, 0), [(24, 0.0), (120, 0.0), (192, 0.0), (216, 0.0), (312, 0.0)]);
    }

    #[test]
    fn a_loop_of_two_beats_plays_twice_in_a_pattern_of_four() {
        let p = pattern(r#"{"beatCount":4,"tracks":[{"loopLength":8,"notes":[{"beat":1},{"beat":3}]}]}"#);
        let track = &p.tracks[0];
        let ticks_of = pattern_ticks(&p);
        assert_eq!(loop_restart_step(track, ticks_of), Some(8));
        // Inside the loop: every loop; past it: once.
        assert_eq!(played_steps(track, 4, ticks_of), [4, 12]);
        assert_eq!(played_steps(track, 12, ticks_of), [12]);
        assert_eq!(ticks(&p, 0), [(96, 0.0), (288, 0.0), (288, 0.0)]);
        // A track of 3 beats, no loop point, starts over at its end; one of 4 does not.
        let short = Track { beat_count: 3, loop_steps: None, ..track.clone() };
        assert_eq!(loop_restart_step(&short, ticks_of), Some(12));
        assert_eq!(loop_restart_step(&Track { beat_count: 4, ..short.clone() }, ticks_of), None);
        // Past the pass end: nothing.
        assert_eq!(played_steps(&short, 16, ticks_of), []);
    }

    #[test]
    fn a_damaged_beat_count_plays_one_beat() {
        let mut p = pattern(r#"{"tracks":[{"notes":[{}]}]}"#);
        p.beat_count = 0;
        assert_eq!((pattern_ticks(&p), pattern_pass_ticks(&p)), (96, 96));
        assert_eq!(ticks(&p, 0), [(0, 0.0)]);
    }

    #[test]
    fn triplets_fall_on_whole_ticks() {
        let p = pattern(r#"{"tracks":[{"stepsPerBeat":3,"notes":[{"retriggerCount":4,"rate":8}]}]}"#);
        assert_eq!(ticks(&p, 0), [(0, 0.0), (32, 0.0), (64, 0.0), (96, 0.0)]);
        let p = pattern(r#"{"tracks":[{"stepsPerBeat":6,"notes":[{"step":5},{"beat":1,"step":1}]}]}"#);
        assert_eq!(ticks(&p, 0), [(80, 0.0), (112, 0.0)]);
    }

    #[test]
    fn a_loop_of_a_fractional_tick_length_does_not_drift() {
        // 4 steps at 5 a beat last 76.8 ticks: each repeat is rounded from
        // its own step (0, 77, 154, 230, 307), not from a floored loop
        // (0, 76, 152, 228, 304).
        let p = pattern(r#"{"tracks":[{"beatCount":4,"stepsPerBeat":5,"loopAtStep":4,"notes":[{}]}]}"#);
        assert_eq!(ticks(&p, 0), [(0, 0.0), (77, 0.0), (154, 0.0), (230, 0.0), (307, 0.0)]);
    }

    #[test]
    fn repeats_of_a_fractional_tick_spacing_do_not_drift() {
        // A step at 5 a beat is 19.2 ticks: each repeat is rounded from its
        // own place (0, 19, 38, 58), not from a rounded spacing (0, 19, 38, 57).
        let p = pattern(r#"{"tracks":[{"stepsPerBeat":5,"notes":[{"retriggerCount":4,"rate":8}]}]}"#);
        assert_eq!(ticks(&p, 0), [(0, 0.0), (19, 0.0), (38, 0.0), (58, 0.0)]);
    }

    #[test]
    fn a_euclidean_onset_lands_where_a_written_note_would() {
        // 2 pulses over the 2 steps to the next note, at 5 a beat: the onset
        // at step 3 is tick 58, as a note written there, not 38 + 19.
        let p = pattern(r#"{"tracks":[{"stepsPerBeat":5,"notes":[{"step":2,"euclideanPulses":2},{"step":4}]}]}"#);
        assert_eq!(ticks(&p, 0), [(38, 0.0), (58, 0.0), (77, 0.0)]);
    }

    #[test]
    fn a_shift_moves_the_note_and_its_repeats_off_the_grid() {
        // A step of 24 ticks: a quarter of a step late is 6 ticks, early -6.
        let p = pattern(r#"{"tracks":[{"notes":[{"beat":1,"shiftSteps":0.25,"retriggerCount":2,"rate":8}]}]}"#);
        assert_eq!(ticks(&p, 0), [(102, 0.0), (126, 0.0)]);
        let p = pattern(r#"{"tracks":[{"notes":[{"beat":1,"shiftSteps":-0.25}]}]}"#);
        assert_eq!(ticks(&p, 0), [(90, 0.0)]);
        // Before the pattern start: its first tick. Past half a step: half a step.
        let p = pattern(r#"{"tracks":[{"notes":[{"shiftSteps":-0.25},{"beat":2,"shiftSteps":3}]}]}"#);
        assert_eq!(ticks(&p, 0), [(0, 0.0), (204, 0.0)]);
    }

    #[test]
    fn a_hit_is_held_as_long_as_its_note() {
        let p = pattern(r#"{"tracks":[{"notes":[{},{"beat":1,"lengthSteps":2.5},{"beat":2,"lengthSteps":0}]}]}"#);
        let flat = expand_hits(&p, 0, &mut Rng::new(0), &Scales::default());
        let lengths: Vec<f64> = flat.values().flatten().map(|hit| hit.length_steps).collect();
        assert_eq!(lengths, [1.0, 2.5, crate::note::MIN_LENGTH_STEPS]);
    }

    #[test]
    fn a_legato_track_holds_each_note_until_the_next() {
        let p = pattern(r#"{"tracks":[{"legato":true,"notes":[{},{"step":2},{"beat":2,"lengthSteps":0.5}]}]}"#);
        let flat = expand_hits(&p, 0, &mut Rng::new(0), &Scales::default());
        let lengths: Vec<f64> = flat.values().flatten().map(|hit| hit.length_steps).collect();
        // 4 steps a beat, a 4-beat pattern: the last note runs to step 16.
        assert_eq!(lengths, [2.0, 6.0, 8.0]);
    }

    #[test]
    fn arpeggio_offsets_pitch() {
        let p = pattern(r#"{"tracks":[{"notes":[{"pitch":-12,"arp":[0,4,7],"retriggerCount":4,"rate":8}]}]}"#);
        assert_eq!(ticks(&p, 0), [(0, -12.0), (24, -8.0), (48, -5.0), (72, -12.0)]);
    }

    #[test]
    fn auto_mode_ignores_the_track_probability() {
        let manual = pattern(r#"{"tracks":[{"probability":0,"notes":[{"beat":1}]}]}"#);
        assert!(ticks(&manual, 0).is_empty());
        let auto = pattern(
            r#"{"tracks":[{"probability":0,"auto":true,"auto_variation":0,"auto_variation2":0,"notes":[{"beat":1}]}]}"#,
        );
        assert_eq!(ticks(&auto, 0), [(TICK, 0.0)]);
    }

    #[test]
    fn certain_patterns_draw_no_randomness() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/song.json")).unwrap();
        let (library, _) = Library::from_json(&json::parse(&text).unwrap());
        let rock = library.pattern("rock").unwrap();
        let mut rng = Rng::new(9);
        let before = rng.clone().next_u64();
        expand_hits(rock, 0, &mut rng, &Scales::default());
        assert_eq!(rng.next_u64(), before);
    }
}
