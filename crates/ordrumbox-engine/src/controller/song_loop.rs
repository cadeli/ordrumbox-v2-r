//! Which ticks of a song each pass plays: a measure each, and in a loop
//! whose ends fall between measures, the parts of measures that stay in it.
//! The pass numbers only count up; the loop is made here.

use ordrumbox_core::Library;

use super::{Controller, Mode};
use crate::pass::SONG_PASS_TICKS;

/// The ticks of a song played in a loop, `first..end` (`end` excluded).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SongLoop {
    first: u64,
    end: u64,
}

impl SongLoop {
    /// The loop `first..end`; `None` when it holds no tick.
    #[must_use]
    pub fn new(first: u64, end: u64) -> Option<Self> {
        (first < end).then_some(Self { first, end })
    }

    /// The first pass that goes round the loop: the ones before it play the
    /// song up to the loop's end.
    fn round_start(self) -> u64 {
        self.end.div_ceil(u64::from(SONG_PASS_TICKS))
    }

    /// The passes in a round: the measures it touches.
    fn parts(self) -> u64 {
        let measure = u64::from(SONG_PASS_TICKS);
        (self.end - 1) / measure - self.first / measure + 1
    }
}

/// The pass that plays tick `tick` of a song with `song_loop`; past the
/// loop's end, the first one that goes round it.
#[must_use]
pub fn song_pass_at(tick: u64, song_loop: Option<SongLoop>) -> u64 {
    match song_loop {
        Some(song_loop) if tick >= song_loop.end => song_loop.round_start(),
        _ => tick / u64::from(SONG_PASS_TICKS),
    }
}

/// The ticks `(first_tick, ticks)` pass `number` plays of a song with `song_loop`.
///
/// Before the loop's end, the passes are the song's measures, the last one
/// cut at that end; then they go round the loop: its first measure from its
/// first tick, its last one up to its end.
#[must_use]
pub fn song_span(number: u64, song_loop: Option<SongLoop>) -> (u64, u32) {
    let measure = u64::from(SONG_PASS_TICKS);
    let whole = |m: u64| (m * measure, SONG_PASS_TICKS);
    let Some(song_loop) = song_loop else { return whole(number) };
    let SongLoop { first, end } = song_loop;
    let span = |from: u64, to: u64| (from, u32::try_from(to - from).unwrap_or(SONG_PASS_TICKS));
    // Passes before the measure the loop ends in, whole.
    let end_measure = end / measure;
    if number < end_measure {
        return whole(number);
    }
    let cut = !end.is_multiple_of(measure);
    if cut && number == end_measure {
        return span(end_measure * measure, end);
    }
    let first_measure = first / measure;
    let part = (number - song_loop.round_start()) % song_loop.parts();
    let from = if part == 0 { first } else { (first_measure + part) * measure };
    span(from, ((first_measure + part + 1) * measure).min(end))
}

/// The tick of the transport followed at which pass `number` of a song with
/// `song_loop` starts: the song's own up to the loop's end, then on through its rounds.
#[must_use]
pub(super) fn song_transport_tick(number: u64, song_loop: Option<SongLoop>) -> u64 {
    let from = song_span(number, song_loop).0;
    match song_loop {
        Some(song_loop) if number >= song_loop.round_start() => {
            let round = (number - song_loop.round_start()) / song_loop.parts();
            song_loop.end + round * (song_loop.end - song_loop.first) + (from - song_loop.first)
        }
        _ => from,
    }
}

/// The pass that plays tick `tick` of the transport followed, for a song with `song_loop`.
#[must_use]
pub(super) fn song_pass_at_transport(tick: u64, song_loop: Option<SongLoop>) -> u64 {
    let measure = u64::from(SONG_PASS_TICKS);
    match song_loop {
        Some(song_loop) if tick >= song_loop.end => {
            let (past, length) = (tick - song_loop.end, song_loop.end - song_loop.first);
            let part = (song_loop.first + past % length) / measure - song_loop.first / measure;
            song_loop.round_start() + past / length * song_loop.parts() + part
        }
        _ => tick / measure,
    }
}

impl Controller {
    /// The ticks of a song that play in a loop, or `None` to play on to the
    /// end. The pass playing is rebuilt, the next ones follow the loop: a
    /// song that reaches its end goes back to its first tick. A song playing
    /// goes on from where it is, or from the loop's start when it is past
    /// its end.
    pub fn set_song_loop(&mut self, library: &Library, region: Option<SongLoop>) {
        if self.song_loop == region {
            return;
        }
        if self.is_following() {
            self.song_loop = region;
            self.rejoin_host(library);
            return;
        }
        // Before the loop changes: where the song is, and in which pass.
        let playing = self.song_tick(library, region.is_some()).zip(self.position());
        self.song_loop = region;
        if let Some((tick, at)) = playing
            && self.waiting_play().is_none()
        {
            let plays = song_pass_at(tick, region);
            // The numbers of passes are far below the range of an `i64`.
            self.song_shift = plays.cast_signed() - at.pass.cast_signed();
        }
        self.refresh(library);
    }

    /// The transport tick a song playing is at; `is_wrapped`, in its first
    /// round, where its loop is. `None` when no song plays.
    pub(super) fn song_tick(&self, library: &Library, is_wrapped: bool) -> Option<u64> {
        let Mode::Song(s) = self.mode else { return None };
        let tick = self.tick().filter(|_| self.playing)?;
        let song = library.songs.get(s).filter(|_| is_wrapped);
        Some(song.map_or(tick, |song| (song.measure_at_tick(tick) * f64::from(SONG_PASS_TICKS)).round() as u64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: u64 = SONG_PASS_TICKS as u64;

    fn spans(song_loop: Option<SongLoop>, numbers: std::ops::Range<u64>) -> Vec<(u64, u64)> {
        numbers.map(|n| song_span(n, song_loop)).map(|(from, ticks)| (from, from + u64::from(ticks))).collect()
    }

    #[test]
    fn a_tick_is_in_the_pass_that_plays_it() {
        let q = M / 4;
        for song_loop in [None, SongLoop::new(M, 3 * M), SongLoop::new(M + q, 2 * M + q)] {
            for tick in [0, q, M + q, 2 * M] {
                let (from, ticks) = song_span(song_pass_at(tick, song_loop), song_loop);
                assert!((from..from + u64::from(ticks)).contains(&tick), "{tick} in {song_loop:?}: {from}, {ticks}");
            }
        }
        let song_loop = SongLoop::new(M, 3 * M);
        assert_eq!(song_span(song_pass_at(6 * M, song_loop), song_loop), (M, SONG_PASS_TICKS), "past it: its start");
    }

    #[test]
    fn a_followed_transport_goes_on_through_the_rounds_of_a_loop() {
        let q = M / 4;
        for song_loop in [None, SongLoop::new(M, 3 * M), SongLoop::new(M + q, 2 * M + q), SongLoop::new(q, 2 * q)] {
            let mut tick = 0;
            for number in 0..12 {
                let ticks = u64::from(song_span(number, song_loop).1);
                assert_eq!(song_transport_tick(number, song_loop), tick, "pass {number} of {song_loop:?}");
                assert_eq!(song_pass_at_transport(tick, song_loop), number);
                assert_eq!(song_pass_at_transport(tick + ticks - 1, song_loop), number);
                tick += ticks;
            }
        }
    }

    #[test]
    fn passes_are_measures_until_the_loop_then_go_round_it() {
        assert_eq!(spans(None, 0..3), [(0, M), (M, 2 * M), (2 * M, 3 * M)]);
        assert_eq!(SongLoop::new(5, 5), None);

        // Measures 2 and 3, whole.
        let whole = SongLoop::new(2 * M, 4 * M);
        assert_eq!(
            spans(whole, 0..7),
            [(0, M), (M, 2 * M), (2 * M, 3 * M), (3 * M, 4 * M), (2 * M, 3 * M), (3 * M, 4 * M), (2 * M, 3 * M)]
        );

        // From the middle of measure 1 to a quarter into measure 2.
        let q = M / 4;
        let cut = SongLoop::new(M + 2 * q, 2 * M + q);
        assert_eq!(
            spans(cut, 0..6),
            [(0, M), (M, 2 * M), (2 * M, 2 * M + q), (M + 2 * q, 2 * M), (2 * M, 2 * M + q), (M + 2 * q, 2 * M)]
        );

        // Inside one measure.
        let inside = SongLoop::new(q, 2 * q);
        assert_eq!(spans(inside, 0..3), [(0, 2 * q), (q, 2 * q), (q, 2 * q)]);
        // Started past the loop: in it at once.
        assert_eq!(spans(inside, 5..6), [(q, 2 * q)]);
    }
}
