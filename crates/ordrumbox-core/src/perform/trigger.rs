//! The moves played by hand: each trigger is a [`LoopVariation`] for one
//! loop of a pattern, built from its tracks' instruments.
//!
//! - **Break**: every track silent on the loop's last beat.
//! - **Drop**: the kick and the bass out for the whole loop.
//! - **Sweep**: a low-pass filter opening over the loop, on the tracks that
//!   have no filter of their own or a low-pass.
//! - **Echo**: the last beat thrown into the echo return, kick and bass aside.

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

/// A move played by hand, on the next loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trigger {
    Break,
    Drop,
    Sweep,
    Echo,
}

impl Trigger {
    pub const ALL: [Self; 4] = [Self::Break, Self::Drop, Self::Sweep, Self::Echo];

    /// Its name on its button.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Break => "BREAK",
            Self::Drop => "DROP",
            Self::Sweep => "SWEEP",
            Self::Echo => "ECHO",
        }
    }

    /// What it does, in a sentence's words.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Break => "every track silent on the last beat",
            Self::Drop => "the kick and the bass out for the loop",
            Self::Sweep => "a low-pass filter opening over the loop",
            Self::Echo => "the last beat thrown into the echo",
        }
    }

    /// Its moves over one loop of `pattern`, added to `variation`.
    pub fn add_to(self, pattern: &Pattern, variation: &mut LoopVariation) {
        let ticks = u32::try_from(pattern_ticks(pattern)).unwrap_or(u32::MAX);
        let whole = 0..ticks;
        let last_beat = ticks.saturating_sub(TICK)..ticks;
        for (t, track) in pattern.tracks.iter().enumerate() {
            let family = instrument_family(&track.name);
            let added = match self {
                Self::Break => Some(Move::mute(t, last_beat.clone())),
                Self::Drop if is_low_end(family) => Some(Move::mute(t, whole.clone())),
                Self::Sweep if is_sweepable(track) => {
                    Move::level(t, whole.clone(), AutomationTarget::Cutoff, SWEEP_FROM, SWEEP_TO)
                }
                Self::Echo if !is_low_end(family) => {
                    Move::level(t, last_beat.clone(), AutomationTarget::EchoSend, ECHO_SEND, ECHO_SEND)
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

    /// Four beats: a kick, a snare with a high-pass, a hat, a bass.
    fn pattern() -> Pattern {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[
                {"name":"KICK"},{"name":"SNARE","filterType":"highpass"},{"name":"CHH"},{"name":"BASS"}]}]}"#,
        )
        .unwrap();
        library.patterns[0].clone()
    }

    fn moved(trigger: Trigger) -> Vec<(usize, std::ops::Range<u32>)> {
        let variation = Trigger::variation(&[trigger], &pattern());
        variation.moves().iter().map(|m| (m.track_index(), m.ticks())).collect()
    }

    #[test]
    fn a_break_silences_every_track_on_the_last_beat() {
        let last = 3 * TICK..4 * TICK;
        assert_eq!(moved(Trigger::Break), (0..4).map(|t| (t, last.clone())).collect::<Vec<_>>());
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
    fn triggers_add_up() {
        let both = Trigger::variation(&[Trigger::Drop, Trigger::Break], &pattern());
        assert_eq!(both.moves().len(), moved(Trigger::Drop).len() + moved(Trigger::Break).len());
    }
}
