//! Where a track loops in a pass of its pattern, and the steps its notes play on.

use super::Track;
use crate::steps::{step_to_tick, steps_in_pass};

impl Track {
    /// Length of one loop, in steps: the loop point when set, else the
    /// track's own length.
    #[must_use]
    pub fn loop_step_count(&self) -> i64 {
        match self.loop_steps {
            Some(steps) if steps > 0 => i64::from(steps),
            _ => self.step_count(),
        }
    }

    /// The step where it starts over in a pass of `pattern_ticks`; `None`
    /// when its loop is as long as the pass or longer, and it plays once.
    #[must_use]
    pub fn loop_restart_step(&self, pattern_ticks: i64) -> Option<i64> {
        let loop_steps = self.loop_step_count();
        (step_to_tick(loop_steps, self.steps_per_beat()) < pattern_ticks).then_some(loop_steps)
    }

    /// Absolute steps where a note written at `step` plays in a pass of
    /// `pattern_ticks`: none past the pass end, every loop when it sits
    /// inside the loop, once otherwise. What plays, and what the grid and the
    /// piano roll light.
    #[must_use]
    pub fn played_steps(&self, step: i64, pattern_ticks: i64) -> Vec<i64> {
        steps_in_pass(step, self.loop_step_count(), self.steps_per_beat(), pattern_ticks)
    }
}
