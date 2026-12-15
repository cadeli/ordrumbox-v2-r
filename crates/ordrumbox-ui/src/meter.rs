//! How the meters fall between two frames drawn: by the time elapsed, so
//! they fall as fast at 120 frames a second as at 60.

use std::time::Duration;

/// The time the falls are given for: a frame at 60 Hz.
pub const REFERENCE_FRAME: Duration = Duration::from_micros(16_667);
/// What a level meter keeps of its level over a reference frame.
const LEVEL_KEPT: f32 = 0.88;

/// `elapsed`, in reference frames.
#[must_use]
pub fn frames(elapsed: Duration) -> f32 {
    // A frame's time: well within `f32`.
    (elapsed.as_secs_f64() / REFERENCE_FRAME.as_secs_f64()) as f32
}

/// A meter's level after `elapsed`: what it keeps of `level`, or `peak`,
/// the loudest heard since, if higher.
#[must_use]
pub fn fall(level: f32, peak: f32, elapsed: Duration) -> f32 {
    (level * LEVEL_KEPT.powf(frames(elapsed))).max(peak)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_falls_as_far_in_two_half_frames_as_in_one_frame() {
        let half = REFERENCE_FRAME / 2;
        let twice = fall(fall(1.0, 0.0, half), 0.0, half);
        let once = fall(1.0, 0.0, REFERENCE_FRAME);
        assert!((twice - once).abs() < 1e-6, "{twice} {once}");
        assert!((once - LEVEL_KEPT).abs() < 1e-4, "{once}");
        assert_eq!(fall(0.2, 0.5, REFERENCE_FRAME), 0.5, "a peak heard lifts it");
    }
}
