//! What a song's automation lanes do to its notes as they start: a transpose
//! lane sets their pitch, a groove lane how much of the groove the track plays
//! (its own or its pattern's; a swing in pairs of steps when it is straight),
//! a probability lane whether they play. A note takes the lanes' values on
//! its step; the track's own where they set nothing.

use std::borrow::Cow;

use crate::automation::{AutomationLane, AutomationTarget, lanes_value_at};
use crate::{Groove, Hit, Pattern, Rng, Track};

/// The steps of a swing pair: the grid a groove lane swings a straight track on.
const SWING_PAIR: i32 = 2;

/// `pattern` as a song with `lanes` expands it: a track with a probability
/// lane plays every note its own probability would, the lane then deciding
/// note by note ([`NoteLanes::plays`]); as it is without one.
#[must_use]
pub fn lane_pattern<'a>(lanes: &[AutomationLane], pattern: &'a Pattern) -> Cow<'a, Pattern> {
    let has_lane = |track: &Track| has_probability_lane(lanes, track);
    if !pattern.tracks.iter().any(has_lane) {
        return Cow::Borrowed(pattern);
    }
    let mut pattern = pattern.clone();
    for track in pattern.tracks.iter_mut().filter(|track| has_lane(track)) {
        track.probability = 1.0;
    }
    Cow::Owned(pattern)
}

/// Whether a lane of `lanes` sets the probability of `track`: then the
/// pattern plays all its notes ([`lane_pattern`]) and the lane draws each
/// ([`NoteLanes::at`]); both must agree, or a note is drawn twice or never.
fn has_probability_lane(lanes: &[AutomationLane], track: &Track) -> bool {
    lanes.iter().any(|lane| lane.plays_for(&track.name, AutomationTarget::Probability))
}

/// What the lanes set on a note of a track at a step, in their controls' units.
#[derive(Debug, Clone, Copy)]
pub struct NoteLanes {
    transpose: Option<f64>,
    /// The chance it plays: the lane's, or the track's (its LFO's when it
    /// has one) where it sets nothing; `None` when the track has neither a
    /// probability lane nor an LFO.
    probability: Option<f64>,
    /// The groove amount the lane sets.
    groove: Option<f64>,
}

impl NoteLanes {
    /// The lanes of `lanes` for `track`, at `step` of the song, which falls
    /// on transport tick `tick`.
    #[must_use]
    pub fn at(lanes: &[AutomationLane], track: &Track, step: u32, tick: u64) -> Self {
        let value = |target: AutomationTarget| {
            lanes_value_at(lanes, &track.name, target, step).map(|value| target.to_control(value))
        };
        let own_probability = || {
            track
                .lfo_probability(tick)
                .or_else(|| has_probability_lane(lanes, track).then(|| track.effective_probability()))
        };
        Self {
            transpose: value(AutomationTarget::Transpose),
            probability: value(AutomationTarget::Probability).or_else(own_probability),
            groove: value(AutomationTarget::Groove),
        }
    }

    /// Whether the note plays: drawn from `rng` with a probability lane or LFO, sure without one.
    pub fn plays(&self, rng: &mut Rng) -> bool {
        self.probability.is_none_or(|probability| rng.chance(probability))
    }

    /// `note` of `track` with the lanes' transpose in place of the track's and
    /// the velocity the groove it plays (`groove`, at its amount) gives its
    /// step at the lane's amount.
    #[must_use]
    pub fn apply(&self, note: &Hit, track: &Track, (groove, amount): (&Groove, f64)) -> Hit {
        let mut note = note.grooved(groove, self.groove.unwrap_or(amount));
        note.pitch += self.added_semitones(track);
        note
    }

    /// What the lanes' transpose adds to a pitch that `track`'s own is added
    /// to: the one takes the place of the other.
    #[must_use]
    pub fn added_semitones(&self, track: &Track) -> f64 {
        self.transpose.map_or(0.0, |transpose| transpose - track.transpose)
    }

    /// How late `note` plays, in beats, its track playing `groove` at its
    /// amount (its own or its pattern's). The lane's value is a groove
    /// amount: the groove at that amount, or a swing in pairs of steps when
    /// the groove is straight; without a lane, the groove's own amount.
    #[must_use]
    pub fn groove_beats(&self, note: &Hit, (groove, own_amount): (&Groove, f64)) -> f64 {
        match self.groove {
            Some(amount) if groove.is_straight() => Groove::swing(SWING_PAIR).timing_beats(note.step, amount),
            amount => groove.timing_beats(note.step, amount.unwrap_or(own_amount)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AutomationStroke;

    fn lane(instrument: &str, target: AutomationTarget, from: u32, value: f64) -> AutomationLane {
        let mut lane = AutomationLane::new(instrument, target);
        lane.paint(from, u32::MAX, AutomationStroke::Fill(Some(value)));
        lane
    }

    fn hit(step: i32, pitch: f64) -> Hit {
        Hit { source: Some(0), step, pitch, velocity: 0.8, ..Hit::default() }
    }

    #[test]
    fn a_probability_lane_leaves_the_draw_to_each_note() {
        let track = |name: &str| Track { name: name.into(), probability: 0.3, ..Track::default() };
        let pattern = Pattern { tracks: vec![track("KICK"), track("HAT")], ..Pattern::default() };
        assert!(matches!(lane_pattern(&[], &pattern), Cow::Borrowed(_)), "no lane: as it is");
        let lanes = [lane("HAT", AutomationTarget::Probability, 4, 0.0)];
        let expanded = lane_pattern(&lanes, &pattern);
        assert_eq!([expanded.tracks[0].probability, expanded.tracks[1].probability], [0.3, 1.0]);

        let mut rng = Rng::new(7);
        let hat = &pattern.tracks[1];
        assert!(!NoteLanes::at(&lanes, hat, 4, 0).plays(&mut rng), "the lane's 0");
        let mut before = rng.clone();
        assert!(NoteLanes::at(&lanes, &pattern.tracks[0], 4, 0).plays(&mut rng), "no lane: sure");
        assert_eq!(rng.next_u64(), before.next_u64(), "nothing drawn");
        assert_eq!(
            NoteLanes::at(&lanes, hat, 0, 0).probability,
            Some(0.3),
            "before the lane's first point: the track's"
        );

        // Its LFO, a square at 1 then at 0, in place of its own; the lane over both.
        let square = r#"{"sync":"1/1","min":1,"max":0,"type":"square"}"#;
        let lfo = crate::json::parse(square).unwrap().as_object().cloned();
        let hat = &Track { probability_lfo: lfo, ..hat.clone() };
        let half = u64::from(crate::steps::TICK) * 2;
        assert_eq!([0, half].map(|tick| NoteLanes::at(&lanes, hat, 0, tick).probability), [Some(1.0), Some(0.0)]);
        assert_eq!(NoteLanes::at(&lanes, hat, 4, 0).probability, Some(0.0), "the lane's");
        assert_eq!(NoteLanes::at(&[], hat, 4, 0).probability, Some(1.0), "the LFO alone");
    }

    #[test]
    fn transpose_and_groove_lanes_set_each_note() {
        let track = Track { name: "BASS".into(), transpose: 5.0, ..Track::default() };
        let lanes =
            [lane("BASS", AutomationTarget::Transpose, 8, 0.75), lane("BASS", AutomationTarget::Groove, 8, 0.25)];
        let straight = (&Groove::default(), 0.0);
        let before = NoteLanes::at(&lanes, &track, 7, 0);
        assert_eq!(before.apply(&hit(1, 2.0), &track, straight).pitch, 2.0, "the track's transpose kept");
        assert_eq!(before.groove_beats(&hit(1, 0.0), straight), 0.0, "a straight track");
        let after = NoteLanes::at(&lanes, &track, 8, 0);
        assert_eq!(after.apply(&hit(1, 2.0), &track, straight).pitch + track.transpose, 14.0, "+12 in place of +5");
        let swing = [0, 1, 2, 3].map(|step| after.groove_beats(&hit(step, 0.0), straight));
        assert_eq!(swing, [0.0, 0.25, 0.0, 0.25], "a straight track swung in pairs");
        let triplets = (&Groove::swing(3), 0.5);
        assert_eq!([1, 2, 4].map(|step| after.groove_beats(&hit(step, 0.0), triplets)), [0.25, 0.0, 0.25]);
    }
}
