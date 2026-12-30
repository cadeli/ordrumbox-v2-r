//! A hit: one note to play, and what it sounds like once its track is applied
//! (stereo position, playback ratio, groove).

use std::collections::BTreeMap;

use crate::groove::Groove;
use crate::midi_keys::semitone_ratio;
use crate::track::Track;

/// One note to play, as the player and the exporters read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// Index of the track in `pattern.tracks`.
    pub track: usize,
    /// Index of the written note in `track.notes` that produced it; `None` for
    /// a note the variation layer added.
    pub source: Option<usize>,
    /// Grid position of that note (a repeat or an arpeggio note keeps the
    /// position of its source note: swing is decided by it).
    pub beat: i32,
    pub step: i32,
    /// The tick of its place on the grid, before its note's shift and the
    /// groove: where Perform's moves find it.
    pub grid_tick: u32,
    /// A repeat, an arpeggio note after the first or a euclidean onset of its
    /// note, not the note itself.
    pub is_repeat: bool,
    /// Semitones, arpeggio offset included (track pitch not included).
    pub pitch: f64,
    pub velocity: f64,
    pub pan: f64,
    /// How long it is held, in steps of its track ([`Note::held_steps`]).
    pub length_steps: f64,
}

/// The hits of one pass (the notes expanded into what plays), by tick (a beat is [`crate::steps::TICK`] ticks).
pub type Hits = BTreeMap<u32, Vec<Hit>>;

impl Default for Hit {
    /// A hit of the first track on the first step, as written by no note: pitch 0, full velocity, centred, one
    /// step long.
    fn default() -> Self {
        Self {
            track: 0,
            source: None,
            beat: 0,
            step: 0,
            grid_tick: 0,
            is_repeat: false,
            pitch: 0.0,
            velocity: 1.0,
            pan: 0.0,
            length_steps: 1.0,
        }
    }
}

impl Hit {
    /// Stereo position: the mean of the note and track pans, exact (it was
    /// floored to the hundredth, which leaned every pan a little left).
    #[must_use]
    pub fn playback_pan(&self, track: &Track) -> f64 {
        (self.pan + track.pan) / 2.0
    }

    /// Playback-rate ratio of the note pitch plus the track pitch.
    ///
    /// Exact on purpose: a ratio floored to 0.01 would play
    /// every interval flat (+1 semitone: 1.0595 → 1.05, −15.5 cents; +7:
    /// 1.4983 → 1.49, −9.8 cents; octaves stay exact).
    #[must_use]
    pub fn playback_ratio(&self, track: &Track) -> f64 {
        semitone_ratio(self.pitch + track.transpose)
    }

    /// The hit with the velocity `groove` gives its step at `amount`, kept within 0–1.
    #[must_use]
    pub fn grooved(&self, groove: &Groove, amount: f64) -> Self {
        let delta = groove.velocity_delta(self.step, amount);
        Self { velocity: (self.velocity + delta).clamp(0.0, 1.0), ..self.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(step: i32, pitch: f64, pan: f64) -> Hit {
        Hit { source: Some(0), step, pitch, velocity: 0.8, pan, ..Hit::default() }
    }

    #[test]
    fn pan_is_the_exact_mean() {
        let track = Track { pan: 0.3, ..Track::default() };
        assert_eq!(note(0, 0.0, 0.0).playback_pan(&track), 0.15);
        assert!((note(0, 0.0, -0.33).playback_pan(&track) + 0.015).abs() < 1e-12, "not floored to -0.02");
        let left = Track { pan: -1.0, ..Track::default() };
        assert_eq!(note(0, 0.0, -1.0).playback_pan(&left), -1.0);
    }

    #[test]
    fn ratio_is_exact() {
        let track = Track { transpose: -12.0, ..Track::default() };
        assert_eq!(note(0, 0.0, 0.0).playback_ratio(&track), 0.5);
        let ratio = note(0, 13.0, 0.0).playback_ratio(&track);
        assert!((ratio - 2f64.powf(1.0 / 12.0)).abs() < 1e-12);
    }

    #[test]
    fn the_groove_accents_its_steps() {
        let accent = Groove::preset("Accent").unwrap();
        assert_eq!(note(0, 0.0, 0.0).grooved(&accent, 1.0).velocity, 1.0, "0.8 + 0.5, kept to 1");
        assert!((note(1, 0.0, 0.0).grooved(&accent, 0.5).velocity - 0.65).abs() < 1e-12);
        assert_eq!(note(1, 0.0, 0.0).grooved(&accent, 0.0).velocity, 0.8);
    }
}
