//! Perform mode's triggers played by hand (FILL, DROP, SWEEP, ECHO): one
//! pressed while a pattern plays is armed, and posted at once with the next
//! loop (built again if the engine already has it). A trigger lights while
//! armed and while its loop plays, in another colour while its move is
//! heard. Pressed again before its loop: called off, and that loop built
//! again without it. In Perform mode by itself, the triggers a loop plays
//! light the same way, from when that loop is posted.

use ordrumbox_core::Trigger;
use ordrumbox_core::pattern_engine::pattern_ticks;
use ordrumbox_logic::generate;

use super::Session;
use crate::panel::TriggerLight;

/// The triggers armed, those posted with a loop, and those Perform mode
/// plays by itself in a loop, by pass number.
#[derive(Debug, Default)]
pub(super) struct PerformQueue {
    armed: Vec<Trigger>,
    posted: Vec<(u64, Vec<Trigger>)>,
    /// Drawn by Perform mode itself: lit, never called off by a press.
    planned: Vec<(u64, Vec<Trigger>)>,
    /// A trigger was called off from a loop posted: it is to be posted again.
    is_withdrawn: bool,
}

impl PerformQueue {
    /// `trigger` armed, or called off when it was armed or posted with a
    /// loop to come (pass `playing` plays); whether it is armed now.
    pub(super) fn toggle(&mut self, trigger: Trigger, playing: Option<u64>) -> bool {
        if let Some(i) = self.armed.iter().position(|&t| t == trigger) {
            self.armed.remove(i);
            return false;
        }
        let to_come = |n: u64| playing.is_some_and(|at| n > at);
        if let Some((_, triggers)) = self.posted.iter_mut().find(|(n, t)| to_come(*n) && t.contains(&trigger)) {
            triggers.retain(|&t| t != trigger);
            self.is_withdrawn = true;
            return false;
        }
        self.armed.push(trigger);
        true
    }

    /// Whether the loop to come is to be posted again: a trigger armed, or one called off.
    pub(super) fn is_waiting(&self) -> bool {
        !self.armed.is_empty() || self.is_withdrawn
    }

    /// The triggers armed, now posted with pass `pass`, with those posted
    /// with it before: all the triggers `pass` plays. Those of passes before
    /// the one playing are forgotten.
    pub(super) fn post(&mut self, pass: u64, playing: Option<u64>) -> Vec<Trigger> {
        self.is_withdrawn = false;
        self.posted.retain(|(n, _)| playing.is_some_and(|at| *n >= at));
        self.planned.retain(|(n, _)| playing.is_some_and(|at| *n >= at));
        let mut triggers = match self.posted.iter().position(|(n, _)| *n == pass) {
            Some(i) => self.posted.remove(i).1,
            None => Vec::new(),
        };
        for trigger in std::mem::take(&mut self.armed) {
            if !triggers.contains(&trigger) {
                triggers.push(trigger);
            }
        }
        if !triggers.is_empty() {
            self.posted.push((pass, triggers.clone()));
        }
        triggers
    }

    /// The triggers posted with pass `pass`.
    pub(super) fn posted_with(&self, pass: u64) -> &[Trigger] {
        self.posted.iter().find(|(n, _)| *n == pass).map_or(&[], |(_, triggers)| triggers)
    }

    /// Perform mode plays `triggers` by itself in pass `pass`, in place of
    /// those drawn before for it or a later one (a pass played again).
    pub(super) fn plan(&mut self, pass: u64, triggers: Vec<Trigger>) {
        self.planned.retain(|(n, _)| *n < pass);
        if !triggers.is_empty() {
            self.planned.push((pass, triggers));
        }
    }

    /// Whether `trigger` is armed, or plays in pass `playing` or a later one.
    pub(super) fn is_lit(&self, trigger: Trigger, playing: Option<u64>) -> bool {
        let is_ahead = |n: u64| playing.is_some_and(|at| n >= at);
        self.armed.contains(&trigger) || self.loops().any(|(n, t)| is_ahead(*n) && t.contains(&trigger))
    }

    /// Whether `trigger` was posted with pass `pass`, or drawn for it: it plays in it.
    pub(super) fn plays_in(&self, trigger: Trigger, pass: u64) -> bool {
        self.loops().any(|(n, t)| *n == pass && t.contains(&trigger))
    }

    /// The triggers of each loop to come or playing, pressed or drawn.
    fn loops(&self) -> impl Iterator<Item = &(u64, Vec<Trigger>)> {
        self.posted.iter().chain(&self.planned)
    }

    /// Nothing armed or playing: the transport stopped.
    pub(super) fn clear(&mut self) {
        self.armed.clear();
        self.posted.clear();
        self.planned.clear();
    }
}

impl Session {
    /// A trigger pressed: armed for the next loop of the pattern playing
    /// (again, before that loop: called off). Refused, with a message, unless a pattern plays.
    pub(super) fn trigger_perform(&mut self, trigger: Trigger) {
        let label = trigger.label();
        if !self.is_playing() || self.is_song_mode() {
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
            "perform: fills, drops, sweeps and mutes as the pattern plays (Variation sets how often)".into()
        } else {
            "perform off".into()
        };
    }

    /// How `trigger`'s button lights: armed, posted or playing in this
    /// loop; heard while the loop plays the span of its move.
    pub(super) fn trigger_light(&self, trigger: Trigger) -> TriggerLight {
        let loop_ticks = self.pattern().map_or(0, |p| u32::try_from(pattern_ticks(p)).unwrap_or(u32::MAX));
        self.playback.trigger_light(trigger, loop_ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trigger_pressed_twice_is_called_off() {
        let mut queue = PerformQueue::default();
        assert!(queue.toggle(Trigger::Fill, Some(0)));
        assert!(!queue.toggle(Trigger::Fill, Some(0)));
        assert!(queue.post(1, Some(0)).is_empty());
    }

    #[test]
    fn a_trigger_posted_is_called_off_until_its_loop_plays() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Fill, Some(0));
        queue.post(1, Some(0));
        assert!(!queue.is_waiting());
        assert!(!queue.toggle(Trigger::Fill, Some(0)), "called off");
        assert!(queue.is_waiting(), "its loop to be posted again");
        assert!(queue.post(1, Some(0)).is_empty());
        assert!(!queue.is_waiting() && !queue.is_lit(Trigger::Fill, Some(1)));
        queue.toggle(Trigger::Drop, Some(0));
        queue.post(1, Some(0));
        assert!(queue.toggle(Trigger::Drop, Some(1)), "its loop plays: armed for the next");
    }

    #[test]
    fn a_trigger_lights_while_armed_then_while_its_loop_plays() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Drop, Some(0));
        assert!(queue.is_lit(Trigger::Drop, Some(0)), "armed");
        assert_eq!(queue.post(1, Some(0)), [Trigger::Drop]);
        assert!(queue.is_lit(Trigger::Drop, Some(0)), "posted, still to come");
        assert!(queue.is_lit(Trigger::Drop, Some(1)), "its loop");
        assert!(queue.plays_in(Trigger::Drop, 1) && !queue.plays_in(Trigger::Drop, 2));
        assert!(queue.post(2, Some(1)).is_empty());
        assert!(!queue.is_lit(Trigger::Drop, Some(2)), "one loop only");
    }

    #[test]
    fn triggers_armed_for_a_loop_already_posted_join_its_own() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Sweep, Some(0));
        assert_eq!(queue.post(1, Some(0)), [Trigger::Sweep]);
        queue.toggle(Trigger::Fill, Some(0));
        assert!(queue.is_waiting());
        assert_eq!(queue.post(1, Some(0)), [Trigger::Sweep, Trigger::Fill], "posted again, together");
        assert!(!queue.is_waiting());
        assert!(queue.is_lit(Trigger::Sweep, Some(1)) && queue.is_lit(Trigger::Fill, Some(1)));
    }

    #[test]
    fn a_trigger_drawn_lights_for_its_loop_and_is_not_called_off() {
        let mut queue = PerformQueue::default();
        queue.plan(1, vec![Trigger::Fill]);
        assert!(queue.is_lit(Trigger::Fill, Some(0)) && queue.plays_in(Trigger::Fill, 1));
        assert!(queue.toggle(Trigger::Fill, Some(0)), "a press arms it on top");
        assert_eq!(queue.post(1, Some(0)), [Trigger::Fill]);
        queue.plan(1, Vec::new());
        assert!(queue.plays_in(Trigger::Fill, 1), "still pressed");
        queue.plan(2, vec![Trigger::Sweep]);
        queue.post(3, Some(3));
        assert!(!queue.is_lit(Trigger::Sweep, Some(3)), "its loop is over");
        queue.plan(4, vec![Trigger::Echo]);
        queue.clear();
        assert!(!queue.is_lit(Trigger::Echo, Some(4)));
    }

    #[test]
    fn a_stop_forgets_every_trigger() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Echo, Some(0));
        queue.post(1, Some(0));
        queue.toggle(Trigger::Sweep, Some(0));
        queue.clear();
        assert!(!queue.is_lit(Trigger::Echo, Some(1)) && !queue.is_lit(Trigger::Sweep, Some(0)));
    }
}
