//! The moves played by hand: each trigger is a [`LoopVariation`] for one
//! loop of a pattern, built from its tracks' instruments.
//!
//! - **Fill**: a roll on the loop's last beat (the snare's, else another
//!   drum's), louder and louder, the other drums out.
//! - **Drop**: the kick and the bass out for the whole loop.
//! - **Sweep**: a low-pass filter opening over the loop, on the tracks that
//!   have no filter of their own or a low-pass.
//! - **Echo**: the last beat thrown into the echo return, kick and bass aside.

use std::ops::Range;

use crate::automation::is_silent;
use crate::drum_taxonomy::{InstrumentFamily, instrument_family};
use crate::effect_types::FilterType;
use crate::pattern_engine::pattern_ticks;
use crate::steps::TICK;
use crate::{AutomationTarget, Pattern, Track};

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
/// The drums a fill rolls, the first heard with notes chosen.
const FILL_FAMILIES: [InstrumentFamily; 6] = [
    InstrumentFamily::Snare,
    InstrumentFamily::Clap,
    InstrumentFamily::Perc,
    InstrumentFamily::Cowbell,
    InstrumentFamily::Hat,
    InstrumentFamily::Kick,
];

/// A move played by hand, on the next loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trigger {
    Fill,
    Drop,
    Sweep,
    Echo,
}

impl Trigger {
    pub const ALL: [Self; 4] = [Self::Fill, Self::Drop, Self::Sweep, Self::Echo];

    /// Its name on its button.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fill => "FILL",
            Self::Drop => "DROP",
            Self::Sweep => "SWEEP",
            Self::Echo => "ECHO",
        }
    }

    /// What it does, in a sentence's words.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Fill => "a snare roll on the last beat, the other drums out",
            Self::Drop => "the kick and the bass out for the loop",
            Self::Sweep => "a low-pass filter opening over the loop",
            Self::Echo => "the last beat thrown into the echo",
        }
    }

    /// The ticks it acts on in a loop `ticks` long: the last beat for a
    /// fill and an echo, the whole loop for a drop and a sweep.
    #[must_use]
    pub const fn span(self, ticks: u32) -> Range<u32> {
        match self {
            Self::Fill | Self::Echo => ticks.saturating_sub(TICK)..ticks,
            Self::Drop | Self::Sweep => 0..ticks,
        }
    }

    /// Its moves over one loop of `pattern`, added to `variation`.
    pub fn add_to(self, pattern: &Pattern, variation: &mut LoopVariation) {
        let span = self.span(u32::try_from(pattern_ticks(pattern)).unwrap_or(u32::MAX));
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

    /// The moves of `triggers` over one loop of `pattern`.
    #[must_use]
    pub fn variation(triggers: &[Self], pattern: &Pattern) -> LoopVariation {
        let mut variation = LoopVariation::new();
        for trigger in triggers {
            trigger.add_to(pattern, &mut variation);
        }
        variation
    }
}

/// The track a fill rolls: the first of [`FILL_FAMILIES`] heard with notes.
fn fill_track(pattern: &Pattern) -> Option<usize> {
    let rank = |track: &Track| FILL_FAMILIES.iter().position(|&f| f == instrument_family(&track.name));
    let heard = pattern
        .tracks
        .iter()
        .enumerate()
        .filter(|&(t, track)| !track.notes.is_empty() && !is_silent(&pattern.tracks, t, &[], 0));
    heard.filter_map(|(t, track)| Some((rank(track)?, t))).min().map(|(_, t)| t)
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
    use crate::{Library, MoveKind};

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

    fn moved(trigger: Trigger) -> Vec<(usize, std::ops::Range<u32>)> {
        let variation = Trigger::variation(&[trigger], &pattern());
        variation.moves().iter().map(|m| (m.track_index(), m.ticks())).collect()
    }

    #[test]
    fn a_fill_rolls_the_snare_on_the_last_beat_and_takes_the_other_drums_out() {
        let last = 3 * TICK..4 * TICK;
        assert_eq!(moved(Trigger::Fill), [(0, last.clone()), (1, last.clone()), (2, last)], "the bass plays on");
        let variation = Trigger::variation(&[Trigger::Fill], &pattern());
        let kinds: Vec<MoveKind> = variation.moves().iter().map(Move::kind).collect();
        let (from, to) = FILL_VELOCITY;
        assert_eq!(kinds, [MoveKind::Mute, MoveKind::Roll { hits: FILL_HITS, from, to }, MoveKind::Mute]);
    }

    #[test]
    fn a_fill_without_a_snare_rolls_another_drum_heard() {
        let mut p = pattern();
        p.tracks[1].mute = true;
        let variation = Trigger::variation(&[Trigger::Fill], &p);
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
        let variation = Trigger::variation(&[Trigger::Sweep], &pattern());
        let swept: Vec<usize> = variation.moves().iter().map(Move::track_index).collect();
        assert_eq!(swept, [0, 2, 3], "the high-passed snare keeps its filter");
        let cutoff = |tick| variation.level_at(0, AutomationTarget::Cutoff, tick);
        assert_eq!((cutoff(0), cutoff(4 * TICK - 1)), (Some(SWEEP_FROM), Some(SWEEP_TO)));
    }

    #[test]
    fn an_echo_throws_the_last_beat_but_the_low_end() {
        let variation = Trigger::variation(&[Trigger::Echo], &pattern());
        assert_eq!(moved(Trigger::Echo), [(1, 3 * TICK..4 * TICK), (2, 3 * TICK..4 * TICK)]);
        assert!(
            variation.moves().iter().all(|m| matches!(m.kind(), MoveKind::Level { from, .. } if from == ECHO_SEND))
        );
    }

    #[test]
    fn each_trigger_acts_on_its_span_of_the_loop() {
        let loop_ticks = 4 * TICK;
        assert_eq!(Trigger::Fill.span(loop_ticks), 3 * TICK..loop_ticks);
        assert_eq!(Trigger::Echo.span(loop_ticks), 3 * TICK..loop_ticks);
        assert_eq!(Trigger::Drop.span(loop_ticks), 0..loop_ticks);
        assert_eq!(Trigger::Sweep.span(loop_ticks), 0..loop_ticks);
    }

    #[test]
    fn triggers_add_up() {
        let both = Trigger::variation(&[Trigger::Drop, Trigger::Fill], &pattern());
        assert_eq!(both.moves().len(), moved(Trigger::Drop).len() + moved(Trigger::Fill).len());
    }
}
