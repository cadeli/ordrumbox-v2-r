//! Where a track sounds without a note written there: the hits its notes
//! make (retriggers, arpeggio steps, euclidean fills), and its notes again
//! at each turn of a loop shorter than the pattern. The grid and Orbit
//! show them alike.

use ordrumbox_core::note_positions::{SubKind, sub_positions};
use ordrumbox_core::pattern_engine::{SpanResolver, played_steps};
use ordrumbox_core::steps::absolute_step;
use ordrumbox_core::{Note, Rng, Track};

use crate::canvas::Rgb;
use crate::theme;

/// How much of the background a note of a loop's next turns takes over the colour they are drawn from.
const LOOP_SHARE: f64 = 0.3;

/// What makes a note sound again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cause {
    Hits(SubKind),
    Loop,
}

/// A place where a note sounds again.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Repeat<'a> {
    /// The step, from the pattern's first.
    pub(crate) step: i64,
    pub(crate) note: &'a Note,
    cause: Cause,
}

impl Repeat<'_> {
    /// Its colour; its loop's next turns are drawn from `written`, a note's or its track's.
    pub(crate) fn color(&self, written: Rgb) -> Rgb {
        let color = match self.cause {
            Cause::Hits(SubKind::Euclidean) => theme::GENERATED,
            Cause::Hits(SubKind::Retrigger) => theme::muted(),
            Cause::Loop => theme::mix(written, theme::bg(), LOOP_SHARE),
        };
        theme::note(color, self.note.velocity)
    }
}

/// Every repeat of `track` in a pass of `pattern_ticks`: the hits of its
/// notes first, then its loop's.
pub(crate) fn repeats(track: &Track, pattern_ticks: i64) -> Vec<Repeat<'_>> {
    let (step_count, span) = (track.step_count(), SpanResolver::new(track));
    let mut rng = Rng::new(0);
    let mut found = Vec::new();
    for note in &track.notes {
        let hits = sub_positions(note, track, step_count, &span, &mut rng);
        found.extend(hits.into_iter().map(|hit| Repeat { step: hit.step, note, cause: Cause::Hits(hit.kind) }));
    }
    for note in &track.notes {
        let written = absolute_step(note.beat, note.step, track.steps_per_beat());
        let turns = played_steps(track, written, pattern_ticks).into_iter().filter(|&step| step != written);
        found.extend(turns.map(|step| Repeat { step, note, cause: Cause::Loop }));
    }
    found
}
