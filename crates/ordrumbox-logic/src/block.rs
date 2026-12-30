//! A block of notes: what a zone drawn over the pattern grid holds, copied,
//! cut and pasted row by row, as in a spreadsheet. Tracks may have different
//! steps per beat, so a zone spans time in [`BEAT_UNITS`], not steps.

use ordrumbox_core::steps::{MAX_LOADED_STEPS_PER_BEAT, absolute_step, step_to_beat};
use ordrumbox_core::{Note, Pattern, Track};

/// Units in a beat: a multiple of every steps per beat an edit sets (1 to 8),
/// so that their steps start on whole units. The other steps per beat of a
/// file, up to one per tick, start on the next unit: a step is several units
/// long, so [`step_at`] and [`nearest_step`] still find it.
pub const BEAT_UNITS: i64 = 840;

// Checked at build: with less, a step moved by the start of another would
// round to its neighbour.
const _: () = assert!(BEAT_UNITS > 4 * MAX_LOADED_STEPS_PER_BEAT as i64, "a step is more than 4 units");

/// A step of a track: the corner of a zone, or where a block is pasted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepAt {
    pub track: usize,
    pub beat: i32,
    pub step: i32,
}

impl StepAt {
    /// The first step of the first track.
    pub const FIRST: Self = Self { track: 0, beat: 0, step: 0 };
}

/// A rectangle of the grid: rows `first_track..=last_track`, and the time
/// from `start_units` (included) to `end_units` (excluded).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zone {
    pub first_track: usize,
    pub last_track: usize,
    pub start_units: i64,
    pub end_units: i64,
}

/// A side of a zone, of the grid or of the piano roll, moved on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneEdge {
    /// The start in time, to a step's start.
    Start,
    /// The end in time, to the end of a step.
    End,
    /// The top: its first row, or its highest key.
    Top,
    /// The bottom: its last row, or its lowest key.
    Bottom,
}

impl Zone {
    /// The zone from the step `a` to the step `b`, both included, whichever
    /// corners they are; `None` when one of their tracks is not in `pattern`.
    #[must_use]
    pub fn between(pattern: &Pattern, a: StepAt, b: StepAt) -> Option<Self> {
        let span = |at: StepAt| {
            let track = pattern.tracks.get(at.track)?;
            let start = |step| step_start_units(at.beat, step, track.steps_per_beat());
            Some((start(at.step), start(at.step + 1)))
        };
        let (a_start, a_end) = span(a)?;
        let (b_start, b_end) = span(b)?;
        Some(Self {
            first_track: a.track.min(b.track),
            last_track: a.track.max(b.track),
            start_units: a_start.min(b_start),
            end_units: a_end.max(b_end),
        })
    }

    /// The whole of `pattern`: every track, every beat; `None` without a track.
    #[must_use]
    pub fn whole(pattern: &Pattern) -> Option<Self> {
        let last_track = pattern.tracks.len().checked_sub(1)?;
        Some(Self {
            first_track: 0,
            last_track,
            start_units: 0,
            end_units: i64::from(pattern.beat_count()) * BEAT_UNITS,
        })
    }

    /// The zone `units` later and `rows` rows down (below 0: earlier, up),
    /// kept from the first row and the pattern's start.
    #[must_use]
    pub fn shifted(&self, units: i64, rows: isize) -> Self {
        let units = units.max(-self.start_units);
        let rows = rows.max(0_isize.saturating_sub_unsigned(self.first_track));
        Self {
            first_track: self.first_track.saturating_add_signed(rows),
            last_track: self.last_track.saturating_add_signed(rows),
            start_units: self.start_units + units,
            end_units: self.end_units + units,
        }
    }

    /// How far the zone goes, in units and rows, dragged by `beats` and `rows`
    /// from the step `from`: whole steps of that step's track, the zone kept
    /// inside `pattern`.
    #[must_use]
    pub fn shift_within(&self, pattern: &Pattern, from: StepAt, beats: f64, rows: isize) -> (i64, isize) {
        let steps_per_beat = pattern.tracks.get(from.track).map_or(1, Track::steps_per_beat);
        let first = absolute_step(from.beat, from.step, steps_per_beat);
        // To the nearest step: a grip is pressed on the border of two.
        let steps = (beats * f64::from(steps_per_beat)).round() as i64;
        let units = step_start(first + steps, steps_per_beat) - step_start(first, steps_per_beat);
        let total = i64::from(pattern.beat_count()) * BEAT_UNITS;
        let units = units.clamp(-self.start_units, (total - self.end_units).max(-self.start_units));
        let room = pattern.tracks.len().saturating_sub(self.last_track + 1);
        (units, rows.clamp(-(self.first_track as isize), room as isize))
    }

    /// The zone with `edge` moved to the step of its first track that `units`
    /// is in (`Start`, `End`), or to the row `row` (`Top`, `Bottom`); it keeps
    /// at least one step and one row.
    #[must_use]
    pub fn with_edge(self, pattern: &Pattern, edge: ZoneEdge, units: i64, row: usize) -> Self {
        let steps_per_beat = pattern.tracks.get(self.first_track).map_or(1, Track::steps_per_beat);
        let step = step_at(units, steps_per_beat);
        match edge {
            ZoneEdge::Start => {
                let last = step_at(self.end_units - 1, steps_per_beat);
                Self { start_units: step_start(step.min(last).max(0), steps_per_beat), ..self }
            }
            ZoneEdge::End => {
                let first = step_at(self.start_units, steps_per_beat);
                Self { end_units: step_start(step.max(first) + 1, steps_per_beat), ..self }
            }
            ZoneEdge::Top => Self { first_track: row.min(self.last_track), ..self },
            ZoneEdge::Bottom => Self { last_track: row.max(self.first_track), ..self },
        }
    }

    /// Whether a note starting at `units` on track `t` is inside.
    #[must_use]
    pub fn holds(&self, t: usize, units: i64) -> bool {
        (self.first_track..=self.last_track).contains(&t) && (self.start_units..self.end_units).contains(&units)
    }
}

/// `steps_per_beat` as a file can hold it.
fn beat_steps(steps_per_beat: i32) -> i64 {
    i64::from(steps_per_beat.clamp(1, MAX_LOADED_STEPS_PER_BEAT))
}

/// Where the (absolute) step `step` starts, in units, at `steps_per_beat`:
/// on a whole unit, the first one not before it.
#[must_use]
pub fn step_start(step: i64, steps_per_beat: i32) -> i64 {
    -(-step * BEAT_UNITS).div_euclid(beat_steps(steps_per_beat))
}

/// The (absolute) step `units` is in, at `steps_per_beat`.
#[must_use]
pub fn step_at(units: i64, steps_per_beat: i32) -> i64 {
    (units * beat_steps(steps_per_beat)).div_euclid(BEAT_UNITS)
}

/// The (absolute) step that starts nearest to `units` (half a step rounds up).
#[must_use]
pub fn nearest_step(units: i64, steps_per_beat: i32) -> i64 {
    (2 * units * beat_steps(steps_per_beat) + BEAT_UNITS).div_euclid(2 * BEAT_UNITS)
}

/// Where step `step` of beat `beat` starts, in units, at `steps_per_beat`.
#[must_use]
pub fn step_start_units(beat: i32, step: i32, steps_per_beat: i32) -> i64 {
    i64::from(beat) * BEAT_UNITS + step_start(i64::from(step), steps_per_beat)
}

/// Where `note` starts, in units, at `steps_per_beat`.
#[must_use]
pub fn note_units(note: &Note, steps_per_beat: i32) -> i64 {
    step_start_units(note.beat, note.step, steps_per_beat)
}

/// The notes of a zone, row by row, each with its start from the zone's.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub rows: Vec<Vec<(i64, Note)>>,
    pub length_units: i64,
}

impl Block {
    /// The notes of `pattern` inside `zone`; a row for each of its tracks.
    #[must_use]
    pub fn copy(pattern: &Pattern, zone: &Zone) -> Self {
        let rows = (zone.first_track..=zone.last_track)
            .map(|t| {
                let Some(track) = pattern.tracks.get(t) else { return Vec::new() };
                track
                    .notes
                    .iter()
                    .filter_map(|n| {
                        let units = note_units(n, track.steps_per_beat());
                        zone.holds(t, units).then(|| (units - zone.start_units, n.clone()))
                    })
                    .collect()
            })
            .collect();
        Self { rows, length_units: zone.end_units - zone.start_units }
    }

    /// Notes in the block.
    #[must_use]
    pub fn note_count(&self) -> usize {
        self.rows.iter().map(Vec::len).sum()
    }
}

/// What a paste did: notes placed, and notes left out because their row or
/// their time fell past the pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pasted<Z = Zone> {
    pub placed: usize,
    pub dropped: usize,
    /// The zone the block now covers (what found a place for it).
    pub zone: Option<Z>,
}

impl<Z> Default for Pasted<Z> {
    fn default() -> Self {
        Self { placed: 0, dropped: 0, zone: None }
    }
}

/// Remove the notes of `pattern` inside `zone`; how many.
pub fn delete_zone(pattern: &mut Pattern, zone: &Zone) -> usize {
    let mut removed = 0;
    for (t, track) in pattern.tracks.iter_mut().enumerate() {
        let steps_per_beat = track.steps_per_beat();
        let count = track.notes.len();
        track.notes.retain(|n| !zone.holds(t, note_units(n, steps_per_beat)));
        removed += count - track.notes.len();
    }
    removed
}

/// Paste `block` with its first row on track `at.track` and its start at
/// the start of step `at`: row `r` goes to track `at.track + r`, replacing
/// what that track had under the block. A note between two steps of its new
/// track goes to the nearest one; one that lands where a note of its pitch
/// already is, is dropped.
pub fn paste_block(pattern: &mut Pattern, at: StepAt, block: &Block) -> Pasted {
    let Some(anchor) = pattern.tracks.get(at.track) else {
        return Pasted { dropped: block.note_count(), ..Pasted::default() };
    };
    let start = step_start_units(at.beat, at.step, anchor.steps_per_beat());
    paste_at(pattern, at.track, start, block)
}

/// Move the notes of `zone` by `units` in time and `rows` tracks down,
/// replacing what they land on; the zone at its new place.
pub fn move_zone(pattern: &mut Pattern, zone: &Zone, (units, rows): (i64, isize)) -> Pasted {
    let block = Block::copy(pattern, zone);
    delete_zone(pattern, zone);
    let moved = zone.shifted(units, rows);
    paste_at(pattern, moved.first_track, moved.start_units, &block)
}

/// Move note `n` of track `from` to the step `to`; its index there. Nothing
/// moved, the message that says why, when a note of its pitch is there or the
/// step is past the track's end.
pub fn move_note(pattern: &mut Pattern, (from, n): (usize, usize), to: StepAt) -> Result<usize, String> {
    let note = pattern.tracks.get(from).and_then(|track| track.notes.get(n)).ok_or("no such note")?;
    let target = pattern.tracks.get(to.track).ok_or("no such track")?;
    let units = step_start_units(to.beat, to.step, target.steps_per_beat());
    let placed = place_note(note, units, target.steps_per_beat(), target.beat_count())
        .ok_or_else(|| format!("the track {} ends before that step", target.name))?;
    let is_taken =
        target.notes.iter().enumerate().any(|(i, other)| (to.track, i) != (from, n) && is_same_place(other, &placed));
    if is_taken {
        return Err("a note of that pitch is there already".into());
    }
    if to.track == from {
        pattern.tracks[from].notes[n] = placed;
        return Ok(n);
    }
    pattern.tracks[from].notes.remove(n);
    let notes = &mut pattern.tracks[to.track].notes;
    notes.push(placed);
    Ok(notes.len() - 1)
}

/// Paste `block` with its first row on track `first` and its start at `start`.
fn paste_at(pattern: &mut Pattern, first: usize, start: i64, block: &Block) -> Pasted {
    let end = start + block.length_units;
    let mut pasted = Pasted::default();
    let mut last_track = None;
    for (r, row) in block.rows.iter().enumerate() {
        let Some(track) = pattern.tracks.get_mut(first + r) else {
            pasted.dropped += row.len();
            continue;
        };
        last_track = Some(first + r);
        let steps_per_beat = track.steps_per_beat();
        track.notes.retain(|n| !(start..end).contains(&note_units(n, steps_per_beat)));
        for (offset, note) in row {
            let Some(placed) = place_free(note, start + offset, track) else {
                pasted.dropped += 1;
                continue;
            };
            track.notes.push(placed);
            pasted.placed += 1;
        }
    }
    pasted.zone =
        last_track.map(|last_track| Zone { first_track: first, last_track, start_units: start, end_units: end });
    pasted
}

/// `note` placed on `track` by [`place_note`], unless a note of its pitch
/// is on that step already (two notes of the block that land on one step:
/// the first stays).
pub(crate) fn place_free(note: &Note, units: i64, track: &Track) -> Option<Note> {
    let placed = place_note(note, units, track.steps_per_beat(), track.beat_count())?;
    (!track.notes.iter().any(|other| is_same_place(other, &placed))).then_some(placed)
}

/// Whether two notes are on the same step at the same pitch.
fn is_same_place(a: &Note, b: &Note) -> bool {
    (a.beat, a.step, a.pitch) == (b.beat, b.step, b.pitch)
}

/// `note` moved to the step of a track (`steps_per_beat`, `beat_count`)
/// nearest to `units` (half a step rounds up); `None` past the track's end.
pub(crate) fn place_note(note: &Note, units: i64, steps_per_beat: i32, beat_count: i32) -> Option<Note> {
    let step = nearest_step(units, steps_per_beat);
    if !(0..i64::from(beat_count) * beat_steps(steps_per_beat)).contains(&step) {
        return None;
    }
    let (beat, beat_step) = step_to_beat(step, steps_per_beat);
    let (beat, beat_step) = (i32::try_from(beat).ok()?, i32::try_from(beat_step).ok()?);
    let percent = ordrumbox_core::steps::step_percent(beat_step, steps_per_beat);
    Some(Note { beat, step: beat_step, step_percent: Some(percent), ..note.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two tracks of 4 beats: KICK at 4 steps a beat, HAT at 3.
    fn pattern() -> Pattern {
        let mut pattern = Pattern::default();
        let mut kick = Track::new("KICK", 4, 4);
        let mut hat = Track::new("HAT", 4, 3);
        for (beat, step) in [(0, 0), (0, 2), (1, 0), (2, 3)] {
            kick.notes.push(Note { beat, step, ..Note::default() });
        }
        for (beat, step) in [(0, 1), (1, 2), (3, 0)] {
            hat.notes.push(Note { beat, step, pitch: 2.0, ..Note::default() });
        }
        pattern.tracks = vec![kick, hat];
        pattern
    }

    fn places(track: &Track) -> Vec<(i32, i32)> {
        let mut places: Vec<_> = track.notes.iter().map(|n| (n.beat, n.step)).collect();
        places.sort_unstable();
        places
    }

    fn at(track: usize, beat: i32, step: i32) -> StepAt {
        StepAt { track, beat, step }
    }

    #[test]
    fn a_zone_spans_its_two_corners_whichever_they_are() {
        let p = pattern();
        let zone = Zone::between(&p, at(1, 1, 2), at(0, 0, 1)).unwrap();
        assert_eq!(zone, Zone { first_track: 0, last_track: 1, start_units: 210, end_units: 2 * BEAT_UNITS });
        assert_eq!(Zone::between(&p, at(0, 0, 0), at(2, 0, 0)), None, "no third track");
    }

    #[test]
    fn the_whole_pattern_is_every_track_and_every_beat() {
        let p = pattern();
        let last = |t: usize| at(t, p.beat_count() - 1, p.tracks[t].steps_per_beat() - 1);
        let corners = [Zone::between(&p, StepAt::FIRST, last(0)), Zone::between(&p, StepAt::FIRST, last(1))];
        let whole = Zone::whole(&p).unwrap();
        assert_eq!(whole, Zone { first_track: 0, last_track: 1, start_units: 0, end_units: 4 * BEAT_UNITS });
        assert!(corners.iter().flatten().all(|z| z.end_units == whole.end_units), "each track ends there");
        assert_eq!(Zone::whole(&Pattern::default()), None, "no track");
    }

    #[test]
    fn a_zone_dragged_goes_by_whole_steps_and_stays_in_the_pattern() {
        let p = pattern();
        let zone = Zone::between(&p, at(0, 1, 0), at(0, 1, 3)).unwrap();
        assert_eq!(zone.shift_within(&p, at(0, 1, 1), 0.3, 1), (210, 1), "the nearest step of KICK");
        assert_eq!(zone.shift_within(&p, at(1, 1, 0), 0.3, 0), (280, 0), "of HAT");
        assert_eq!(zone.shift_within(&p, at(0, 1, 0), 9.0, 5), (2 * BEAT_UNITS, 1), "no further than the end");
        assert_eq!(zone.shift_within(&p, at(0, 1, 0), -9.0, -5), (-BEAT_UNITS, 0), "nor the start");
    }

    #[test]
    fn an_edge_of_a_zone_moves_alone_and_leaves_a_step_and_a_row() {
        let p = pattern();
        let zone = Zone::between(&p, at(0, 1, 0), at(1, 1, 2)).unwrap();
        let (start, end) = (zone.start_units, zone.end_units);
        let spans = |edge, units| {
            let zone = zone.with_edge(&p, edge, units, 0);
            (zone.start_units, zone.end_units)
        };
        assert_eq!(spans(ZoneEdge::Start, 215), (210, end));
        assert_eq!(spans(ZoneEdge::Start, 9 * BEAT_UNITS), (end - 210, end), "one step left");
        assert_eq!(spans(ZoneEdge::Start, -5), (0, end));
        assert_eq!(spans(ZoneEdge::End, 2 * BEAT_UNITS), (start, end + 210));
        assert_eq!(spans(ZoneEdge::End, 0), (start, start + 210), "one step left");
        let rows = |edge, row| {
            let zone = zone.with_edge(&p, edge, 0, row);
            (zone.first_track, zone.last_track)
        };
        assert_eq!((rows(ZoneEdge::Top, 1), rows(ZoneEdge::Bottom, 0)), ((1, 1), (0, 0)));
        assert_eq!((rows(ZoneEdge::Top, 5), rows(ZoneEdge::Bottom, 1)), ((1, 1), (0, 1)));
    }

    #[test]
    fn copy_keeps_each_row_and_the_offsets_in_time() {
        let p = pattern();
        // Beats 1 and 2 of both tracks.
        let zone = Zone::between(&p, at(0, 0, 0), at(1, 1, 2)).unwrap();
        let block = Block::copy(&p, &zone);
        let offsets: Vec<Vec<i64>> = block.rows.iter().map(|r| r.iter().map(|(o, _)| *o).collect()).collect();
        assert_eq!(offsets, [vec![0, 420, 840], vec![280, 840 + 560]]);
        assert_eq!(block.length_units, 2 * BEAT_UNITS);
        assert_eq!(block.note_count(), 5);
    }

    #[test]
    fn delete_removes_only_what_is_inside() {
        let mut p = pattern();
        let zone = Zone::between(&p, at(0, 0, 2), at(0, 1, 0)).unwrap();
        assert_eq!(delete_zone(&mut p, &zone), 2);
        assert_eq!(places(&p.tracks[0]), [(0, 0), (2, 3)]);
        assert_eq!(p.tracks[1].notes.len(), 3, "the other row is untouched");
    }

    #[test]
    fn paste_goes_row_by_row_and_replaces_what_was_under_it() {
        let mut p = pattern();
        let zone = Zone::between(&p, at(0, 0, 0), at(1, 0, 2)).unwrap();
        let block = Block::copy(&p, &zone);
        let pasted = paste_block(&mut p, at(0, 2, 0), &block);
        assert_eq!((pasted.placed, pasted.dropped), (3, 0));
        // KICK: its beat 3 (2.3 included) replaced by beat 1.
        assert_eq!(places(&p.tracks[0]), [(0, 0), (0, 2), (1, 0), (2, 0), (2, 2)]);
        // HAT: beat 3 had nothing; beat 1's note (0, 1) lands at (2, 1).
        assert_eq!(places(&p.tracks[1]), [(0, 1), (1, 2), (2, 1), (3, 0)]);
        assert!(p.tracks[1].notes.iter().all(|n| n.pitch == 2.0), "the notes keep their values");
        assert_eq!(pasted.zone, Some(Zone { first_track: 0, last_track: 1, start_units: 1680, end_units: 2520 }));
    }

    #[test]
    fn paste_drops_what_falls_past_the_tracks_or_their_end() {
        let mut p = pattern();
        let zone = Zone::between(&p, at(0, 0, 0), at(1, 1, 2)).unwrap();
        let block = Block::copy(&p, &zone);
        // From HAT's beat 4: the KICK row lands on HAT, the HAT row on no track.
        let pasted = paste_block(&mut p, at(1, 3, 0), &block);
        assert_eq!(pasted.placed, 2, "the KICK notes of beat 1 fit in beat 4, not the one of beat 2");
        assert_eq!(pasted.dropped, 1 + 2);
        assert_eq!(pasted.zone.map(|z| (z.first_track, z.last_track)), Some((1, 1)));
    }

    #[test]
    fn two_notes_that_land_on_one_step_paste_as_one() {
        let mut p = pattern();
        // KICK's steps 2 and 3 of beat 1 (420 and 630 units) both round to HAT's step 2 (560).
        p.tracks[0].notes =
            vec![Note { beat: 0, step: 2, ..Note::default() }, Note { beat: 0, step: 3, ..Note::default() }];
        let zone = Zone::between(&p, at(0, 0, 0), at(0, 0, 3)).unwrap();
        let block = Block::copy(&p, &zone);
        let pasted = paste_block(&mut p, at(1, 0, 0), &block);
        assert_eq!((pasted.placed, pasted.dropped), (1, 1));
        assert_eq!(places(&p.tracks[1]), [(0, 2), (1, 2), (3, 0)], "one note on step 2, not two");
    }

    #[test]
    fn a_note_between_two_steps_goes_to_the_nearest() {
        let mut p = pattern();
        // HAT's (0, 1) is at 280 units: on KICK (210 a step), nearer to step 1 than to step 2.
        let zone = Zone::between(&p, at(1, 0, 1), at(1, 0, 1)).unwrap();
        let block = Block::copy(&p, &zone);
        p.tracks[0].notes.clear();
        let pasted = paste_block(&mut p, at(0, 1, 0), &block);
        assert_eq!(pasted.placed, 1);
        assert_eq!(places(&p.tracks[0]), [(1, 0)], "its offset from the zone's start is 0");
        let zone = Zone::between(&p, at(1, 0, 0), at(1, 0, 2)).unwrap();
        let block = Block::copy(&p, &zone);
        p.tracks[0].notes.clear();
        paste_block(&mut p, at(0, 1, 0), &block);
        assert_eq!(places(&p.tracks[0]), [(1, 1)], "280 units: step 1 (210) rather than step 2 (420)");
    }

    /// A file may hold up to 96 steps a beat; an edit sets 8 at most.
    #[test]
    fn a_note_of_a_fine_grid_moves_to_the_step_it_is_dropped_on() {
        for steps_per_beat in [9, 11, 12, 64, 96] {
            let mut p = Pattern {
                tracks: vec![Track { beat_count: 4, steps_per_beat, ..Track::default() }],
                ..Pattern::default()
            };
            p.tracks[0].notes.push(Note::default());
            for step in 0..steps_per_beat {
                assert_eq!(move_note(&mut p, (0, 0), at(0, 1, step)), Ok(0));
                assert_eq!(places(&p.tracks[0]), [(1, step)], "{steps_per_beat} steps a beat");
            }
        }
    }

    #[test]
    fn a_block_of_a_fine_grid_is_pasted_on_the_same_steps() {
        let mut p = Pattern {
            tracks: vec![Track { beat_count: 4, steps_per_beat: 12, ..Track::default() }],
            ..Pattern::default()
        };
        p.tracks[0].notes.extend((8..12).map(|step| Note { step, ..Note::default() }));
        let zone = Zone::between(&p, at(0, 0, 8), at(0, 0, 11)).unwrap();
        let block = Block::copy(&p, &zone);
        assert_eq!(block.note_count(), 4);
        assert_eq!(paste_block(&mut p, at(0, 2, 8), &block).placed, 4);
        assert_eq!(places(&p.tracks[0])[4..], [(2, 8), (2, 9), (2, 10), (2, 11)]);
    }

    #[test]
    fn a_block_copied_from_the_middle_covers_its_own_length_where_it_lands() {
        let mut p = pattern();
        let zone = Zone::between(&p, at(0, 1, 0), at(0, 1, 3)).unwrap();
        let block = Block::copy(&p, &zone);
        let pasted = paste_block(&mut p, at(0, 3, 0), &block);
        let landed = Zone { first_track: 0, last_track: 0, start_units: 3 * BEAT_UNITS, end_units: 4 * BEAT_UNITS };
        assert_eq!(pasted, Pasted { placed: 1, dropped: 0, zone: Some(landed) });
    }

    #[test]
    fn a_block_pasted_on_no_track_drops_every_note() {
        let mut p = pattern();
        let block = Block::copy(&p, &Zone::whole(&p).unwrap());
        assert_eq!(paste_block(&mut p, at(2, 0, 0), &block), Pasted { placed: 0, dropped: 7, zone: None });
    }
}
