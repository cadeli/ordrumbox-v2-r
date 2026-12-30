//! The moves played by hand: each trigger is a [`LoopVariation`] for one
//! loop of a pattern, built from its tracks' instruments.
//!
//! - **Fill**: a roll on the loop's last beat (the snare's, else another
//!   drum's), louder and louder, the other drums out.
//! - **Drop**: the kick and the bass out for the whole loop.
//! - **Sweep**: a low-pass filter opening over the loop, on the tracks that
//!   have no filter of their own or a low-pass.
//! - **Echo**: the last beat thrown into the echo return, kick and bass aside.
//! - **Gate**: the hats and the melodic tracks cut every other sixteenth
//!   over the loop, a trance gate.
//! - **Swap**: two to six notes of the bass or of the lead traded two by two,
//!   the last of their beats ([`super::swap`]).
//! - **Octave**, **Double**, **Shuffle**, **Percs**, **Repeat**, **Half** and
//!   **Reverse** rework the notes a loop plays ([`super::note_moves`]).

use super::is_heard;
use std::ops::Range;

use crate::drum_taxonomy::{InstrumentFamily, instrument_family};
use crate::effect_types::FilterType;
use crate::pattern_engine::pattern_pass_ticks;
use crate::steps::TICK;
use crate::{AutomationTarget, Pattern, Rng, Track};

use super::note_moves::{
    double_moves, ghost_moves, half_moves, octave_moves, repeat_moves, reverse_moves, shuffle_moves,
};
use super::swap::swap_moves;
use super::{LoopVariation, Move};

/// The cutoff a sweep starts at, as a lane's level (0–1, logarithmic: about 250 Hz).
const SWEEP_FROM: f64 = 0.35;
/// The cutoff a sweep ends at: wide open.
const SWEEP_TO: f64 = 1.0;
/// The echo send of a throw, as a lane's level.
const ECHO_SEND: f64 = 0.8;
/// The hits of a fill's roll over its beat: 32nd notes.
const FILL_HITS: u32 = 8;
/// The velocity of a fill's first hit and of its last, as shares of the track's.
const FILL_VELOCITY: (f64, f64) = (0.35, 1.0);
/// The length of a gate's cut, and of the sound between two: a sixteenth.
const GATE_TICKS: u32 = TICK / 4;
/// The drums a fill rolls, the first heard with notes chosen.
const FILL_FAMILIES: [InstrumentFamily; 6] = [
    InstrumentFamily::Snare,
    InstrumentFamily::Clap,
    InstrumentFamily::Perc,
    InstrumentFamily::Cowbell,
    InstrumentFamily::Hat,
    InstrumentFamily::Kick,
];

/// A move played by hand: from the next beat of the loop playing, else on the next loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trigger {
    Fill,
    Drop,
    Sweep,
    Echo,
    Swap,
    Repeat,
    Half,
    Percs,
    Octave,
    Double,
    Shuffle,
    Reverse,
    Gate,
}

/// The part of the band a trigger plays on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerReach {
    Drums,
    BassOrLead,
    /// Drums and melodic tracks together.
    Band,
}

impl Trigger {
    /// In the order every list and every keyboard shows them: those with a key first.
    pub const ALL: [Self; 13] = [
        Self::Fill,
        Self::Drop,
        Self::Sweep,
        Self::Echo,
        Self::Swap,
        Self::Repeat,
        Self::Half,
        Self::Percs,
        Self::Octave,
        Self::Double,
        Self::Shuffle,
        Self::Reverse,
        Self::Gate,
    ];
    /// Those with a key (Shift+F5 to Shift+F9); every one has a button.
    pub const KEYED: [Self; 5] = [Self::Fill, Self::Drop, Self::Sweep, Self::Echo, Self::Swap];

    /// The triggers that rework the notes of a loop, which Perform mode
    /// draws by itself inside a section.
    pub const NOTE_TRIGGERS: [Self; 7] =
        [Self::Swap, Self::Octave, Self::Double, Self::Shuffle, Self::Percs, Self::Half, Self::Reverse];

    /// Its name on its button.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fill => "FILL",
            Self::Drop => "DROP",
            Self::Sweep => "SWEEP",
            Self::Echo => "ECHO",
            Self::Swap => "SWAP",
            Self::Octave => "OCTAVE",
            Self::Double => "DOUBLE",
            Self::Shuffle => "SHUFFLE",
            Self::Percs => "PERCS",
            Self::Repeat => "REPEAT",
            Self::Half => "HALF",
            Self::Reverse => "REVERSE",
            Self::Gate => "GATE",
        }
    }

    /// What it does, in a sentence's words.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Fill => "a roll of the snare (else a clap or a percussion) on the last beat, the other drums out",
            Self::Drop => "the kick and the bass out for the loop",
            Self::Sweep => "a low-pass filter opening over the loop",
            Self::Echo => "the last beat thrown into the echo",
            Self::Swap => "notes of the bass or the lead swapped two by two",
            Self::Octave => "every other note of the bass or the lead an octave up",
            Self::Double => "the notes of a drum doubled half a step later",
            Self::Shuffle => "the steps of a hat or a percussion shuffled",
            Self::Percs => "ghost notes on the empty steps of the percussions",
            Self::Repeat => "the first beat played again on the last",
            Self::Half => "the drums at half time",
            Self::Reverse => "the steps of a drum played back to front",
            Self::Gate => "the hats and the melodic tracks cut every other sixteenth",
        }
    }

    /// The part of the band it plays on.
    #[must_use]
    pub const fn reach(self) -> TriggerReach {
        match self {
            Self::Fill | Self::Half | Self::Percs | Self::Double | Self::Shuffle | Self::Reverse => TriggerReach::Drums,
            Self::Swap | Self::Octave => TriggerReach::BassOrLead,
            Self::Drop | Self::Sweep | Self::Echo | Self::Repeat | Self::Gate => TriggerReach::Band,
        }
    }

    /// The ticks it acts on in a loop `ticks` long: the last beat for a
    /// fill, an echo and a repeat, the whole loop for the others.
    #[must_use]
    pub const fn span(self, ticks: u32) -> Range<u32> {
        match self {
            Self::Fill | Self::Echo | Self::Repeat => ticks.saturating_sub(TICK)..ticks,
            Self::Drop
            | Self::Sweep
            | Self::Swap
            | Self::Octave
            | Self::Double
            | Self::Shuffle
            | Self::Percs
            | Self::Half
            | Self::Reverse
            | Self::Gate => 0..ticks,
        }
    }

    /// Its moves over one loop of `pattern`, added to `variation`; `rng`
    /// draws those left to chance (the track a double plays on, the notes a
    /// swap trades...).
    pub fn add_to(self, pattern: &Pattern, rng: &mut Rng, variation: &mut LoopVariation) {
        let span = self.span(pattern_pass_ticks(pattern));
        let note_moves = match self {
            Self::Swap => swap_moves(pattern, &span, rng),
            Self::Octave => octave_moves(pattern, rng),
            Self::Double => double_moves(pattern, &span, rng),
            Self::Shuffle => shuffle_moves(pattern, rng),
            Self::Percs => ghost_moves(pattern, rng),
            Self::Repeat => repeat_moves(pattern, &span),
            Self::Half => half_moves(pattern),
            Self::Reverse => reverse_moves(pattern, rng),
            Self::Gate => gate_moves(pattern, &span),
            Self::Fill | Self::Drop | Self::Sweep | Self::Echo => {
                return self.add_strip_moves(pattern, &span, variation);
            }
        };
        variation.extend(note_moves);
    }

    /// The moves of a fill, a drop, a sweep or an echo over `span` of one
    /// loop of `pattern`, added to `variation`.
    fn add_strip_moves(self, pattern: &Pattern, span: &Range<u32>, variation: &mut LoopVariation) {
        let roller = fill_track(pattern);
        for (t, track) in pattern.tracks.iter().enumerate() {
            let family = instrument_family(&track.name);
            let added = match self {
                Self::Fill if roller == Some(t) => {
                    let (from, to) = FILL_VELOCITY;
                    Some(Move::roll(t, span.clone(), FILL_HITS, from, to))
                }
                Self::Fill if family.is_drum() => Some(Move::mute(t, span.clone())),
                Self::Drop if is_low_end(family) => Some(Move::mute(t, span.clone())),
                Self::Sweep if is_sweepable(track) => {
                    Move::level(t, span.clone(), AutomationTarget::Cutoff, SWEEP_FROM, SWEEP_TO)
                }
                Self::Echo if !is_low_end(family) => {
                    Move::level(t, span.clone(), AutomationTarget::EchoSend, ECHO_SEND, ECHO_SEND)
                }
                _ => None,
            };
            if let Some(added) = added {
                variation.push(added);
            }
        }
    }

    /// The moves of `triggers` over one loop of `pattern`, `rng` drawing those left to chance.
    #[must_use]
    pub fn variation(triggers: &[Self], pattern: &Pattern, rng: &mut Rng) -> LoopVariation {
        let whole: Vec<Cue> = triggers.iter().map(|&trigger| Cue { trigger, ticks: 0..u32::MAX }).collect();
        Self::variation_within(&whole, pattern, rng)
    }

    /// The moves of each trigger of `cues` over one loop of `pattern`, kept
    /// to its ticks ([`LoopVariation::within`]): one played from a beat of
    /// the loop, or stopped on one. `rng` draws as for [`Self::variation`],
    /// whatever the ticks: a trigger cut plays what it would have played.
    #[must_use]
    pub fn variation_within(cues: &[Cue], pattern: &Pattern, rng: &mut Rng) -> LoopVariation {
        let mut variation = LoopVariation::new();
        for Cue { trigger, ticks } in cues {
            let mut moves = LoopVariation::new();
            trigger.add_to(pattern, rng, &mut moves);
            variation.append(moves.within(ticks));
        }
        variation
    }
}

/// A trigger posted with a loop, with the ticks of its pattern it plays over
/// in it: the whole loop, else from the beat it was pressed before, or up to
/// the one it was pressed again before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cue {
    pub trigger: Trigger,
    pub ticks: Range<u32>,
}

/// The track a fill rolls: the first of [`FILL_FAMILIES`] heard with notes.
fn fill_track(pattern: &Pattern) -> Option<usize> {
    let rank = |track: &Track| FILL_FAMILIES.iter().position(|&f| f == instrument_family(&track.name));
    let heard = pattern.tracks.iter().enumerate().filter(|&(t, _)| is_heard(pattern, t));
    heard.filter_map(|(t, track)| Some((rank(track)?, t))).min().map(|(_, t)| t)
}

/// The moves of a gate over `span` of one loop of `pattern`: the second
/// sixteenth of each eighth muted, on the hats and the melodic tracks. A
/// mute only silences the strip, so a long note still sounds on the
/// sixteenths between.
fn gate_moves(pattern: &Pattern, span: &Range<u32>) -> Vec<Move> {
    let eighths = std::iter::successors(Some(span.start), |start| start.checked_add(2 * GATE_TICKS));
    let cuts: Vec<Range<u32>> = eighths
        .take_while(|&start| start < span.end)
        .map(|start| start.saturating_add(GATE_TICKS).min(span.end)..start.saturating_add(2 * GATE_TICKS).min(span.end))
        .filter(|cut| !cut.is_empty())
        .collect();
    let gated = pattern.tracks.iter().enumerate().filter(|(_, track)| is_gated(instrument_family(&track.name)));
    gated.flat_map(|(t, _)| cuts.iter().map(move |cut| Move::mute(t, cut.clone()))).collect()
}

/// The hats and the melodic tracks: what a gate cuts.
fn is_gated(family: InstrumentFamily) -> bool {
    family == InstrumentFamily::Hat || family.is_melodic()
}

/// Kick and bass: what a drop takes out, and an echo leaves dry.
fn is_low_end(family: InstrumentFamily) -> bool {
    matches!(family, InstrumentFamily::Kick | InstrumentFamily::Bass)
}

/// Whether a sweep's low-pass can play on `track`: its own filter off or a low-pass.
fn is_sweepable(track: &Track) -> bool {
    matches!(track.filter_type, FilterType::Allpass | FilterType::Lowpass)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Library, MoveKind, Note};

    /// Four beats: a kick, a snare with a high-pass, a hat, a bass, each with a note.
    fn pattern() -> Pattern {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[{"name":"KICK","notes":[{}]},
                {"name":"SNARE","filterType":"highpass","notes":[{}]},{"name":"CHH","notes":[{}]},
                {"name":"BASS","notes":[{}]}]}]}"#,
        )
        .unwrap();
        library.patterns[0].clone()
    }

    fn moved(trigger: Trigger) -> Vec<(usize, Range<u32>)> {
        let variation = Trigger::variation(&[trigger], &pattern(), &mut Rng::new(1));
        variation.moves().iter().map(|m| (m.track_index(), m.ticks())).collect()
    }

    #[test]
    fn a_fill_rolls_the_snare_on_the_last_beat_and_takes_the_other_drums_out() {
        let last = 3 * TICK..4 * TICK;
        assert_eq!(moved(Trigger::Fill), [(0, last.clone()), (1, last.clone()), (2, last)], "the bass plays on");
        let variation = Trigger::variation(&[Trigger::Fill], &pattern(), &mut Rng::new(1));
        let kinds: Vec<MoveKind> = variation.moves().iter().map(Move::kind).collect();
        let (from, to) = FILL_VELOCITY;
        assert_eq!(kinds, [MoveKind::Mute, MoveKind::Roll { hits: FILL_HITS, from, to }, MoveKind::Mute]);
    }

    #[test]
    fn a_fill_without_a_snare_rolls_another_drum_heard() {
        let mut p = pattern();
        p.tracks[1].mute = true;
        let variation = Trigger::variation(&[Trigger::Fill], &p, &mut Rng::new(1));
        let rolled: Vec<usize> =
            variation.moves().iter().filter(|m| !m.hits().is_empty()).map(Move::track_index).collect();
        assert_eq!(rolled, [2], "the hat, before the kick");
    }

    #[test]
    fn a_drop_takes_the_kick_and_the_bass_out() {
        assert_eq!(moved(Trigger::Drop), [(0, 0..4 * TICK), (3, 0..4 * TICK)]);
    }

    #[test]
    fn a_sweep_opens_the_tracks_without_a_filter_of_their_own() {
        let variation = Trigger::variation(&[Trigger::Sweep], &pattern(), &mut Rng::new(1));
        let swept: Vec<usize> = variation.moves().iter().map(Move::track_index).collect();
        assert_eq!(swept, [0, 2, 3], "the high-passed snare keeps its filter");
        let cutoff = |tick| variation.level_at(0, AutomationTarget::Cutoff, tick);
        assert_eq!((cutoff(0), cutoff(4 * TICK - 1)), (Some(SWEEP_FROM), Some(SWEEP_TO)));
    }

    #[test]
    fn an_echo_throws_the_last_beat_but_the_low_end() {
        let variation = Trigger::variation(&[Trigger::Echo], &pattern(), &mut Rng::new(1));
        assert_eq!(moved(Trigger::Echo), [(1, 3 * TICK..4 * TICK), (2, 3 * TICK..4 * TICK)]);
        assert!(
            variation.moves().iter().all(|m| matches!(m.kind(), MoveKind::Level { from, .. } if from == ECHO_SEND))
        );
    }

    #[test]
    fn a_gate_cuts_every_other_sixteenth_of_the_hat_and_the_bass() {
        let sixteenth = TICK / 4;
        let cuts: Vec<Range<u32>> = (0..8).map(|i| (2 * i + 1) * sixteenth..(2 * i + 2) * sixteenth).collect();
        let expected: Vec<(usize, Range<u32>)> =
            [2, 3].into_iter().flat_map(|t| cuts.iter().map(move |cut| (t, cut.clone()))).collect();
        assert_eq!(moved(Trigger::Gate), expected, "the kick and the snare play on");
        let variation = Trigger::variation(&[Trigger::Gate], &pattern(), &mut Rng::new(1));
        assert!(variation.moves().iter().all(|m| m.kind() == MoveKind::Mute));
    }

    #[test]
    fn each_trigger_acts_on_its_span_of_the_loop() {
        let loop_ticks = 4 * TICK;
        assert_eq!(Trigger::Fill.span(loop_ticks), 3 * TICK..loop_ticks);
        assert_eq!(Trigger::Echo.span(loop_ticks), 3 * TICK..loop_ticks);
        assert_eq!(Trigger::Drop.span(loop_ticks), 0..loop_ticks);
        assert_eq!(Trigger::Sweep.span(loop_ticks), 0..loop_ticks);
        assert_eq!(Trigger::Swap.span(loop_ticks), 0..loop_ticks);
        assert_eq!(Trigger::Repeat.span(loop_ticks), 3 * TICK..loop_ticks);
        assert_eq!(Trigger::Half.span(loop_ticks), 0..loop_ticks);
        assert_eq!(Trigger::Gate.span(loop_ticks), 0..loop_ticks);
    }

    #[test]
    fn a_swap_trades_beats_of_the_bass() {
        let mut p = pattern();
        p.tracks[3].notes = (0..4).map(|beat| Note { beat, pitch: f64::from(beat), ..Note::default() }).collect();
        let variation = Trigger::variation(&[Trigger::Swap], &p, &mut Rng::new(3));
        assert!(!variation.is_empty());
        for m in variation.moves() {
            assert_eq!((m.track_index(), m.ticks()), (3, 0..4 * TICK));
            assert!(matches!(m.kind(), MoveKind::Swap { beats: [a, b] } if a < b && b < 4));
        }
    }

    #[test]
    fn triggers_add_up() {
        let both = Trigger::variation(&[Trigger::Drop, Trigger::Fill], &pattern(), &mut Rng::new(1));
        assert_eq!(both.moves().len(), moved(Trigger::Drop).len() + moved(Trigger::Fill).len());
    }

    #[test]
    fn each_button_has_its_own_name() {
        let mut labels = Trigger::ALL.map(Trigger::label).to_vec();
        labels.sort_unstable();
        labels.dedup();
        assert!(labels.len() == Trigger::ALL.len() && !labels.contains(&""), "{labels:?}");
    }
}
