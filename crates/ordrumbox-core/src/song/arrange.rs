//! A song arranged by whole measures: empty ones inserted, some deleted or
//! repeated after themselves, two runs of them swapped, its clips and its
//! automation lanes moving together; a clip split in two; and the energy of
//! some measures changed.

use std::ops::Range;

use super::{Song, SongClip};
use crate::automation::STEPS_PER_MEASURE;

/// `clip` cut at `measure`: what ends there and what starts there, when
/// `measure` is inside it. The second part goes on where the pattern was.
fn cut(clip: &SongClip, measure: u32) -> Option<(SongClip, SongClip)> {
    if !clip.is_split_at(measure) {
        return None;
    }
    let at = f64::from(measure);
    let head = SongClip { length_measures: at - f64::from(clip.start_measure), ..clip.clone() };
    let tail = SongClip {
        start_measure: measure,
        length_measures: clip.end_measure() - at,
        offset_measures: offset_at(clip, at),
        ..clip.clone()
    };
    Some((head, tail))
}

/// Where in its pattern `clip` is at measure `at` of the song.
fn offset_at(clip: &SongClip, at: f64) -> f64 {
    clip.offset_measures + (at - f64::from(clip.start_measure))
}

impl Song {
    /// Clip `index` made two, the second starting at `measure`; whether
    /// `measure` is inside it.
    pub fn split_clip(&mut self, index: usize, measure: u32) -> bool {
        let Some((head, tail)) = self.clips.get(index).and_then(|clip| cut(clip, measure)) else { return false };
        self.clips[index] = head;
        self.clips.insert(index + 1, tail);
        true
    }

    /// `count` empty measures from measure `at`: the clips and the points of
    /// the lanes from there on move after them, a clip across `at` is cut
    /// there, and a lane holds in them what it set just before.
    pub fn insert_measures(&mut self, at: u32, count: u32) {
        let mut clips = Vec::with_capacity(self.clips.len());
        for clip in self.clips.drain(..) {
            match cut(&clip, at) {
                Some((head, tail)) => clips.extend([head, shifted(&tail, count)]),
                None if clip.start_measure >= at => clips.push(shifted(&clip, count)),
                None => clips.push(clip),
            }
        }
        self.clips = clips;
        for lane in &mut self.automations {
            lane.insert_steps(steps_of_measures(at), steps_of_measures(count));
        }
    }

    /// Measures `first..end` taken out, with what the clips and the lanes had
    /// in them: what follows moves back onto `first`. A clip that ran across
    /// them keeps its parts before and after, two clips, the second going on
    /// where the pattern was at `end`.
    pub fn delete_measures(&mut self, first: u32, end: u32) {
        if end <= first {
            return;
        }
        let (from, to) = (f64::from(first), f64::from(end));
        let mut clips = Vec::with_capacity(self.clips.len());
        for clip in self.clips.drain(..) {
            if clip.start_measure >= end {
                clips.push(SongClip { start_measure: clip.start_measure - (end - first), ..clip });
                continue;
            }
            let (start, stop) = (f64::from(clip.start_measure), clip.end_measure());
            if start < from {
                clips.push(SongClip { length_measures: stop.min(from) - start, ..clip.clone() });
            }
            if stop > to {
                let offset_measures = offset_at(&clip, to);
                clips.push(SongClip { start_measure: first, length_measures: stop - to, offset_measures, ..clip });
            }
        }
        self.clips = clips;
        for lane in &mut self.automations {
            lane.remove_steps(steps_of_measures(first), steps_of_measures(end));
        }
    }

    /// Measures `first..end` repeated right after themselves: the parts of
    /// the clips in them and what the lanes set there, what follows moved on.
    pub fn repeat_measures(&mut self, first: u32, end: u32) {
        if end <= first {
            return;
        }
        let count = end - first;
        let copies: Vec<SongClip> = self
            .clips
            .iter()
            .filter_map(|clip| {
                let clip = cut(clip, first).map_or_else(|| clip.clone(), |(_, tail)| tail);
                let clip = cut(&clip, end).map_or(clip, |(head, _)| head);
                (clip.start_measure >= first && clip.start_measure < end).then(|| shifted(&clip, count))
            })
            .collect();
        let lanes = self.automations.clone();
        self.insert_measures(end, count);
        self.clips.extend(copies);
        for (lane, before) in self.automations.iter_mut().zip(&lanes) {
            lane.copy_steps(before, steps_of_measures(first), steps_of_measures(end), steps_of_measures(end));
        }
    }

    /// Measures `first` and `second`, which come after them, in each other's
    /// place, with what the clips and the lanes have in them; those between
    /// stay between. A clip across an edge is cut there.
    pub(super) fn swap_measures(&mut self, first: Range<u32>, second: Range<u32>) {
        let second_length = second.end - second.start;
        let moved = |measure: u32| {
            if first.contains(&measure) {
                measure + (second.end - first.end)
            } else if second.contains(&measure) {
                measure - (second.start - first.start)
            } else if (first.end..second.start).contains(&measure) {
                measure - first.end + first.start + second_length
            } else {
                measure
            }
        };
        let edges = [first.start, first.end, second.start, second.end];
        let swapped = |clip: &SongClip| {
            rejoined(
                pieces(clip, &edges)
                    .into_iter()
                    .map(|piece| SongClip { start_measure: moved(piece.start_measure), ..piece }),
            )
        };
        self.clips = self.clips.iter().flat_map(swapped).collect();
        let steps = |measures: &Range<u32>| steps_of_measures(measures.start)..steps_of_measures(measures.end);
        for lane in &mut self.automations {
            lane.swap_steps(steps(&first), steps(&second));
        }
    }

    /// The clips in `measures` at the energy `change` makes of theirs, those
    /// it changes cut at the edges; whether it changed one.
    pub(super) fn change_energy(&mut self, measures: &Range<u32>, change: impl Fn(f64) -> f64) -> bool {
        let is_inside = |clip: &SongClip| measures.contains(&clip.start_measure);
        let mut has_changed = false;
        let mut clips = Vec::with_capacity(self.clips.len());
        for clip in self.clips.drain(..) {
            let energy = change(clip.energy);
            let mut parts = pieces(&clip, &[measures.start, measures.end]);
            if energy == clip.energy || !parts.iter().any(is_inside) {
                clips.push(clip);
                continue;
            }
            has_changed = true;
            parts.iter_mut().filter(|part| is_inside(part)).for_each(|part| part.energy = energy);
            clips.extend(parts);
        }
        self.clips = clips;
        has_changed
    }
}

/// `clip` in the pieces that a cut at each of `measures` (rising) makes.
fn pieces(clip: &SongClip, measures: &[u32]) -> Vec<SongClip> {
    let mut pieces = Vec::new();
    let mut rest = clip.clone();
    for &measure in measures {
        if let Some((head, tail)) = cut(&rest, measure) {
            pieces.push(head);
            rest = tail;
        }
    }
    pieces.push(rest);
    pieces
}

/// The pieces of one clip, each going on with the one before made one again.
fn rejoined(pieces: impl IntoIterator<Item = SongClip>) -> Vec<SongClip> {
    let mut clips: Vec<SongClip> = Vec::new();
    for piece in pieces {
        let start = f64::from(piece.start_measure);
        match clips.last_mut() {
            Some(last) if last.end_measure() == start && offset_at(last, start) == piece.offset_measures => {
                last.length_measures += piece.length_measures;
            }
            _ => clips.push(piece),
        }
    }
    clips
}

/// `clip` moved `count` measures on.
fn shifted(clip: &SongClip, count: u32) -> SongClip {
    SongClip { start_measure: clip.start_measure.saturating_add(count), ..clip.clone() }
}

/// The automation steps `measures` measures make.
fn steps_of_measures(measures: u32) -> u32 {
    measures.saturating_mul(STEPS_PER_MEASURE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automation::{AutomationLane, AutomationStroke, AutomationTarget};
    use crate::json;

    /// A song of clips `(start, length)` of pattern `a`.
    fn song(clips: &[(u32, f64)]) -> Song {
        let mut song =
            Song::from_json(&json::parse("{}").unwrap(), &Default::default(), "s", &mut Vec::new()).unwrap().0;
        song.clips = clips
            .iter()
            .map(|&(start_measure, length_measures)| SongClip {
                pattern_id: "a".into(),
                start_measure,
                length_measures,
                offset_measures: 0.0,
                energy: 0.0,
            })
            .collect();
        song
    }

    fn spans(song: &Song) -> Vec<(u32, f64)> {
        song.clips.iter().map(|c| (c.start_measure, c.length_measures)).collect()
    }

    fn with_lane(mut song: Song, zones: &[(u32, u32, f64)]) -> Song {
        let mut lane = AutomationLane::new("KICK", AutomationTarget::Mute);
        for &(from, to, value) in zones {
            lane.paint(from, to, AutomationStroke::Fill(Some(value)));
        }
        song.automations.push(lane);
        song
    }

    fn values(song: &Song, steps: &[u32]) -> Vec<Option<f64>> {
        steps.iter().map(|&s| song.automations[0].value_at(s)).collect()
    }

    #[test]
    fn a_clip_splits_only_inside_itself() {
        let mut s = song(&[(1, 2.75)]);
        assert!(!s.split_clip(0, 1) && !s.split_clip(0, 4) && !s.split_clip(1, 2));
        assert!(s.split_clip(0, 3));
        assert_eq!(spans(&s), [(1, 2.0), (3, 0.75)]);
    }

    #[test]
    fn inserted_measures_move_the_clips_and_the_lanes() {
        let mut s = with_lane(song(&[(0, 1.0), (1, 3.0), (4, 1.0)]), &[(16, 31, 1.0)]);
        s.insert_measures(2, 2);
        assert_eq!(spans(&s), [(0, 1.0), (1, 1.0), (4, 2.0), (6, 1.0)]);
        // The lane holds through them what it set before, and ends as much later.
        assert_eq!(values(&s, &[15, 16, 40, 63, 64]), [None, Some(1.0), Some(1.0), Some(1.0), None]);
    }

    #[test]
    fn deleted_measures_take_what_was_in_them() {
        let mut s = with_lane(song(&[(0, 4.0), (1, 1.0), (1, 2.0), (3, 1.0)]), &[(0, 15, 0.0), (16, 31, 1.0)]);
        s.delete_measures(1, 2);
        assert_eq!(spans(&s), [(0, 1.0), (1, 2.0), (1, 1.0), (2, 1.0)]);
        assert_eq!(values(&s, &[0, 15, 16]), [Some(0.0), Some(0.0), None]);
        s.delete_measures(1, 1);
        assert_eq!(s.clips.len(), 4);
    }

    /// The clips of `song` as `(start, length, offset)`.
    fn phases(song: &Song) -> Vec<(u32, f64, f64)> {
        song.clips.iter().map(|c| (c.start_measure, c.length_measures, c.offset_measures)).collect()
    }

    #[test]
    fn an_edit_keeps_the_place_of_each_measure_in_its_pattern() {
        // A clip of 8 measures: each measure plays its pattern from `offset` on.
        let mut s = song(&[(0, 8.0)]);
        s.delete_measures(1, 2);
        assert_eq!(phases(&s), [(0, 1.0, 0.0), (1, 6.0, 2.0)], "measure 1, once 2, as it was");
        let mut s = song(&[(0, 8.0)]);
        s.insert_measures(3, 2);
        assert_eq!(phases(&s), [(0, 3.0, 0.0), (5, 5.0, 3.0)]);
        let mut s = song(&[(0, 8.0)]);
        s.repeat_measures(1, 2);
        assert_eq!(phases(&s), [(0, 2.0, 0.0), (3, 6.0, 2.0), (2, 1.0, 1.0)], "the copy of measure 1 plays it");
        assert!(s.split_clip(1, 5));
        assert_eq!(phases(&s)[1..3], [(3, 2.0, 2.0), (5, 4.0, 4.0)], "an offset adds up");
    }

    #[test]
    fn repeated_measures_carry_their_clips_and_automation() {
        let mut s = with_lane(song(&[(0, 1.0), (1, 2.0), (4, 1.0)]), &[(16, 19, 1.0), (32, 35, 0.0)]);
        s.repeat_measures(1, 2);
        assert_eq!(spans(&s), [(0, 1.0), (1, 1.0), (3, 1.0), (5, 1.0), (2, 1.0)]);
        // Measure 1 again in measure 2, what was in measure 2 now in measure 3.
        assert_eq!(values(&s, &[16, 20, 32, 36, 48, 52]), [Some(1.0), None, Some(1.0), None, Some(0.0), None]);
    }

    #[test]
    fn measures_swapped_leave_those_between_them_between() {
        let mut s = song(&[(0, 1.0), (1, 2.0), (3, 1.0), (4, 3.0), (7, 1.0)]);
        s.swap_measures(1..3, 4..7);
        assert_eq!(spans(&s), [(0, 1.0), (5, 2.0), (4, 1.0), (1, 3.0), (7, 1.0)]);
    }
}
