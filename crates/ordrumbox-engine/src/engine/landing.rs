//! The way to silence of a sound cut dead (a PANIC): what was heard last
//! goes to 0 in a few milliseconds, where a drop at once would click.

/// How long it takes, seconds.
const LANDING_SECONDS: f32 = 0.005;

/// The last frame heard, and what is left of its way to 0. A pair is `[left, right]`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Landing {
    /// The level lost by a frame.
    step: f32,
    heard: [f32; 2],
    from: [f32; 2],
    /// From 1 as it starts, to 0.
    level: f32,
}

impl Landing {
    pub(super) fn new(sample_rate: f32) -> Self {
        Self { step: 1.0 / (LANDING_SECONDS * sample_rate).max(1.0), heard: [0.0; 2], from: [0.0; 2], level: 0.0 }
    }

    /// The sound is cut: go to 0 from the last frame heard.
    pub(super) fn start(&mut self) {
        self.from = self.heard;
        self.level = 1.0;
    }

    /// Add the rest of the way, if any, to the block `left`, `right`, and note its last frame.
    /// It comes after the master's limiter: it takes only the room a new sound leaves under full scale.
    pub(super) fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.level > 0.0 {
            let [from_left, from_right] = self.from;
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                self.level = (self.level - self.step).max(0.0);
                *l += from_left * self.level * (1.0 - l.abs());
                *r += from_right * self.level * (1.0 - r.abs());
            }
        }
        if let (Some(&l), Some(&r)) = (left.last(), right.last()) {
            self.heard = [l, r];
        }
    }
}
