//! The memories of a strip's reverb and delay: Freeverb's comb and allpass
//! filters, a delay line read between samples, and the first-order allpass
//! a spring's dispersion is made of.

use crate::denormal::flush;

/// A circular buffer of samples: the slot at `index` holds the oldest, and
/// is the one written next.
#[derive(Debug, Clone)]
struct Ring {
    samples: Vec<f32>,
    index: usize,
}

impl Ring {
    fn new(len: usize) -> Self {
        Self { samples: vec![0.0; len], index: 0 }
    }

    /// Silence.
    fn clear(&mut self) {
        self.samples.fill(0.0);
    }

    /// The oldest sample, the one [`Ring::push`] writes over.
    #[inline]
    fn oldest(&self) -> f64 {
        f64::from(self.samples[self.index])
    }

    /// Write `value` over the oldest sample, and move on to the next slot.
    #[inline]
    fn push(&mut self, value: f64) {
        self.samples[self.index] = value as f32;
        self.index += 1;
        if self.index >= self.samples.len() {
            self.index = 0;
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Comb {
    ring: Ring,
    store: f64,
}

impl Comb {
    pub(super) fn new(len: usize) -> Self {
        Self { ring: Ring::new(len), store: 0.0 }
    }

    /// Forget the sound held.
    pub(super) fn clear(&mut self) {
        self.ring.clear();
        self.store = 0.0;
    }

    /// Whether its feedback is a finite number: once it reads one that is
    /// not, it never is again.
    pub(super) fn is_finite(&self) -> bool {
        self.store.is_finite()
    }

    /// Frames the comb holds.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.ring.samples.len()
    }

    /// One sample through the comb: its feedback low-passed, `damping` of
    /// the stored value kept and `undamped` (`1 - damping`) of the new one taken.
    #[inline]
    pub(super) fn process(&mut self, input: f64, damping: f64, undamped: f64, feedback: f64) -> f64 {
        let out = self.ring.oldest();
        self.store = out * undamped + self.store * damping;
        flush(&mut self.store);
        let mut write = input + self.store * feedback;
        flush(&mut write);
        self.ring.push(write);
        out
    }
}

/// Feedback of Freeverb's allpass filters.
const ALLPASS_FEEDBACK: f64 = 0.5;

#[derive(Debug, Clone)]
pub(super) struct Allpass {
    ring: Ring,
}

impl Allpass {
    pub(super) fn new(len: usize) -> Self {
        Self { ring: Ring::new(len) }
    }

    /// Forget the sound held.
    pub(super) fn clear(&mut self) {
        self.ring.clear();
    }

    #[inline]
    pub(super) fn process(&mut self, input: f64) -> f64 {
        let delayed = self.ring.oldest();
        let out = -input + delayed;
        let mut write = input + delayed * ALLPASS_FEEDBACK;
        flush(&mut write);
        self.ring.push(write);
        out
    }
}

/// The shortest delay a line reads, frames: the sample written last.
const MIN_DELAY_FRAMES: f64 = 1.0;

#[derive(Debug, Clone)]
pub(super) struct DelayLine {
    ring: Ring,
}

impl DelayLine {
    pub(super) fn new(len: usize) -> Self {
        Self { ring: Ring::new(len) }
    }

    /// Forget the sound held.
    pub(super) fn clear(&mut self) {
        self.ring.clear();
    }

    /// The sample `delay` frames ago, linearly interpolated. A delay under
    /// one frame reads the last sample written: the slot at `index` is the
    /// oldest of the line, not the newest.
    #[inline]
    pub(super) fn read(&self, delay: f64) -> f64 {
        let Ring { samples, index } = &self.ring;
        let len = samples.len() as f64;
        let position = crate::wrap(*index as f64 - delay.max(MIN_DELAY_FRAMES), len);
        let i = position as usize;
        let fraction = position - i as f64;
        let next = if i + 1 >= samples.len() { 0 } else { i + 1 };
        f64::from(samples[i]) * (1.0 - fraction) + f64::from(samples[next]) * fraction
    }

    /// Push `value`, flushed to 0 when it is tiny: a line that feeds back
    /// would otherwise fade into denormals.
    #[inline]
    pub(super) fn write(&mut self, mut value: f64) {
        flush(&mut value);
        self.ring.push(value);
    }
}

/// First-order allpass: `y = -a x + x[n-1] + a y[n-1]`.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Dispersion {
    x1: f64,
    y1: f64,
}

impl Dispersion {
    /// Whether its last output, which it feeds back, is a finite number.
    pub(super) fn is_finite(&self) -> bool {
        self.y1.is_finite()
    }

    #[inline]
    pub(super) fn process(&mut self, x: f64, a: f64) -> f64 {
        let mut y = -a * x + self.x1 + a * self.y1;
        flush(&mut y);
        self.x1 = x;
        self.y1 = y;
        y
    }
}
