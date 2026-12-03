//! Perform mode's triggers played by hand (BREAK, DROP, SWEEP, ECHO): one
//! pressed while a pattern plays is armed for the next loop; when the engine
//! asks for that loop, it is posted with its moves. A trigger lights while
//! armed and while its loop plays. Pressed again before its loop: disarmed.

use ordrumbox_core::Trigger;
use ordrumbox_logic::generate;

use super::Session;

/// The triggers armed, and those posted with a loop, by pass number.
#[derive(Debug, Default)]
pub(super) struct PerformQueue {
    armed: Vec<Trigger>,
    posted: Vec<(u64, Vec<Trigger>)>,
}

impl PerformQueue {
    /// `trigger` armed, or disarmed when it was; whether it is armed now.
    pub(super) fn toggle(&mut self, trigger: Trigger) -> bool {
        if let Some(i) = self.armed.iter().position(|&t| t == trigger) {
            self.armed.remove(i);
            false
        } else {
            self.armed.push(trigger);
            true
        }
    }

    /// The triggers armed, now posted with pass `pass`; `pass` is the latest
    /// posted, so those of earlier passes than the one playing are forgotten.
    pub(super) fn post(&mut self, pass: u64, playing: Option<u64>) -> Vec<Trigger> {
        self.posted.retain(|(n, _)| playing.is_some_and(|at| *n >= at) && *n != pass);
        let armed = std::mem::take(&mut self.armed);
        if !armed.is_empty() {
            self.posted.push((pass, armed.clone()));
        }
        armed
    }

    /// Whether `trigger` is armed, or plays in pass `playing`.
    pub(super) fn is_lit(&self, trigger: Trigger, playing: Option<u64>) -> bool {
        self.armed.contains(&trigger)
            || self.posted.iter().any(|(n, triggers)| Some(*n) == playing && triggers.contains(&trigger))
    }

    /// Nothing armed or playing: the transport stopped.
    pub(super) fn clear(&mut self) {
        self.armed.clear();
        self.posted.clear();
    }
}

impl Session {
    /// A trigger pressed: armed for the next loop of the pattern playing
    /// (again: disarmed). Refused, with a message, unless a pattern plays.
    pub(super) fn trigger_perform(&mut self, trigger: Trigger) {
        let label = trigger.label();
        if !self.playing() || self.is_song_mode() {
            self.tell(format!("{label}: plays on the next loop of a pattern playing (Space plays)"));
            return;
        }
        let armed = self.playback.toggle_trigger(trigger);
        let said = if armed {
            format!("{label} on the next loop: {}", trigger.description())
        } else {
            format!("{label} called off")
        };
        self.tell(said);
    }

    /// Whether the pattern plays in Perform mode by itself.
    pub(super) fn perform_auto(&self) -> bool {
        self.pattern().is_some_and(generate::plays_perform)
    }

    /// Perform mode by itself on the pattern, or off: one undo step.
    pub(super) fn toggle_perform_auto(&mut self) {
        let Some(on) = self.editor.toggle_pattern_perform(self.pattern_index) else { return };
        self.edited();
        self.message = if on {
            "perform: breaks, drops, sweeps and mutes as the pattern plays (Variation sets how often)".into()
        } else {
            "perform off".into()
        };
    }

    /// Whether `trigger`'s button lights: armed, or playing in this loop.
    pub(super) fn is_trigger_lit(&self, trigger: Trigger) -> bool {
        self.playback.is_trigger_lit(trigger)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trigger_pressed_twice_is_called_off() {
        let mut queue = PerformQueue::default();
        assert!(queue.toggle(Trigger::Break));
        assert!(!queue.toggle(Trigger::Break));
        assert!(queue.post(1, Some(0)).is_empty());
    }

    #[test]
    fn a_trigger_lights_while_armed_then_while_its_loop_plays() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Drop);
        assert!(queue.is_lit(Trigger::Drop, Some(0)), "armed");
        assert_eq!(queue.post(1, Some(0)), [Trigger::Drop]);
        assert!(!queue.is_lit(Trigger::Drop, Some(0)), "posted, not yet playing");
        assert!(queue.is_lit(Trigger::Drop, Some(1)), "its loop");
        assert!(queue.post(2, Some(1)).is_empty());
        assert!(!queue.is_lit(Trigger::Drop, Some(2)), "one loop only");
    }

    #[test]
    fn a_stop_forgets_every_trigger() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Echo);
        queue.post(1, Some(0));
        queue.toggle(Trigger::Sweep);
        queue.clear();
        assert!(!queue.is_lit(Trigger::Echo, Some(1)) && !queue.is_lit(Trigger::Sweep, Some(0)));
    }
}
