//! Where a pass starts: its first tick, which its LFOs and the clock sent
//! follow, and its tick on the transport followed (a MIDI clock's).

use ordrumbox_core::Library;
use ordrumbox_core::pattern_engine::pattern_pass_ticks;
use ordrumbox_core::steps::TICK;

use super::song_loop::{song_pass_at_transport, song_transport_tick};
use super::{Controller, Mode, pattern_span};
use crate::pass::Pass;

/// Where a pass starts.
#[derive(Debug, Clone, Copy)]
pub(super) struct PassStart {
    /// [`Pass::first_tick`] of a pattern's pass (a song's is its place in the song).
    pub(super) first_tick: u64,
    /// [`Pass::transport_tick`].
    pub(super) transport_tick: u64,
}

impl Controller {
    /// The passes follow the transport of a clock outside.
    pub(super) fn is_following(&self) -> bool {
        self.tempo.is_some()
    }

    /// Where pass `number` starts when playback starts with it: at the first
    /// tick, or at the tick of the clock followed.
    pub(super) fn opening_start(&self, library: &Library, number: u64) -> PassStart {
        let transport_tick = self.transport_tick(library, self.mode, number);
        PassStart { first_tick: if self.is_following() { transport_tick } else { 0 }, transport_tick }
    }

    /// Where pass `number` of `mode` starts while playback goes on: where it
    /// did before a rebuild, else after the pass before it.
    pub(super) fn next_start(&self, library: &Library, mode: Mode, number: u64) -> PassStart {
        match mode {
            Mode::Pattern(_) => PassStart {
                first_tick: self.tick_going_on(number, |pass| pass.first_tick),
                transport_tick: self.tick_going_on(number, |pass| pass.transport_tick),
            },
            Mode::Song(_) => PassStart { first_tick: 0, transport_tick: self.transport_tick(library, mode, number) },
        }
    }

    /// The pass that beat `beat` of the transport followed falls in; `None`
    /// before its first beat, or when there is nothing to play.
    pub(super) fn pass_at_beat(&self, library: &Library, beat: f64) -> Option<u64> {
        if !beat.is_finite() || beat < 0.0 {
            return None;
        }
        let tick = (beat * f64::from(TICK)) as u64;
        match self.mode {
            Mode::Pattern(p) => tick.checked_div(self.pattern_round_ticks(library, p)),
            Mode::Song(s) => library.songs.get(s).map(|_| song_pass_at_transport(tick, self.song_loop)),
        }
    }

    /// The tick of the transport followed at which pass `number` of `mode`
    /// starts, had it played since the transport's start.
    fn transport_tick(&self, library: &Library, mode: Mode, number: u64) -> u64 {
        match mode {
            Mode::Pattern(p) => number.saturating_mul(self.pattern_round_ticks(library, p)),
            Mode::Song(_) => song_transport_tick(number.saturating_add_signed(self.song_shift), self.song_loop),
        }
    }

    /// The ticks a pass of pattern `p` plays: its loop's, else all of them (none without the pattern).
    fn pattern_round_ticks(&self, library: &Library, p: usize) -> u64 {
        let ticks = library.patterns.get(p).map_or(0, pattern_pass_ticks);
        let (first, end) = pattern_span(0, ticks, self.pattern_loop.filter(|l| l.pattern() == p), None);
        u64::from(end - first)
    }

    /// The tick, one of those `tick_of` gives of a pass's start, that pass
    /// `number` starts at: the one it was built at, else after the previous pass.
    fn tick_going_on(&self, number: u64, tick_of: impl Fn(&Pass) -> u64) -> u64 {
        let near = self.sent.iter().rev().find_map(|p| match p.number {
            n if n == number => Some(tick_of(p)),
            n if n + 1 == number => Some(tick_of(p) + u64::from(p.ticks)),
            _ => None,
        });
        // Passes were asked for and never built (the UI was late): the engine
        // played the one before over again in their place.
        let before_a_gap = || {
            let is_since_jump = |p: &Pass| p.number < number && self.pattern_of(p.number).is_some();
            let last = self.sent.iter().rev().find(|p| is_since_jump(p))?;
            Some(tick_of(last) + (number - last.number) * u64::from(last.ticks))
        };
        near.or_else(before_a_gap).unwrap_or(0)
    }
}
