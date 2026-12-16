//! The waveshaping curves of a strip: the saturation's, and the hard
//! clipper's anti-aliased clip.

/// Bias of the tape saturation: the curve is asymmetric (even harmonics).
const TAPE_BIAS: f64 = 0.25;
/// `TAPE_BIAS.tanh()`, written out: `tanh` is not a `const fn` (a test checks it).
const TAPE_BIAS_TANH: f64 = 0.244_918_662_403_709_13;
/// The tape curve's slope at 0, which it is divided by for a unity slope.
const TAPE_SLOPE: f64 = 1.0 - TAPE_BIAS_TANH * TAPE_BIAS_TANH;
/// Below this step between two samples, the clipper's anti-aliasing takes
/// the clip of their midpoint (the divided difference would lose precision).
const CLIP_ADAA_EPSILON: f64 = 1e-6;

/// The curve of the saturation, which a strip's `saturation_type` codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saturation {
    Tanh,
    HardClip,
    /// An asymmetric tanh.
    Tape,
}

impl Saturation {
    /// Its code: 0, 1, 2 in the order of the variants.
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The curve a `saturation_type` setting stands for: the nearest code,
    /// the tape above the last (NaN is the tape).
    #[must_use]
    pub fn from_setting(setting: f64) -> Self {
        if setting < 0.5 {
            Self::Tanh
        } else if setting < 1.5 {
            Self::HardClip
        } else {
            Self::Tape
        }
    }
}

/// The saturation of one sample: drive, waveshape, dry/wet, output gain.
///
/// The `match` runs for every sample: the curve of a block never changes, so
/// the branch is always the same one, and a loop per curve would triple the
/// strip's loop.
#[inline]
pub(super) fn shape(x: f64, drive: f64, curve: Saturation, mix: f64, out: f64) -> f64 {
    if mix <= 0.0 {
        return x;
    }
    let d = x * drive;
    let s = match curve {
        Saturation::Tanh => d.tanh(),
        Saturation::HardClip => d.clamp(-1.0, 1.0),
        Saturation::Tape => {
            // Biased and re-centred (0 stays 0), unity slope at 0.
            ((d + TAPE_BIAS).tanh() - TAPE_BIAS_TANH) / TAPE_SLOPE
        }
    };
    (x * (1.0 - mix) + s * mix) * out
}

/// Antiderivative of the hard clip at ±1.
#[inline]
pub(super) fn clip_antiderivative(x: f64) -> f64 {
    if x.abs() <= 1.0 { 0.5 * x * x } else { x.abs() - 0.5 }
}

/// Hard clip at ±1 with first-order antiderivative anti-aliasing (ADAA):
/// the clip's mean over the segment from `prev` to `x`, which cuts the
/// aliasing of a plain clip, at the cost of half a sample of delay.
#[inline]
pub(super) fn clip_adaa(x: f64, prev: f64) -> f64 {
    let dx = x - prev;
    if dx.abs() < CLIP_ADAA_EPSILON {
        (0.5 * (x + prev)).clamp(-1.0, 1.0)
    } else {
        (clip_antiderivative(x) - clip_antiderivative(prev)) / dx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tape_bias_is_written_out_right() {
        assert!((TAPE_BIAS_TANH - TAPE_BIAS.tanh()).abs() <= f64::EPSILON);
    }

    #[test]
    fn tape_saturation_keeps_silence_and_bends_one_side_more() {
        assert_eq!(shape(0.0, 4.0, Saturation::Tape, 1.0, 1.0), 0.0);
        let (up, down) = (shape(0.5, 4.0, Saturation::Tape, 1.0, 1.0), shape(-0.5, 4.0, Saturation::Tape, 1.0, 1.0));
        assert!(up > 0.0 && down < 0.0 && (up + down).abs() > 0.05, "{up} {down}");
    }
}
