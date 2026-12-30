//! "Shake it up": three rearrangements of a song to try out. Two of its
//! parts swapped, a break before a part, and a finish that climbs. The
//! patterns are left as they are: only the clips, their energy and the
//! automation lanes change.

use std::collections::BTreeSet;
use std::ops::Range;

use super::Song;
use super::energy::ENERGY_MAX;
use crate::Rng;

/// The measures of a break: at the end of a short part, and of a long one.
const BREAK_MEASURES: [u32; 2] = [1, 2];
/// The measures from which a part is long.
const LONG_PART: u32 = 8;
/// The measures of a phrase: where a break goes in a song of a single part.
const PHRASE: u32 = 4;
/// The most measures a finish climbs over, half of the song at most.
const FINISH_MEASURES: u32 = 8;
/// The steps a finish climbs in.
const FINISH_STEPS: u32 = 4;

/// Measures of a song that play the same patterns from end to end.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Part {
    measures: Range<u32>,
    /// The ids of the patterns heard in it; none in a silence.
    pattern_ids: BTreeSet<String>,
}

impl Part {
    fn is_silent(&self) -> bool {
        self.pattern_ids.is_empty()
    }
}

impl Song {
    /// The parts of the song, one after the other to its last clip: a new
    /// one starts where the patterns heard change (a silent row counts for
    /// nothing, a clip repeated after itself goes on with its part).
    fn parts(&self) -> Vec<Part> {
        let heard: Vec<_> = self.heard_clips().map(|(_, clip)| clip).collect();
        let ends = |clip: &super::SongClip| [clip.start_measure, super::whole_measures(clip.end_measure())];
        let edges: BTreeSet<u32> = heard.iter().copied().flat_map(ends).chain([0]).collect();
        let edges: Vec<u32> = edges.into_iter().collect();
        let mut parts: Vec<Part> = Vec::new();
        for pair in edges.windows(2) {
            let &[start, end] = pair else { continue };
            let is_heard = |clip: &&&super::SongClip| {
                let [from, to] = ends(clip);
                from < end && to > start
            };
            let pattern_ids = heard.iter().filter(is_heard).map(|clip| clip.pattern_id.clone()).collect();
            match parts.last_mut() {
                Some(last) if last.pattern_ids == pattern_ids => last.measures.end = end,
                _ => parts.push(Part { measures: start..end, pattern_ids }),
            }
        }
        parts
    }

    /// Two parts that play different patterns, drawn from `rng`, in each
    /// other's place with their automation; the measures they were at. The
    /// first and the last part stay when others can swap. `None`: no two
    /// different parts.
    pub fn swap_parts(&mut self, rng: &mut Rng) -> Option<[Range<u32>; 2]> {
        let parts = self.parts();
        let inner = parts.get(1..parts.len().saturating_sub(1)).unwrap_or_default();
        let mut pairs = different_pairs(inner);
        if pairs.is_empty() {
            pairs = different_pairs(&parts);
        }
        let [first, second] = rng.pick(&pairs)?.clone();
        self.swap_measures(first.clone(), second.clone());
        Some([first, second])
    }

    /// The end of a part, drawn from `rng`, played as calm as can be: a
    /// break before the next one, or before a phrase when no part is left
    /// without. The measures of the break; `None` when there is no room for one.
    pub fn surprise_break(&mut self, rng: &mut Rng) -> Option<Range<u32>> {
        let parts = self.parts();
        let before_a_part = parts.windows(2).filter(|pair| !pair[1].is_silent()).map(|pair| pair[0].clone());
        let mut breaks = self.breaks_at_the_end_of(before_a_part);
        if breaks.is_empty() {
            breaks = self.breaks_at_the_end_of(parts.iter().flat_map(phrases_before_another));
        }
        let measures = rng.pick(&breaks)?.clone();
        self.change_energy(&measures, |_| -ENERGY_MAX);
        Some(measures)
    }

    /// The breaks the ends of `parts` have room for: not a silence, longer
    /// than its break, and not calm already.
    fn breaks_at_the_end_of(&self, parts: impl Iterator<Item = Part>) -> Vec<Range<u32>> {
        let [short, long] = BREAK_MEASURES;
        parts
            .filter(|part| !part.is_silent())
            .filter_map(|Part { measures, .. }| {
                let length = if measures.len() < LONG_PART as usize { short } else { long };
                let start = measures.end.saturating_sub(length);
                (start > measures.start).then_some(start..measures.end)
            })
            .filter(|measures| !self.is_calm(measures))
            .collect()
    }

    /// Whether every clip in `measures` is as calm as can be.
    fn is_calm(&self, measures: &Range<u32>) -> bool {
        let mut clips = self
            .clips
            .iter()
            .filter(|clip| clip.start_measure < measures.end && clip.end_measure() > f64::from(measures.start));
        clips.all(|clip| clip.energy <= -ENERGY_MAX)
    }

    /// The last measures climbing step by step to the most intense; a clip
    /// already more intense than its step stays. The measures that climb;
    /// `None` when that changes nothing.
    pub fn build_finish(&mut self) -> Option<Range<u32>> {
        let end = super::whole_measures(self.content_measures());
        let start = end - end.div_ceil(2).min(FINISH_MEASURES);
        let step = (end - start).div_ceil(FINISH_STEPS).max(1);
        let step_count = (end - start).div_ceil(step);
        let mut has_changed = false;
        for i in 0..step_count {
            let from = start + i * step;
            let energy = ENERGY_MAX * f64::from(i + 1) / f64::from(step_count);
            has_changed |= self.change_energy(&(from..(from + step).min(end)), |written| written.max(energy));
        }
        has_changed.then_some(start..end)
    }
}

/// The pairs of `parts`, in their order, that play different patterns.
fn different_pairs(parts: &[Part]) -> Vec<[Range<u32>; 2]> {
    let heard: Vec<&Part> = parts.iter().filter(|part| !part.is_silent()).collect();
    let mut pairs = Vec::new();
    for (i, first) in heard.iter().enumerate() {
        let others = heard[i + 1..].iter().filter(|second| second.pattern_ids != first.pattern_ids);
        pairs.extend(others.map(|second| [first.measures.clone(), second.measures.clone()]));
    }
    pairs
}

/// The phrases of `part` that another phrase of it follows.
fn phrases_before_another(part: &Part) -> impl Iterator<Item = Part> {
    let Range { start, end } = part.measures;
    let starts = (start..end).step_by(PHRASE as usize).take_while(move |from| end - from > PHRASE);
    starts.map(|from| Part { measures: from..from + PHRASE, pattern_ids: part.pattern_ids.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automation::{AutomationLane, AutomationStroke, AutomationTarget, STEPS_PER_MEASURE};
    use crate::json;

    /// A song of clips (pattern, start, length).
    fn song(clips: &[(&str, u32, f64)]) -> Song {
        let clips: Vec<String> = clips
            .iter()
            .map(|(id, start, length)| {
                format!(r#"{{"patternId":"{id}","startMeasure":{start},"measureCount":{length}}}"#)
            })
            .collect();
        let known = ["i", "v", "c", "o", "pad"].map(String::from).into();
        let raw = json::parse(&format!(r#"{{"clips":[{}]}}"#, clips.join(","))).unwrap();
        Song::from_json(&raw, &known, "s", &mut Vec::new()).unwrap().0
    }

    /// Intro, verse (two clips), chorus, outro.
    fn four_parts() -> Song {
        song(&[("i", 0, 2.0), ("v", 2, 4.0), ("v", 6, 4.0), ("c", 10, 4.0), ("o", 14, 1.5)])
    }

    /// The clips of `song`, by their start, as (pattern, start, length).
    fn spans(song: &Song) -> Vec<(&str, u32, f64)> {
        let mut spans: Vec<_> =
            song.clips.iter().map(|c| (c.pattern_id.as_str(), c.start_measure, c.length_measures)).collect();
        spans.sort_by_key(|&(_, start, _)| start);
        spans
    }

    fn energies(song: &Song) -> Vec<(u32, f64, f64)> {
        let mut clips: Vec<_> = song.clips.iter().map(|c| (c.start_measure, c.length_measures, c.energy)).collect();
        clips.sort_by_key(|&(start, ..)| start);
        clips
    }

    #[test]
    fn a_part_starts_where_the_patterns_heard_change() {
        let measures = |song: &Song| song.parts().into_iter().map(|part| part.measures).collect::<Vec<_>>();
        assert_eq!(measures(&four_parts()), [0..2, 2..10, 10..14, 14..16]);
        let over = song(&[("v", 1, 4.0), ("pad", 3, 2.0)]);
        assert_eq!(measures(&over), [0..1, 1..3, 3..5], "a silence, the verse, the verse with its pad");
        let mut muted = over;
        muted.toggle_row("pad", crate::Switch::Mute);
        assert_eq!(measures(&muted), [0..1, 1..5]);
        assert!(measures(&song(&[])).is_empty());
    }

    #[test]
    fn the_inner_parts_swap_with_their_automation() {
        let mut s = four_parts();
        let mut lane = AutomationLane::new("KICK", AutomationTarget::Mute);
        lane.paint(10 * STEPS_PER_MEASURE, 11 * STEPS_PER_MEASURE - 1, AutomationStroke::Fill(Some(1.0)));
        lane.paint(14 * STEPS_PER_MEASURE, 15 * STEPS_PER_MEASURE - 1, AutomationStroke::Fill(Some(0.0)));
        s.automations.push(lane);
        let written = s.clone();
        assert_eq!(s.swap_parts(&mut Rng::new(1)), Some([2..10, 10..14]), "the only two inside");
        assert_eq!(spans(&s), [("i", 0, 2.0), ("c", 2, 4.0), ("v", 6, 4.0), ("v", 10, 4.0), ("o", 14, 1.5)]);
        let at = |s: &Song, measure: u32| s.automations[0].value_at(measure * STEPS_PER_MEASURE);
        let values = [2, 3, 10, 13, 14, 15].map(|measure| at(&s, measure));
        assert_eq!(values, [Some(1.0), None, None, None, Some(0.0), None]);
        s.swap_measures(2..6, 6..14);
        assert_eq!((spans(&s), &s.automations), (spans(&written), &written.automations), "swapped back");
    }

    #[test]
    fn a_clip_over_two_parts_follows_each() {
        let mut s = song(&[("v", 0, 2.0), ("c", 2, 2.0), ("pad", 0, 4.0)]);
        s.swap_measures(0..2, 2..4);
        assert_eq!(spans(&s), [("c", 0, 2.0), ("pad", 0, 2.0), ("v", 2, 2.0), ("pad", 2, 2.0)]);
        let offsets: Vec<f64> = s.clips.iter().map(|clip| clip.offset_measures).collect();
        assert_eq!(offsets, [0.0, 0.0, 0.0, 2.0], "each piece plays what it played");
        // Apart from the swap, a clip stays whole.
        let mut s = song(&[("pad", 0, 2.0), ("v", 2, 1.0), ("c", 3, 1.0)]);
        s.swap_measures(2..3, 3..4);
        assert_eq!(spans(&s), [("pad", 0, 2.0), ("c", 2, 1.0), ("v", 3, 1.0)]);
    }

    #[test]
    fn two_parts_swap_only_when_different() {
        assert_eq!(song(&[("v", 0, 4.0)]).swap_parts(&mut Rng::new(1)), None);
        assert_eq!(song(&[("v", 0, 1.0), ("v", 2, 1.0)]).swap_parts(&mut Rng::new(1)), None);
        assert!(song(&[("v", 0, 1.0), ("c", 1, 1.0)]).swap_parts(&mut Rng::new(1)).is_some(), "the only two");
    }

    #[test]
    fn a_break_calms_the_end_of_a_part_until_there_is_no_room() {
        let mut s = four_parts();
        let mut rng = Rng::new(3);
        let mut found: Vec<Range<u32>> = std::iter::from_fn(|| s.surprise_break(&mut rng)).take(20).collect();
        let phrase = found.split_off(3);
        found.sort_by_key(|measures| measures.start);
        assert_eq!(found, [1..2, 8..10, 13..14], "two measures at the end of the long verse");
        assert_eq!(phrase.as_slice(), std::slice::from_ref(&(5..6)), "then before a phrase of the verse");
        assert_eq!(energies(&s)[..3], [(0, 1.0, 0.0), (1, 1.0, -100.0), (2, 3.0, 0.0)]);
        assert_eq!(song(&[("v", 0, 1.0), ("c", 1, 1.0)]).surprise_break(&mut rng), None, "parts of one measure");
    }

    #[test]
    fn a_finish_climbs_to_the_most_intense_once() {
        let mut s = song(&[("v", 0, 8.0), ("c", 8, 7.75)]);
        assert_eq!(s.build_finish(), Some(8..16));
        let climb = [(0, 8.0, 0.0), (8, 2.0, 25.0), (10, 2.0, 50.0), (12, 2.0, 75.0), (14, 1.75, 100.0)];
        assert_eq!(energies(&s), climb);
        assert_eq!(s.build_finish(), None, "as big as it gets");
        let mut short = song(&[("v", 0, 1.0)]);
        assert_eq!((short.build_finish(), short.clips[0].energy), (Some(0..1), ENERGY_MAX));
        assert_eq!(song(&[]).build_finish(), None);
    }

    #[test]
    fn the_last_phrase_of_a_part_has_none_after_it() {
        let phrases = |measures: Range<u32>| {
            let part = Part { measures, pattern_ids: BTreeSet::new() };
            phrases_before_another(&part).map(|phrase| phrase.measures).collect::<Vec<_>>()
        };
        assert_eq!(phrases(2..10), std::slice::from_ref(&(2..6)));
        assert_eq!(phrases(2..11), [2..6, 6..10]);
        assert!(phrases(0..4).is_empty());
    }
}
