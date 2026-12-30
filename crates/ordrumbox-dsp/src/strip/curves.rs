//! The waveshaping curves of a strip: the saturation's, and the
//! anti-aliased ones of the hard clipper and of the folder.

/// Bias of the tape saturation: the curve is asymmetric (even harmonics).
const TAPE_BIAS: f64 = 0.25;
/// `TAPE_BIAS.tanh()`, written out: `tanh` is not a `const fn` (a test checks it).
const TAPE_BIAS_TANH: f64 = 0.244_918_662_403_709_13;
/// The tape curve's slope at 0, which it is divided by for a unity slope.
const TAPE_SLOPE: f64 = 1.0 - TAPE_BIAS_TANH * TAPE_BIAS_TANH;
/// Below this step between two samples, the anti-aliasing takes the curve at
/// their midpoint (the divided difference would lose precision).
const ADAA_EPSILON: f64 = 1e-6;

/// The curve of the saturation, which a strip's `saturation_type` codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saturation {
    Tanh,
    HardClip,
    /// An asymmetric tanh.
    Tape,
    /// A triode's: one side rounds early, the other later and harder.
    Tube,
    /// A wavefolder: past its peak the signal comes back down, and again.
    Fold,
}

impl Saturation {
    /// Its code: 0, 1, 2… in the order of the variants.
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The curve a `saturation_type` setting stands for: the nearest code,
    /// the fold above the last (NaN is the fold).
    #[must_use]
    pub fn from_setting(setting: f64) -> Self {
        if setting < 0.5 {
            Self::Tanh
        } else if setting < 1.5 {
            Self::HardClip
        } else if setting < 2.5 {
            Self::Tape
        } else if setting < 3.5 {
            Self::Tube
        } else {
            Self::Fold
        }
    }

    /// The curve at `x`: 0 at 0, of unity slope there.
    #[inline]
    pub(super) fn apply(self, x: f64) -> f64 {
        match self {
            Self::Tanh => x.tanh(),
            Self::HardClip => x.clamp(-1.0, 1.0),
            // Biased and re-centred (0 stays 0), unity slope at 0.
            Self::Tape => ((x + TAPE_BIAS).tanh() - TAPE_BIAS_TANH) / TAPE_SLOPE,
            Self::Tube if x > 0.0 => x / (1.0 + x),
            Self::Tube => x.tanh(),
            Self::Fold => x.sin(),
        }
    }
}

/// First-order antiderivative anti-aliasing (ADAA) of a `curve`: its mean
/// over the segment from `prev` to `x`, by its `antiderivative`, which cuts
/// the aliasing of the plain curve at the cost of half a sample of delay.
#[inline]
fn adaa(x: f64, prev: f64, curve: impl Fn(f64) -> f64, antiderivative: impl Fn(f64) -> f64) -> f64 {
    let dx = x - prev;
    if dx.abs() < ADAA_EPSILON { curve(0.5 * (x + prev)) } else { (antiderivative(x) - antiderivative(prev)) / dx }
}

/// Antiderivative of the hard clip at ±1.
#[inline]
fn clip_antiderivative(x: f64) -> f64 {
    if x.abs() <= 1.0 { 0.5 * x * x } else { x.abs() - 0.5 }
}

/// Hard clip at ±1, anti-aliased ([`adaa`]).
#[inline]
pub(super) fn clip_adaa(x: f64, prev: f64) -> f64 {
    adaa(x, prev, |x| x.clamp(-1.0, 1.0), clip_antiderivative)
}

/// The fold ([`Saturation::Fold`]), anti-aliased ([`adaa`]).
#[inline]
pub(super) fn fold_adaa(x: f64, prev: f64) -> f64 {
    adaa(x, prev, f64::sin, |x| -x.cos())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tape_bias_is_written_out_right() {
        assert!((TAPE_BIAS_TANH - TAPE_BIAS.tanh()).abs() <= f64::EPSILON);
    }

    /// Every curve, in the order of their codes.
    const ALL: [Saturation; 5] =
        [Saturation::Tanh, Saturation::HardClip, Saturation::Tape, Saturation::Tube, Saturation::Fold];

    #[test]
    fn each_curve_has_its_code_keeps_silence_and_starts_at_unity_slope() {
        for (code, curve) in ALL.into_iter().enumerate() {
            assert_eq!(usize::from(curve.code()), code);
            assert_eq!(Saturation::from_setting(code as f64), curve);
            assert_eq!(curve.apply(0.0), 0.0, "{curve:?}");
            for x in [-1e-5, 1e-5] {
                assert!((curve.apply(x) / x - 1.0).abs() < 1e-4, "{curve:?}");
            }
        }
    }

    #[test]
    fn the_tape_and_the_tube_bend_one_side_more() {
        for curve in [Saturation::Tape, Saturation::Tube] {
            let (up, down) = (curve.apply(2.0), curve.apply(-2.0));
            assert!(up > 0.0 && down < 0.0 && (up + down).abs() > 0.05, "{curve:?}: {up} {down}");
        }
    }

    #[test]
    fn the_anti_aliased_curves_hold_a_constant() {
        for x in [-3.0, -0.4, 0.0, 0.9, 5.0] {
            assert_eq!(clip_adaa(x, x), Saturation::HardClip.apply(x));
            assert_eq!(fold_adaa(x, x), Saturation::Fold.apply(x));
        }
    }

    #[test]
    fn the_tube_goes_up_to_1_and_never_past_it() {
        let read = [0.25, 1.0, 3.0].map(|x| Saturation::Tube.apply(x));
        assert_eq!(read, [0.2, 0.5, 0.75]);
    }

    #[test]
    fn the_anti_aliased_clip_is_the_mean_of_the_clip_between_two_samples() {
        // Under the ceiling, the middle of the two; from -1 to 3, half of the way up to it then flat.
        for (x, prev, mean) in [(0.8, 0.2, 0.5), (-0.6, 0.2, -0.2), (3.0, -1.0, 0.5)] {
            assert!((clip_adaa(x, prev) - mean).abs() < 1e-12, "{prev} to {x}: {}", clip_adaa(x, prev));
        }
    }
}
