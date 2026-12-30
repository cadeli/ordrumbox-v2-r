//! The processor time each audio callback takes, against the time its block
//! lasts: a block rendered later than that is a crackle.

use std::time::Duration;

/// The share of its block's time a callback may take: over the worst measured
/// on an Apple silicon Mac kept busy by other programs (49 %), and under 1, as
/// a slower machine must keep up too.
const MAX_SHARE: f64 = 0.75;

/// The time of each block, and the number of commands given by then.
#[derive(Default)]
pub struct BlockTimes(Vec<(Duration, usize)>);

impl BlockTimes {
    /// A block took `time`, `command_count` commands given.
    pub fn push(&mut self, time: Duration, command_count: usize) {
        self.0.push((time, command_count));
    }

    /// The times in a line, as shares of `period`, the time a block lasts;
    /// `command_name` names the last command given by its count. An error
    /// when a block took more than [`MAX_SHARE`] of it.
    pub fn check(mut self, period: Duration, command_name: impl Fn(usize) -> String) -> Result<String, String> {
        self.0.sort_unstable();
        let &(worst, command_count) = self.0.last().ok_or("no block was timed")?;
        let share = |time: Duration| time.as_secs_f64() / period.as_secs_f64();
        let at = |per_mille: usize| 100.0 * share(self.0[(self.0.len() - 1) * per_mille / 1000].0);
        let line = format!(
            "median {:.0} %, 99.9 % under {:.0} %, worst {:.0} % (after {})",
            at(500),
            at(999),
            at(1000),
            command_name(command_count)
        );
        if share(worst) > MAX_SHARE { Err(format!("a block is late: {line}")) } else { Ok(line) }
    }
}
