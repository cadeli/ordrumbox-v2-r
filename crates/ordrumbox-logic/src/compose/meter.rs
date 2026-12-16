//! The metrical weight of a step: how strong its place in the measure is.

/// The weight of the downbeat, the strongest step.
const DOWNBEAT: f64 = 1.0;
/// The weight of the beat in the middle of the measure (of an even count).
const MIDDLE_BEAT: f64 = 0.85;
/// The weight of a beat that is neither the downbeat nor the middle of the
/// measure: a step at least this strong is on a beat.
pub(super) const ON_BEAT: f64 = 0.7;
/// The weights of the subdivisions, by how many parts they cut the beat in:
/// the half, a third, a quarter, a sixth, an eighth.
const SUBDIVISIONS: [(usize, f64); 5] = [(2, 0.5), (3, 0.45), (4, 0.3), (6, 0.25), (8, 0.15)];
/// The weight of a finer or odder subdivision than [`SUBDIVISIONS`].
const OTHER_SUBDIVISION: f64 = 0.2;

/// Weight (0–1) of step `step` of a measure of `beat_count` beats of
/// `steps_per_beat` steps: the downbeat, the middle of the measure, the other
/// beats, then the subdivisions by how finely they cut the beat.
#[must_use]
pub fn metric_weight(step: usize, steps_per_beat: usize, beat_count: usize) -> f64 {
    let steps_per_beat = steps_per_beat.max(1);
    let (beat, within) = (step / steps_per_beat, step % steps_per_beat);
    if within == 0 {
        return if beat == 0 {
            DOWNBEAT
        } else if beat * 2 == beat_count {
            MIDDLE_BEAT
        } else {
            ON_BEAT
        };
    }
    let parts = steps_per_beat / gcd(within, steps_per_beat);
    SUBDIVISIONS.iter().find(|&&(count, _)| count == parts).map_or(OTHER_SUBDIVISION, |&(_, weight)| weight)
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The weights of every step of a measure (for the tests of the module and
/// of its siblings).
#[cfg(test)]
#[must_use]
pub(crate) fn measure_weights(steps_per_beat: usize, beat_count: usize) -> Vec<f64> {
    (0..steps_per_beat * beat_count).map(|s| metric_weight(s, steps_per_beat, beat_count)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_downbeat_leads_then_the_beats_then_the_subdivisions() {
        let w = measure_weights(4, 4);
        assert_eq!(w[0], 1.0);
        assert_eq!(w[8], 0.85);
        assert_eq!((w[4], w[12]), (0.7, 0.7));
        assert_eq!((w[2], w[1], w[3]), (0.5, 0.3, 0.3));
        let ternary = measure_weights(3, 4);
        assert_eq!((ternary[1], ternary[2]), (0.45, 0.45));
    }
}
