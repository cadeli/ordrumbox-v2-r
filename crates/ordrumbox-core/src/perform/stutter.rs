//! The stutter, a loop roll played by hand: while it is held, every track
//! heard plays the stretch of the loop it heard last, a beat or a fraction of
//! one, again and again; let go, the pattern plays on where it would have
//! been, as a DJ's loop roll does.

use std::ops::Range;

use crate::Pattern;
use crate::pattern_engine::pattern_ticks;
use crate::steps::TICK;

use super::Move;
use super::note_moves::heard;

/// A stutter, by the length of the stretch it repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stutter {
    Beat,
    Half,
    Quarter,
    Eighth,
}

impl Stutter {
    pub const ALL: [Self; 4] = [Self::Beat, Self::Half, Self::Quarter, Self::Eighth];

    /// The length of the stretch it repeats, in ticks: where it starts and
    /// stops, on the grid of that length.
    #[must_use]
    pub const fn length_ticks(self) -> u32 {
        match self {
            Self::Beat => TICK,
            Self::Half => TICK / 2,
            Self::Quarter => TICK / 4,
            Self::Eighth => TICK / 8,
        }
    }

    /// Its name on its button.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Beat => "1",
            Self::Half => "1/2",
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
        }
    }

    /// The stretch it repeats, in a sentence's words.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Beat => "the last beat",
            Self::Half => "the last half beat",
            Self::Quarter => "the last quarter beat",
            Self::Eighth => "the last eighth of a beat",
        }
    }

    /// The first tick of the stretch it repeats when it starts on tick
    /// `start` of a loop `loop_ticks` long: the stretch right before, the
    /// end of the loop before when `start` is its first.
    #[must_use]
    pub fn source(self, start: u32, loop_ticks: u32) -> u32 {
        let length = self.length_ticks();
        start.checked_sub(length).unwrap_or_else(|| loop_ticks.saturating_sub(length))
    }

    /// Its moves over `ticks` of one loop of `pattern`, repeating the
    /// stretch from `source`: each track heard plays it again and again from
    /// `ticks.start`, its own notes there left out.
    #[must_use]
    pub fn moves(self, pattern: &Pattern, source: u32, ticks: &Range<u32>) -> Vec<Move> {
        let length = self.length_ticks();
        let end = ticks.end.min(u32::try_from(pattern_ticks(pattern)).unwrap_or(u32::MAX));
        let starts: Vec<u32> = (ticks.start..end).step_by(usize::try_from(length).unwrap_or(1)).collect();
        let mut moves = Vec::new();
        for t in heard(pattern, |_| true) {
            for &at in &starts {
                let until = at.saturating_add(length).min(end);
                moves.push(Move::replay(t, at..until, source, until - at));
            }
        }
        moves
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Library, MoveKind};

    /// Four beats: a kick on each beat, a muted hat.
    fn pattern() -> Pattern {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[
                {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]},
                {"name":"CHH","mute":true,"notes":[{"beat":0}]}]}]}"#,
        )
        .unwrap();
        library.patterns[0].clone()
    }

    #[test]
    fn its_stretch_is_the_one_heard_before_it_starts() {
        let loop_ticks = 4 * TICK;
        assert_eq!(Stutter::Beat.source(2 * TICK, loop_ticks), TICK);
        assert_eq!(Stutter::Quarter.source(TICK, loop_ticks), TICK - TICK / 4);
        assert_eq!(Stutter::Beat.source(0, loop_ticks), 3 * TICK, "the loop before's last beat");
        assert_eq!(Stutter::Eighth.source(0, loop_ticks), loop_ticks - TICK / 8);
    }

    #[test]
    fn its_lengths_halve_from_a_beat() {
        let lengths = Stutter::ALL.map(Stutter::length_ticks);
        assert_eq!(lengths, [TICK, TICK / 2, TICK / 4, TICK / 8]);
        assert!(lengths.iter().all(|&l| TICK.is_multiple_of(l)), "a beat holds a whole number of them");
    }

    #[test]
    fn it_repeats_its_stretch_to_the_end_of_its_ticks_on_the_tracks_heard() {
        let half = TICK / 2;
        let moves = Stutter::Half.moves(&pattern(), TICK + half, &(2 * TICK..3 * TICK + 10));
        let spans: Vec<(usize, Range<u32>, MoveKind)> =
            moves.iter().map(|m| (m.track_index(), m.ticks(), m.kind())).collect();
        let from = TICK + half;
        assert_eq!(
            spans,
            [
                (0, 2 * TICK..2 * TICK + half, MoveKind::Replay { from, source_ticks: half }),
                (0, 2 * TICK + half..3 * TICK, MoveKind::Replay { from, source_ticks: half }),
                (0, 3 * TICK..3 * TICK + 10, MoveKind::Replay { from, source_ticks: 10 }),
            ],
            "the muted hat aside; the last stretch cut where it stops"
        );
    }

    #[test]
    fn it_ends_with_the_loop() {
        let moves = Stutter::Beat.moves(&pattern(), 0, &(3 * TICK..u32::MAX));
        let [only] = &moves[..] else { panic!("one stretch") };
        assert_eq!(only.ticks(), 3 * TICK..4 * TICK);
        assert!(Stutter::Beat.moves(&pattern(), 0, &(4 * TICK..u32::MAX)).is_empty());
    }
}
