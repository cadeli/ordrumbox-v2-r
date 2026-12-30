//! LFO and oscillator waveforms.
// audit: allow(duplicates): `Wave` and `wave` are also in `ordrumbox_core::lfo`, under the same
// names: `core` and `dsp` share no crate (AGENTS.md, "Reuse").

use std::f64::consts::TAU;

/// The names of the waveforms, in the order of [`Wave::ALL`].
pub const WAVE_NAMES: [&str; 19] = [
    "sine", "triangle", "sawtooth", "square", "random", "fold", "warp", "skew", "vowel", "organ", "resonant", "metal",
    "digital", "hardsync", "crash", "cowbell", "tom", "hitom", "ride",
];
/// The names of the waveforms an LFO plays, in the order of [`Wave::LFO`]:
/// the first ones of [`WAVE_NAMES`].
pub const LFO_WAVE_NAMES: [&str; 5] = ["sine", "triangle", "sawtooth", "square", "random"];

/// The width a wave that has one is drawn and played at when nothing sets
/// it (an LFO, a picture): the middle of the cycle.
pub const MIDDLE_WIDTH: f64 = 0.5;
/// How far a fold drives its sine at the widest width: the sine's peak
/// reaches `1 + FOLD_DRIVE * width` times the fold's threshold. Past about
/// 4, a high note's folds alias.
const FOLD_DRIVE: f64 = 4.0;

/// A waveform of an oscillator or an LFO.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Wave {
    #[default]
    Sine,
    Triangle,
    Sawtooth,
    Square,
    /// One random value per cycle.
    Random,
    /// A sine folded back into its range: the wider, the more folds and
    /// the brighter (a west-coast wavefolder).
    Fold,
    /// A sine read at a bent phase: the first half of its cycle over `width`
    /// of it, the second over the rest (phase distortion). A half is the
    /// sine; narrower is brighter, towards a sawtooth.
    Warp,
    /// A triangle rising for `width` of its cycle and falling for the rest:
    /// a half is the triangle, the ends a sawtooth.
    Skew,
    /// The wavetables, read at the position the width sets (the first frame
    /// at the narrowest): a voice singing a, e, i, o and u in turn.
    Vowel,
    /// Drawbar organ registrations, from a flute to the full organ.
    Organ,
    /// A sawtooth through a resonant lowpass that opens along the table.
    Resonant,
    /// Sparse partials far apart, as a bell's, the high ones coming in.
    Metal,
    /// A sine held in steps of phase and of level, coarser along the table.
    Digital,
    /// A sawtooth hard-synced to the cycle, its own pitch rising along the table.
    HardSync,
    /// The wavetables made from recorded kit samples, the table following
    /// the sound from its attack to its end: a crash cymbal,
    Crash,
    /// a cowbell,
    Cowbell,
    /// a tom,
    Tom,
    /// a high tom,
    HiTom,
    /// and a ride cymbal.
    Ride,
}

impl Wave {
    /// Every waveform, each at its code.
    pub const ALL: [Self; 19] = [
        Self::Sine,
        Self::Triangle,
        Self::Sawtooth,
        Self::Square,
        Self::Random,
        Self::Fold,
        Self::Warp,
        Self::Skew,
        Self::Vowel,
        Self::Organ,
        Self::Resonant,
        Self::Metal,
        Self::Digital,
        Self::HardSync,
        Self::Crash,
        Self::Cowbell,
        Self::Tom,
        Self::HiTom,
        Self::Ride,
    ];
    /// The waveforms an LFO plays, each at its code. An LFO reads no width:
    /// its square is even.
    pub const LFO: [Self; 5] = [Self::Sine, Self::Triangle, Self::Sawtooth, Self::Square, Self::Random];

    /// The wave named `name` in [`WAVE_NAMES`].
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        WAVE_NAMES.iter().position(|&n| n == name).map(|code| Self::ALL[code])
    }

    /// Whether an oscillator playing it reads its width: the square's pulse,
    /// the fold's drive, the warp's bend, the skew's rise and the wavetables'
    /// position.
    #[must_use]
    pub const fn has_width(self) -> bool {
        !matches!(self, Self::Sine | Self::Triangle | Self::Sawtooth | Self::Random)
    }

    /// Its code: its place in [`Self::ALL`] and [`WAVE_NAMES`].
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// Where a fold of `width` reads the sine for a sine value `x` (-1 to 1),
/// in cycles: the sine of the result is the folded value.
#[inline]
#[must_use]
pub fn fold_phase(x: f64, width: f64) -> f64 {
    x * (1.0 + FOLD_DRIVE * width) * 0.25
}

/// The phase (0–1) a warp of `width` reads the sine at, for `phase` (0–1):
/// the first half cycle over `width` of the cycle, the second over the rest.
#[inline]
#[must_use]
pub fn warp_phase(phase: f64, width: f64) -> f64 {
    if phase < width { 0.5 * phase / width } else { 0.5 + 0.5 * (phase - width) / (1.0 - width) }
}

/// A skewed triangle at `phase` (0–1): from 0 it rises to 1, falls to -1
/// and comes back to 0, rising for `width` of the cycle. A half is the
/// triangle of the oscillators.
#[inline]
#[must_use]
pub fn skew(phase: f64, width: f64) -> f64 {
    // From the trough, a quarter cycle before the start of the triangle.
    let from_trough = (phase + width * 0.5) % 1.0;
    if from_trough < width {
        from_trough / width * 2.0 - 1.0
    } else {
        1.0 - (from_trough - width) / (1.0 - width) * 2.0
    }
}

/// Value at `phase` (in cycles, not wrapped). Every shape is read a quarter
/// cycle late, so the sine, the triangle and the square start at -1. Values
/// are in [-1, 1]. `random` holds one value per cycle; the square is even;
/// the fold, the warp and the skew play at [`MIDDLE_WIDTH`]; the wavetables,
/// which an LFO never plays, play the sine.
#[inline]
#[must_use]
pub fn wave(phase: f64, wave: Wave) -> f64 {
    let p = (phase - 0.25) - (phase - 0.25).floor();
    match wave {
        Wave::Sine => (TAU * p).sin(),
        Wave::Triangle => triangle(p),
        Wave::Sawtooth => p * 2.0 - 1.0,
        Wave::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Wave::Random => sample_and_hold(phase.floor()),
        Wave::Fold => (TAU * fold_phase((TAU * p).sin(), MIDDLE_WIDTH)).sin(),
        Wave::Warp => (TAU * warp_phase(p, MIDDLE_WIDTH)).sin(),
        Wave::Skew => skew(p, MIDDLE_WIDTH),
        Wave::Vowel
        | Wave::Organ
        | Wave::Resonant
        | Wave::Metal
        | Wave::Digital
        | Wave::HardSync
        | Wave::Crash
        | Wave::Cowbell
        | Wave::Tom
        | Wave::HiTom
        | Wave::Ride => (TAU * p).sin(),
    }
}

/// The triangle wave at `phase` (0–1).
#[inline]
pub(crate) fn triangle(phase: f64) -> f64 {
    if phase < 0.25 {
        phase * 4.0
    } else if phase < 0.75 {
        2.0 - phase * 4.0
    } else {
        phase * 4.0 - 4.0
    }
}

/// Deterministic pseudo-random value in [-1, 1) for cycle index `cycle`: the
/// splitmix64 finalizer of the integer cycle (saturated to i64; NaN is cycle 0),
/// its top 32 bits scaled to the range.
#[must_use]
pub fn sample_and_hold(cycle: f64) -> f64 {
    // `as` saturates and maps NaN to 0; the cast to u64 keeps the bits.
    let mut x = (cycle as i64) as u64;
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    f64::from((x >> 32) as u32) / 2_147_483_648.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes() {
        assert!((wave(0.0, Wave::Sine) + 1.0).abs() < 1e-12);
        assert_eq!([wave(0.0, Wave::Sawtooth), wave(0.0, Wave::Square)], [0.5, -1.0]);
        assert!((wave(0.5, Wave::Sine) - 1.0).abs() < 1e-12);
        assert_eq!(
            [
                wave(0.0, Wave::Triangle),
                wave(0.25, Wave::Triangle),
                wave(0.5, Wave::Triangle),
                wave(0.75, Wave::Triangle)
            ],
            [-1.0, 0.0, 1.0, 0.0]
        );
        assert_eq!(wave(0.3, Wave::Random), wave(0.9, Wave::Random));
        assert_ne!(wave(0.3, Wave::Random), wave(1.3, Wave::Random));
        for (code, wave) in Wave::ALL.iter().enumerate() {
            assert_eq!(usize::from(wave.code()), code);
        }
    }

    #[test]
    fn an_lfo_plays_the_first_waves_under_their_names() {
        assert_eq!(Wave::ALL[..Wave::LFO.len()], Wave::LFO);
        assert_eq!(WAVE_NAMES[..LFO_WAVE_NAMES.len()], LFO_WAVE_NAMES);
    }

    #[test]
    fn the_shaped_waves_are_the_sine_and_the_triangle_at_their_middle() {
        let phases = (0..100).map(|i| f64::from(i) / 100.0);
        for p in phases.clone() {
            let triangle = if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            };
            assert!((skew(p, MIDDLE_WIDTH) - triangle).abs() < 1e-12, "skew at {p}");
            assert!((warp_phase(p, MIDDLE_WIDTH) - p).abs() < 1e-12, "warp at {p}");
        }
        // Narrow or wide, every shape starts at 0, stays in [-1, 1] and
        // reaches both ends; a skew peaks at half its width.
        for width in [0.02, 0.1, 0.5, 0.9, 0.98] {
            let skews: Vec<f64> = phases.clone().map(|p| skew(p, width)).collect();
            assert_eq!(skew(0.0, width), 0.0);
            assert!((skew(width * 0.5, width) - 1.0).abs() < 1e-12, "{width}");
            assert!(skews.iter().all(|v| (-1.0..=1.0).contains(v)), "{width}");
            let warped: Vec<f64> = phases.clone().map(|p| warp_phase(p, width)).collect();
            assert!(warped.windows(2).all(|w| w[0] < w[1] && (0.0..1.0).contains(&w[1])), "{width}");
            assert!((warp_phase(width, width) - 0.5).abs() < 1e-12);
        }
    }

    #[test]
    fn a_fold_folds_more_as_its_width_grows() {
        // How far the folded sine travels over a cycle: 4 for the sine,
        // more with each fold.
        let travel = |width: f64| {
            let values: Vec<f64> =
                (0..=1000).map(|i| (TAU * fold_phase((TAU * f64::from(i) / 1000.0).sin(), width)).sin()).collect();
            values.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>()
        };
        let travels = [0.02, 0.25, 0.5, 0.75, 0.98].map(travel);
        assert!(travels[0] < 4.2, "hardly folded at the narrowest: {travels:?}");
        assert!(travels.windows(2).all(|w| w[0] < w[1]), "{travels:?}");
        let peak = (0..100).map(|i| wave(f64::from(i) / 100.0, Wave::Fold).abs()).fold(0.0, f64::max);
        assert!(peak > 0.99 && peak <= 1.0, "folded, it still reaches both ends: {peak}");
    }

    #[test]
    fn sample_and_hold_holds_and_spreads() {
        assert_eq!(sample_and_hold(3.0), sample_and_hold(3.0));
        assert_eq!(sample_and_hold(f64::NAN), sample_and_hold(0.0));
        let values: Vec<f64> = (-500..500).map(|c| sample_and_hold(f64::from(c))).collect();
        assert!(values.iter().all(|v| (-1.0..1.0).contains(v)));
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        assert!(mean.abs() < 0.1, "mean {mean}");
        assert!(values.windows(2).all(|w| w[0] != w[1]));
    }
}
