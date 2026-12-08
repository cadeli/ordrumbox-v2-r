//! What a swap plays: two, four or six notes of the bass or of the lead,
//! never both, traded two by two for a loop. The notes are the last of their
//! beats, where a line moves from one beat to the next; a pair never holds
//! two notes of one pitch, which would trade nothing heard.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::automation::is_silent;
use crate::drum_taxonomy::instrument_family;
use crate::{Pattern, Rng, Track};

use super::{Move, played_notes};

/// The most pairs a swap trades.
const MAX_PAIRS: u64 = 3;

/// The swaps of one loop of `pattern`, heard over `span`: one to three pairs
/// of beats of one melodic track, drawn by `rng`; none when no track has two
/// beats ending on different pitches.
pub(super) fn swap_moves(pattern: &Pattern, span: &Range<u32>, rng: &mut Rng) -> Vec<Move> {
    let lines: Vec<(usize, Vec<(u32, f64)>)> = pattern
        .tracks
        .iter()
        .enumerate()
        .filter(|&(t, track)| is_line(pattern, t, track))
        .map(|(t, track)| (t, beat_ends(pattern, track)))
        .filter(|(_, ends)| has_two_pitches(ends))
        .collect();
    let Some((t, ends)) = rng.pick(&lines) else { return Vec::new() };
    draw_pairs(ends.clone(), rng).into_iter().map(|beats| Move::swap(*t, span.clone(), beats)).collect()
}

/// Whether track `t` is a line a swap or an octave can play on: melodic,
/// heard, one note at a time.
pub(super) fn is_line(pattern: &Pattern, t: usize, track: &Track) -> bool {
    instrument_family(&track.name).is_melodic()
        && !track.notes.is_empty()
        && !is_silent(&pattern.tracks, t, &[], 0)
        && !has_chords(track)
}

/// Whether two notes of `track` start together: chords, whose notes a swap would tear apart.
fn has_chords(track: &Track) -> bool {
    let mut places: Vec<(i32, i32)> = track.notes.iter().map(|n| (n.beat, n.step)).collect();
    places.sort_unstable();
    places.windows(2).any(|pair| pair[0] == pair[1])
}

/// Each beat of the pattern where `track` plays a note, with the pitch of
/// its last one: its notes as its loop repeats them ([`played_notes`]).
fn beat_ends(pattern: &Pattern, track: &Track) -> Vec<(u32, f64)> {
    let steps_per_beat = track.steps_per_beat().unsigned_abs();
    let mut last_by_beat: BTreeMap<u32, (u32, f64)> = BTreeMap::new();
    for (step, note) in played_notes(pattern, track) {
        let last = last_by_beat.entry(step / steps_per_beat).or_insert((step, note.pitch));
        if step >= last.0 {
            *last = (step, note.pitch);
        }
    }
    last_by_beat.into_iter().map(|(beat, (_, pitch))| (beat, pitch)).collect()
}

fn has_two_pitches(ends: &[(u32, f64)]) -> bool {
    ends.iter().any(|&(_, pitch)| ends.first().is_some_and(|&(_, first)| pitch != first))
}

/// One to [`MAX_PAIRS`] pairs of the beats of `ends`, drawn by `rng`, each
/// beat in one pair at most, the two of a pair on different pitches.
fn draw_pairs(mut ends: Vec<(u32, f64)>, rng: &mut Rng) -> Vec<[u32; 2]> {
    let wanted = 1 + rng.below(MAX_PAIRS);
    rng.shuffle(&mut ends);
    let mut pairs = Vec::new();
    while (pairs.len() as u64) < wanted
        && let Some((beat, pitch)) = ends.pop()
    {
        if let Some(i) = ends.iter().position(|&(_, other)| other != pitch) {
            let (other, _) = ends.remove(i);
            pairs.push([beat.min(other), beat.max(other)]);
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Library, MoveKind};

    /// Four beats: a kick, a bass on each beat (pitches 0, 0, 3, 5), a chord track, a lead.
    fn pattern(lead: &str) -> Pattern {
        let text = format!(
            r#"{{"patterns":[{{"name":"p","beatCount":4,"tracks":[
                {{"name":"KICK","notes":[{{"beat":0}},{{"beat":2}}]}},
                {{"name":"BASS","notes":[{{"beat":0}},{{"beat":1,"step":1,"pitch":7}},{{"beat":1,"step":3}},
                    {{"beat":2,"pitch":3}},{{"beat":3,"pitch":5}}]}},
                {{"name":"PIANO","notes":[{{"beat":0}},{{"beat":0,"pitch":4}},{{"beat":2,"pitch":2}}]}},
                {{"name":"SYNTH LEAD","notes":[{lead}]}}]}}]}}"#
        );
        Library::parse(&text).unwrap().0.patterns[0].clone()
    }

    fn swapped(p: &Pattern, seed: u64) -> Vec<(usize, [u32; 2])> {
        let moves = swap_moves(p, &(0..4 * crate::steps::TICK), &mut Rng::new(seed));
        moves
            .iter()
            .map(|m| match m.kind() {
                MoveKind::Swap { beats } => (m.track_index(), beats),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn the_last_note_of_each_beat_is_the_one_a_swap_trades() {
        let p = pattern("");
        let ends = beat_ends(&p, &p.tracks[1]);
        assert_eq!(ends, [(0, 0.0), (1, 0.0), (2, 3.0), (3, 5.0)], "beat 1 ends on its step 3");
    }

    #[test]
    fn a_swap_trades_one_to_three_pairs_of_one_line_on_different_pitches() {
        let p = pattern("");
        let ends = beat_ends(&p, &p.tracks[1]);
        let pitch = |beat: u32| ends.iter().find(|&&(b, _)| b == beat).map(|&(_, pitch)| pitch);
        for seed in 0..64 {
            let pairs = swapped(&p, seed);
            assert!((1..=2).contains(&pairs.len()), "four beats: two pairs at most ({seed})");
            assert!(pairs.iter().all(|&(t, _)| t == 1), "the bass, the only line: no kick, no chords");
            assert!(pairs.iter().all(|&(_, [a, b])| a < b && pitch(a) != pitch(b)));
            let mut beats: Vec<u32> = pairs.iter().flat_map(|&(_, beats)| beats).collect();
            beats.sort_unstable();
            beats.dedup();
            assert_eq!(beats.len(), pairs.len() * 2, "a beat in one pair at most");
        }
    }

    #[test]
    fn the_bass_or_the_lead_never_both() {
        let p = pattern(r#"{"beat":0,"pitch":12},{"beat":1,"pitch":14},{"beat":2,"pitch":12}"#);
        let tracks: Vec<usize> = (0..64)
            .map(|seed| {
                let pairs = swapped(&p, seed);
                let t = pairs[0].0;
                assert!(pairs.iter().all(|&(other, _)| other == t), "one line a loop");
                t
            })
            .collect();
        assert!(tracks.contains(&1) && tracks.contains(&3), "either, drawn");
    }

    #[test]
    fn a_line_on_one_pitch_or_muted_does_not_swap() {
        let mut p = pattern(r#"{"beat":0},{"beat":1}"#);
        p.tracks[1].mute = true;
        assert!(swapped(&p, 1).is_empty(), "the bass muted, the lead on one pitch");
    }

    #[test]
    fn the_same_seed_swaps_the_same_notes() {
        let p = pattern("");
        assert_eq!(swapped(&p, 9), swapped(&p, 9));
    }
}
