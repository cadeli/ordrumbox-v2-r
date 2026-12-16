//! A decoded sample: one or two channels of `f32` at the file's sample rate.

/// The channels of a sample and its rate.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SampleBuffer {
    left: Vec<f32>,
    /// `None` for a mono sample.
    right: Option<Vec<f32>>,
    /// Frames per second the sample was recorded at.
    sample_rate: u32,
}

impl SampleBuffer {
    /// A mono buffer of `samples`.
    #[must_use]
    pub fn mono(samples: Vec<f32>, sample_rate: u32) -> Self {
        Self { left: samples, right: None, sample_rate }
    }

    /// A buffer of `left` and, for a stereo one, `right`.
    #[must_use]
    pub fn from_channels(left: Vec<f32>, right: Option<Vec<f32>>, sample_rate: u32) -> Self {
        Self { left, right, sample_rate }
    }

    /// The left channel, the only one of a mono sample.
    #[inline]
    #[must_use]
    pub fn left(&self) -> &[f32] {
        &self.left
    }

    /// The right channel, `None` for a mono sample.
    #[inline]
    #[must_use]
    pub fn right(&self) -> Option<&[f32]> {
        self.right.as_deref()
    }

    /// Frames per second the sample was recorded at.
    #[inline]
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Both channels, to change their samples in place.
    pub fn channels_mut(&mut self) -> (&mut [f32], Option<&mut [f32]>) {
        (&mut self.left, self.right.as_deref_mut())
    }

    /// The channels and the sample rate, taken apart.
    #[must_use]
    pub fn into_parts(self) -> (Vec<f32>, Option<Vec<f32>>, u32) {
        (self.left, self.right, self.sample_rate)
    }

    /// The number of frames, the length of each channel.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.left.len()
    }

    /// Whether the sample has a right channel of its own.
    #[must_use]
    pub fn is_stereo(&self) -> bool {
        self.right.is_some()
    }

    /// The duration, seconds (0 at a rate of 0).
    #[must_use]
    pub fn seconds(&self) -> f64 {
        if self.sample_rate == 0 { 0.0 } else { self.frames() as f64 / f64::from(self.sample_rate) }
    }

    /// The zero crossing nearest to `seconds`, within `window` seconds either
    /// side, in seconds: the frame where the signal (both channels summed)
    /// changes sign or is 0. `seconds` itself when there is none in reach, so
    /// that a point set there does not click as little as it can.
    #[must_use]
    pub fn nearest_zero_crossing(&self, seconds: f64, window: f64) -> f64 {
        let rate = f64::from(self.sample_rate);
        if rate <= 0.0 || self.frames() < 2 || !seconds.is_finite() {
            return seconds;
        }
        let level = |i: usize| self.left[i] + self.right.as_ref().map_or(0.0, |r| r.get(i).copied().unwrap_or(0.0));
        let last = self.frames() - 1;
        // Whole frames, within the buffer: the casts only drop fractions.
        let center = (seconds * rate).round().clamp(0.0, last as f64) as usize;
        let reach = (window.max(0.0) * rate).round() as usize;
        let crosses = |i: usize| i >= 1 && (level(i) == 0.0 || (level(i - 1) < 0.0) != (level(i) < 0.0));
        (0..=reach)
            .flat_map(|d| [center.checked_sub(d), center.checked_add(d).filter(|&i| i <= last)])
            .flatten()
            .find(|&i| crosses(i))
            .map_or(seconds, |i| i as f64 / rate)
    }
}

/// The value of `channel` at a fractional frame position, 4-point cubic
/// (Catmull-Rom) interpolation; silence outside the channel.
#[inline]
pub(crate) fn cubic_read(channel: &[f32], position: f64) -> f32 {
    let index = position.floor();
    let frac = (position - index) as f32;
    // Saturating: a position far out of the buffer reads silence.
    let first = (index as i64).saturating_sub(1);
    let [y0, y1, y2, y3] = match usize::try_from(first).map(|first| channel.get(first..first.saturating_add(4))) {
        // Inside the buffer, the four points in one slice.
        Ok(Some(&[y0, y1, y2, y3])) => [y0, y1, y2, y3],
        // At its edges (or before it), silence where there is no frame.
        _ => std::array::from_fn(|offset| {
            let i = first.saturating_add(offset as i64);
            usize::try_from(i).map_or(0.0, |i| channel.get(i).copied().unwrap_or(0.0))
        }),
    };
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * frac + c2) * frac + c1) * frac + y1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_zero_crossing_is_found_within_reach() {
        // Positive up to frame 9, negative from 10 on, at 1000 frames a second.
        let samples: Vec<f32> = (0..30).map(|i| if i < 10 { 0.5 } else { -0.5 }).collect();
        let buffer = SampleBuffer::mono(samples, 1000);
        assert_eq!(buffer.nearest_zero_crossing(0.012, 0.005), 0.010, "two frames before");
        assert_eq!(buffer.nearest_zero_crossing(0.020, 0.005), 0.020, "none in reach: where it was");
        assert_eq!(buffer.nearest_zero_crossing(0.5, 0.005), 0.5, "past the end: where it was");
        assert_eq!(buffer.seconds(), 0.03);
        // A silent frame counts as a crossing.
        let buffer = SampleBuffer::mono(vec![0.3, 0.3, 0.0, 0.3, 0.3], 1000);
        assert_eq!(buffer.nearest_zero_crossing(0.003, 0.002), 0.002);
    }

    #[test]
    fn cubic_read_hits_the_samples_and_stays_smooth() {
        let line = [0.0, 1.0, 2.0, 3.0, 4.0];
        assert_eq!(cubic_read(&line, 2.0), 2.0);
        assert!((cubic_read(&line, 2.5) - 2.5).abs() < 1e-6);
        assert_eq!(cubic_read(&line, 10.0), 0.0);
        assert_eq!(cubic_read(&line, -3.0), 0.0);
        assert_eq!(cubic_read(&line, f64::MAX), 0.0);
        assert_eq!(cubic_read(&line, f64::MIN), 0.0);
        // Catmull-Rom's tangents are exact for a parabola, so between frames
        // that have their four points it draws the parabola itself.
        let parabola: Vec<f32> = (0..6_u8).map(|i| f32::from(i * i)).collect();
        for tenth in 10..40 {
            let position = f64::from(tenth) / 10.0;
            let exact = (position * position) as f32;
            assert!((cubic_read(&parabola, position) - exact).abs() < 1e-4, "{position}");
        }
        // No step at a frame, the edges included, where silence takes over.
        for frame in -1..=6_i32 {
            let at = f64::from(frame);
            let (before, after) = (cubic_read(&parabola, at - 1e-9), cubic_read(&parabola, at));
            assert!((before - after).abs() < 1e-4, "{frame}: {before} then {after}");
        }
    }
}
