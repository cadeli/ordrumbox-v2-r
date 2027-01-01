//! The drive run at a multiple of the sample rate: a clipper makes harmonics
//! past half the rate, which come back down as tones foreign to the note
//! (aliasing); made at a higher rate, they are filtered out on the way back.
//! The rate is doubled and halved by half-band filters, two chains of
//! allpass sections each (polyphase IIR): flat up to 20 kHz at 48 kHz, 75 dB
//! down from 28 kHz, and a few samples late.

use crate::denormal::flush_finite;

/// The sections of the filter between the sample rate and twice it: steep, as
/// what it takes off starts right over what it keeps.
const STEEP: [f64; 6] = [0.068204076045, 0.240270357972, 0.448676235926, 0.641122367146, 0.79999756369, 0.934482235535];
/// The sections of the filter between twice the sample rate and four times it,
/// which has an octave to fall by 59 dB.
const GENTLE: [f64; 3] = [0.111491078953, 0.390847887339, 0.765204506413];
/// The output rate from which the drive runs at it: its aliasing falls out of hearing by itself.
const ENOUGH_HZ: f64 = 80_000.0;

/// The samples between two flushes of the filters: counted, not left to the
/// end of a block, or the size of the blocks would change the last bits of
/// the sound. A state falls far less than from [`crate::denormal::FLUSH`] to
/// a denormal in as many.
pub(super) const FLUSH_EVERY: u8 = 64;

/// Whether the drive gains from a higher rate than `sample_rate`.
pub(super) fn is_useful(sample_rate: f64) -> bool {
    sample_rate < ENOUGH_HZ
}

/// A half-band filter of `N` sections, one way (up or down).
#[derive(Debug, Clone, Copy)]
struct HalfBand<const N: usize> {
    /// The last input and output of each section.
    inputs: [f64; N],
    outputs: [f64; N],
}

impl<const N: usize> Default for HalfBand<N> {
    fn default() -> Self {
        Self { inputs: [0.0; N], outputs: [0.0; N] }
    }
}

impl<const N: usize> HalfBand<N> {
    /// `pair` through the two chains: the even sections take the first, the odd ones the second.
    #[inline]
    fn chains(&mut self, sections: &[f64; N], mut pair: [f64; 2]) -> [f64; 2] {
        for (i, ((last_in, last_out), section)) in
            self.inputs.iter_mut().zip(&mut self.outputs).zip(sections).enumerate()
        {
            let x = pair[i & 1];
            let y = section * (x - *last_out) + *last_in;
            (*last_in, *last_out) = (x, y);
            pair[i & 1] = y;
        }
        pair
    }

    /// The two samples `x` makes at twice the rate.
    #[inline]
    fn up(&mut self, sections: &[f64; N], x: f64) -> [f64; 2] {
        self.chains(sections, [x, x])
    }

    /// The sample `pair` makes at half the rate.
    #[inline]
    fn down(&mut self, sections: &[f64; N], [first, second]: [f64; 2]) -> f64 {
        let [even, odd] = self.chains(sections, [second, first]);
        (even + odd) * 0.5
    }

    fn flush(&mut self) {
        self.inputs.iter_mut().chain(&mut self.outputs).for_each(flush_finite);
    }
}

/// A curve run at twice the sample rate.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Twice {
    up: HalfBand<6>,
    down: HalfBand<6>,
}

impl Twice {
    /// `x` through `curve`, which takes the two samples of the higher rate in order.
    #[inline]
    pub(super) fn apply(&mut self, x: f64, mut curve: impl FnMut(f64) -> f64) -> f64 {
        let [first, second] = self.up.up(&STEEP, x);
        let shaped = [curve(first), curve(second)];
        self.down.down(&STEEP, shaped)
    }

    pub(super) fn flush(&mut self) {
        self.up.flush();
        self.down.flush();
    }
}

/// What the higher rates of the drive remember of one channel: its first
/// stage, which pushes hard, runs at four times the sample rate, its second,
/// lighter, at twice.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Oversampler {
    pre: Twice,
    pre_up: HalfBand<3>,
    pre_down: HalfBand<3>,
    post: Twice,
    /// Samples since the last flush.
    since_flush: u8,
}

impl Oversampler {
    /// `x` through `curve` at four times the sample rate.
    #[inline]
    pub(super) fn pre(&mut self, x: f64, curve: impl Fn(f64) -> f64) -> f64 {
        self.since_flush += 1;
        if self.since_flush == FLUSH_EVERY {
            self.flush();
        }
        let Self { pre, pre_up, pre_down, .. } = self;
        pre.apply(x, |x| pre_down.down(&GENTLE, pre_up.up(&GENTLE, x).map(&curve)))
    }

    /// `x` through `curve` at twice the sample rate.
    #[inline]
    pub(super) fn post(&mut self, x: f64, curve: impl Fn(f64) -> f64) -> f64 {
        self.post.apply(x, curve)
    }

    /// Zero what has faded to nothing.
    fn flush(&mut self) {
        self.since_flush = 0;
        self.pre.flush();
        self.pre_up.flush();
        self.pre_down.flush();
        self.post.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// The level of a sine of `hz` through both stages with no curve, against its own, dB.
    fn gain_db(hz: f64) -> f64 {
        let mut oversampler = Oversampler::default();
        let (mut before, mut after) = (0.0, 0.0);
        for i in 0..24_000 {
            let x = (std::f64::consts::TAU * hz * f64::from(i) / RATE).sin();
            let driven = oversampler.pre(x, |x| x);
            let y = oversampler.post(driven, |x| x);
            if i >= 2_400 {
                before += x * x;
                after += y * y;
            }
        }
        10.0 * (after / before).log10()
    }

    #[test]
    fn a_higher_rate_alone_leaves_the_sound_as_it_is() {
        for hz in [50.0, 1_000.0, 10_000.0, 20_000.0] {
            assert!(gain_db(hz).abs() < 0.05, "{hz} Hz: {} dB", gain_db(hz));
        }
    }

    #[test]
    fn a_bad_sample_is_forgotten() {
        let mut oversampler = Oversampler::default();
        oversampler.pre(f64::NAN, |x| x);
        oversampler.post(f64::NAN, |x| x);
        oversampler.flush();
        assert_eq!((oversampler.pre(0.0, |x| x), oversampler.post(0.0, |x| x)), (0.0, 0.0));
    }
}
