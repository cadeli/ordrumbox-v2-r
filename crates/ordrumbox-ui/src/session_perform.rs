//! Perform mode's triggers played by hand (FILL, DROP, SWEEP, ECHO...): one
//! pressed while a pattern plays starts on the next beat of the loop
//! playing, which is built again with it, and plays to the loop's end; its
//! span past (a fill's last beat started), it is armed for the next loop and
//! posted at once with it (built again if the engine already has it).
//! Pressed again while it plays, it stops on the next beat; before it is
//! heard, it is called off. A trigger lights while armed and while it plays
//! its loop, in another colour while its move is heard. In Perform mode by
//! itself, the triggers a loop plays light the same way, from when that loop
//! is posted.

use std::ops::Range;

use ordrumbox_core::pattern_engine::pattern_pass_ticks;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Cue, Move, Pattern, Stutter, Trigger};
use ordrumbox_logic::generate;

use super::Session;
use super::session_stutter::HeldStutter;
use crate::panel::TriggerLight;

/// The ticks of a whole loop, for a cue.
const WHOLE_LOOP: Range<u32> = 0..u32::MAX;

/// A place in what plays: a pass, and a tick of its pattern. Ordered by the
/// pass, then the tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Place {
    pub(super) pass: u64,
    pub(super) tick: u32,
}

impl Place {
    pub(super) const fn new(pass: u64, tick: u32) -> Self {
        Self { pass, tick }
    }
}

/// Where a press falls: the place playing, the next tick of its grid (the
/// beats for a trigger, a stutter's own) a move can start or stop on in its
/// pass, and the ticks of its pattern.
#[derive(Debug, Clone, Copy)]
pub(super) struct PressAt {
    pub(super) place: Place,
    pub(super) next_tick: Option<u32>,
    pub(super) loop_ticks: u32,
}

/// What a press of a trigger did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    /// Armed for the next loop.
    Armed,
    /// Plays in the loop playing from the next beat.
    Started,
    /// Stops on the next beat of the loop playing.
    Stopped,
    /// Called off before it was heard.
    CalledOff,
}

/// The triggers armed, those posted with a loop, and those Perform mode
/// plays by itself in a loop, by pass number; the stutters held or playing.
#[derive(Debug, Clone, Default)]
pub(super) struct PerformQueue {
    armed: Vec<Trigger>,
    posted: Vec<(u64, Vec<Cue>)>,
    /// Drawn by Perform mode itself: lit, never called off by a press.
    planned: Vec<(u64, Vec<Trigger>)>,
    /// A trigger was called off from a loop posted: it is to be posted again.
    is_withdrawn: bool,
    /// At most one held, the others let go and playing to where they stop.
    stutters: Vec<HeldStutter>,
}

impl PerformQueue {
    /// `trigger` pressed, `at` where the pattern plays (`None`: before it
    /// does): armed, started or stopped on the next beat, or called off.
    pub(super) fn toggle(&mut self, trigger: Trigger, at: Option<PressAt>) -> Press {
        if let Some(i) = self.armed.iter().position(|&t| t == trigger) {
            self.armed.remove(i);
            return Press::CalledOff;
        }
        if let Some(press) = at.and_then(|at| self.press_playing(trigger, at)) {
            return press;
        }
        let to_come = |n: u64| at.is_some_and(|at| n > at.place.pass);
        let posted = self.posted.iter_mut().find(|(n, cues)| to_come(*n) && cues.iter().any(|c| c.trigger == trigger));
        if let Some((_, cues)) = posted {
            cues.retain(|c| c.trigger != trigger);
            self.is_withdrawn = true;
            return Press::CalledOff;
        }
        if let Some(at) = at
            && let Some(beat) = at.next_tick
            && trigger.span(at.loop_ticks).end > beat
        {
            self.cue(at.place.pass, Cue { trigger, ticks: beat..u32::MAX });
            return Press::Started;
        }
        self.armed.push(trigger);
        Press::Armed
    }

    /// A press of `trigger` while its loop plays it (`None`: it does not,
    /// or no more): called off before it is heard, else stopped on the
    /// next beat, if the loop has one.
    fn press_playing(&mut self, trigger: Trigger, at: PressAt) -> Option<Press> {
        let span = trigger.span(at.loop_ticks);
        let tick = at.place.tick;
        let (_, cues) = self.posted.iter_mut().find(|(n, _)| *n == at.place.pass)?;
        let i = cues.iter().position(|c| c.trigger == trigger && c.ticks.end.min(span.end) > tick)?;
        if cues[i].ticks.start.max(span.start) > tick {
            cues.remove(i);
            return Some(Press::CalledOff);
        }
        let beat = at.next_tick?;
        let ticks = &mut cues[i].ticks;
        ticks.end = ticks.end.min(beat);
        Some(Press::Stopped)
    }

    /// `trigger` let go `at` after it was held: stopped on the next beat if
    /// its move is heard already (`None`: it is not, or plays to its end).
    pub(super) fn release(&mut self, trigger: Trigger, at: PressAt) -> Option<Press> {
        let span = trigger.span(at.loop_ticks);
        let tick = at.place.tick;
        let (_, cues) = self.posted.iter_mut().find(|(n, _)| *n == at.place.pass)?;
        let cue = cues.iter_mut().find(|c| {
            c.trigger == trigger && c.ticks.start.max(span.start) <= tick && c.ticks.end.min(span.end) > tick
        })?;
        cue.ticks.end = cue.ticks.end.min(at.next_tick?);
        Some(Press::Stopped)
    }

    /// `stutter` held from `at`: a stutter played before (held or clicked)
    /// is let go where it starts.
    pub(super) fn hold_stutter(&mut self, stutter: Stutter, at: PressAt) {
        let held = HeldStutter::new(stutter, at);
        self.stutters.retain_mut(|other| other.stop_at(held.from()));
        self.stutters.push(held);
    }

    /// `stutter` clicked: it stops at the start of the next loop, where the
    /// pattern plays again. Whether it was the one playing.
    pub(super) fn click_stutter(&mut self, stutter: Stutter) -> bool {
        let Some(i) = self.stutters.iter().position(|s| s.is_held() && s.stutter() == stutter) else {
            return false;
        };
        self.stutters[i].stop_at_loop_start();
        true
    }

    /// `stutter` let go `at` (`None`: no pattern plays any more): it stops
    /// on the next tick of its grid. Whether it was held.
    pub(super) fn let_go_stutter(&mut self, stutter: Stutter, at: Option<PressAt>) -> bool {
        let Some(i) = self.stutters.iter().position(|s| s.is_held() && s.stutter() == stutter) else { return false };
        if !at.is_some_and(|at| self.stutters[i].let_go(at)) {
            self.stutters.remove(i);
        }
        true
    }

    /// The moves of the stutters in pass `pass` of `pattern`.
    pub(super) fn stutter_moves(&self, pattern: &Pattern, pass: u64) -> Vec<Move> {
        self.stutters.iter().flat_map(|held| held.moves(pattern, pass)).collect()
    }

    /// How `stutter`'s button lights, `playing` the pass and tick that play.
    pub(super) fn stutter_light(&self, stutter: Stutter, playing: Option<Place>) -> TriggerLight {
        let lights = self.stutters.iter().filter(|s| s.stutter() == stutter).map(|s| s.light(playing));
        lights.max().unwrap_or(TriggerLight::Off)
    }

    /// Whether what the passes play differs from `other`'s: the triggers
    /// posted with them, or the stutters.
    pub(super) fn plays_unlike(&self, other: &Self) -> bool {
        self.posted != other.posted || self.stutters != other.stutters
    }

    /// `cue` posted with pass `pass`, in place of one of its trigger there
    /// before (played out): what it draws stays the same.
    fn cue(&mut self, pass: u64, cue: Cue) {
        let Some((_, cues)) = self.posted.iter_mut().find(|(n, _)| *n == pass) else {
            self.posted.push((pass, vec![cue]));
            return;
        };
        match cues.iter_mut().find(|c| c.trigger == cue.trigger) {
            Some(own) => *own = cue,
            None => cues.push(cue),
        }
    }

    /// Whether the loop to come is to be posted again: a trigger armed, or one called off.
    pub(super) fn is_waiting(&self) -> bool {
        !self.armed.is_empty() || self.is_withdrawn
    }

    /// The triggers armed, now posted with pass `pass` for its whole loop,
    /// with those posted with it before: all the triggers `pass` plays.
    /// Those of passes before the one playing are forgotten.
    pub(super) fn post(&mut self, pass: u64, playing: Option<u64>) -> Vec<Trigger> {
        self.is_withdrawn = false;
        let is_current = |n: u64| playing.is_some_and(|at| n >= at);
        self.posted.retain(|(n, _)| is_current(*n));
        self.planned.retain(|(n, _)| is_current(*n));
        self.stutters.retain(|held| playing.is_some_and(|at| !held.is_over(at)));
        for trigger in std::mem::take(&mut self.armed) {
            if !self.posted_with(pass).iter().any(|c| c.trigger == trigger) {
                self.cue(pass, Cue { trigger, ticks: WHOLE_LOOP });
            }
        }
        self.posted_with(pass).iter().map(|c| c.trigger).collect()
    }

    /// The triggers posted with pass `pass`, and their ticks.
    pub(super) fn posted_with(&self, pass: u64) -> &[Cue] {
        self.posted.iter().find(|(n, _)| *n == pass).map_or(&[], |(_, cues)| cues)
    }

    /// Perform mode plays `triggers` by itself in pass `pass`, in place of
    /// those drawn before for it or a later one (a pass played again).
    pub(super) fn plan(&mut self, pass: u64, triggers: Vec<Trigger>) {
        self.planned.retain(|(n, _)| *n < pass);
        if !triggers.is_empty() {
            self.planned.push((pass, triggers));
        }
    }

    /// Whether `trigger` is armed, or plays in the pass of `playing` past
    /// its tick, or in a later pass.
    pub(super) fn is_lit(&self, trigger: Trigger, playing: Option<Place>) -> bool {
        let is_ahead =
            |n: u64, ticks: &Range<u32>| playing.is_some_and(|at| n > at.pass || (n == at.pass && ticks.end > at.tick));
        self.armed.contains(&trigger) || self.cues().any(|(n, cue)| cue.trigger == trigger && is_ahead(n, &cue.ticks))
    }

    /// The ticks `trigger` plays over in pass `pass`, posted with it or drawn for it.
    pub(super) fn ticks_in(&self, trigger: Trigger, pass: u64) -> Option<Range<u32>> {
        self.cues().find(|(n, cue)| *n == pass && cue.trigger == trigger).map(|(_, cue)| cue.ticks)
    }

    /// The triggers of each loop to come or playing, pressed or drawn, with their ticks.
    fn cues(&self) -> impl Iterator<Item = (u64, Cue)> + '_ {
        let posted = self.posted.iter().flat_map(|(n, cues)| cues.iter().map(|cue| (*n, cue.clone())));
        let planned = self
            .planned
            .iter()
            .flat_map(|(n, triggers)| triggers.iter().map(|&trigger| (*n, Cue { trigger, ticks: WHOLE_LOOP })));
        posted.chain(planned)
    }

    /// Nothing armed or playing: the transport stopped.
    pub(super) fn clear(&mut self) {
        self.armed.clear();
        self.posted.clear();
        self.planned.clear();
        self.stutters.clear();
    }
}

impl Session {
    /// Whether a Perform control acts: only while a pattern plays (not a
    /// song). Else what it would do, `refusal`, is said with how to start one.
    pub(super) fn is_perform_live(&mut self, refusal: impl FnOnce() -> String) -> bool {
        let is_live = self.is_playing() && !self.is_song_mode();
        if !is_live {
            self.say(format!("{} (Space plays)", refusal()));
        }
        is_live
    }

    /// A trigger pressed: started on the next beat of the pattern playing,
    /// else armed for its next loop; pressed again, stopped on the next beat,
    /// or called off before it is heard. Refused, with a message, unless a pattern plays.
    pub(super) fn trigger_perform(&mut self, trigger: Trigger) {
        let label = trigger.label();
        if !self.is_perform_live(|| format!("{label}: plays from the next beat of a pattern playing")) {
            return;
        }
        let press = self.playback.change_perform(&self.editor, TICK, |queue, at| queue.toggle(trigger, at));
        let said = match press {
            Press::Armed => format!("{label} on the next loop: {}", trigger.description()),
            Press::Started => format!("{label} from the next beat: {}", trigger.description()),
            Press::Stopped => format!("{label} stops on the next beat"),
            Press::CalledOff => format!("{label} called off"),
        };
        self.say(said);
    }

    /// Whether the pattern plays in Perform mode by itself.
    pub(super) fn is_perform_auto(&self) -> bool {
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
        let loop_ticks = self.pattern().map_or(0, pattern_pass_ticks);
        self.playback.trigger_light(trigger, loop_ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A press in pass `pass` of a pattern of four beats, on tick `tick`,
    /// the next beat a move can start on `next_tick`.
    fn at(pass: u64, tick: u32, next_tick: Option<u32>) -> Option<PressAt> {
        Some(PressAt { place: Place::new(pass, tick), next_tick, loop_ticks: 4 * TICK })
    }

    /// A press too late in pass `pass` for a beat of it.
    fn late(pass: u64) -> Option<PressAt> {
        at(pass, 4 * TICK - 1, None)
    }

    #[test]
    fn a_trigger_pressed_twice_is_called_off() {
        let mut queue = PerformQueue::default();
        assert_eq!(queue.toggle(Trigger::Fill, late(0)), Press::Armed);
        assert_eq!(queue.toggle(Trigger::Fill, late(0)), Press::CalledOff);
        assert!(queue.post(1, Some(0)).is_empty());
    }

    #[test]
    fn a_trigger_starts_on_the_next_beat_of_the_loop_playing() {
        let mut queue = PerformQueue::default();
        assert_eq!(queue.toggle(Trigger::Drop, at(0, 10, Some(TICK))), Press::Started);
        assert_eq!(queue.posted_with(0), [Cue { trigger: Trigger::Drop, ticks: TICK..u32::MAX }]);
        assert!(!queue.is_waiting(), "the next loop is not concerned");
        assert!(
            queue.is_lit(Trigger::Drop, Some(Place::new(0, 10)))
                && queue.is_lit(Trigger::Drop, Some(Place::new(0, 3 * TICK)))
        );
        assert!(queue.post(1, Some(0)).is_empty(), "one loop only");
        assert!(!queue.is_lit(Trigger::Drop, Some(Place::new(1, 0))));
    }

    #[test]
    fn a_trigger_whose_span_is_past_waits_for_the_next_loop() {
        let mut queue = PerformQueue::default();
        // No beat left in the loop: armed.
        assert_eq!(queue.toggle(Trigger::Fill, late(0)), Press::Armed);
        assert_eq!(queue.post(1, Some(0)), [Trigger::Fill]);
        assert_eq!(queue.ticks_in(Trigger::Fill, 1), Some(WHOLE_LOOP));
    }

    #[test]
    fn a_fill_pressed_again_before_its_last_beat_is_called_off() {
        let mut queue = PerformQueue::default();
        assert_eq!(queue.toggle(Trigger::Fill, at(0, 10, Some(TICK))), Press::Started);
        assert_eq!(queue.toggle(Trigger::Fill, at(0, 2 * TICK, Some(3 * TICK))), Press::CalledOff);
        assert!(queue.posted_with(0).is_empty() && !queue.is_lit(Trigger::Fill, Some(Place::new(0, 2 * TICK))));
    }

    #[test]
    fn a_trigger_pressed_again_while_heard_stops_on_the_next_beat() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Drop, at(0, 10, Some(TICK)));
        assert_eq!(queue.toggle(Trigger::Drop, at(0, 2 * TICK + 5, Some(3 * TICK))), Press::Stopped);
        assert_eq!(queue.posted_with(0), [Cue { trigger: Trigger::Drop, ticks: TICK..3 * TICK }]);
        assert!(
            queue.is_lit(Trigger::Drop, Some(Place::new(0, 3 * TICK - 1)))
                && !queue.is_lit(Trigger::Drop, Some(Place::new(0, 3 * TICK)))
        );
        // Pressed once more: from the next beat again, the same move.
        assert_eq!(queue.toggle(Trigger::Drop, at(0, 3 * TICK + 5, Some(4 * TICK - TICK / 2))), Press::Started);
        assert_eq!(queue.posted_with(0), [Cue { trigger: Trigger::Drop, ticks: 4 * TICK - TICK / 2..u32::MAX }]);
    }

    #[test]
    fn a_trigger_posted_is_called_off_until_its_loop_plays() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Fill, late(0));
        queue.post(1, Some(0));
        assert!(!queue.is_waiting());
        assert_eq!(queue.toggle(Trigger::Fill, late(0)), Press::CalledOff);
        assert!(queue.is_waiting(), "its loop to be posted again");
        assert!(queue.post(1, Some(0)).is_empty());
        assert!(!queue.is_waiting() && !queue.is_lit(Trigger::Fill, Some(Place::new(1, 0))));
        queue.toggle(Trigger::Drop, late(0));
        queue.post(1, Some(0));
        assert_eq!(queue.toggle(Trigger::Drop, at(1, 0, Some(TICK))), Press::Stopped, "its loop plays");
    }

    #[test]
    fn a_trigger_lights_while_armed_then_while_its_loop_plays() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Drop, late(0));
        assert!(queue.is_lit(Trigger::Drop, Some(Place::new(0, 0))), "armed");
        assert_eq!(queue.post(1, Some(0)), [Trigger::Drop]);
        assert!(queue.is_lit(Trigger::Drop, Some(Place::new(0, 0))), "posted, still to come");
        assert!(queue.is_lit(Trigger::Drop, Some(Place::new(1, 0))), "its loop");
        assert!(queue.ticks_in(Trigger::Drop, 1).is_some() && queue.ticks_in(Trigger::Drop, 2).is_none());
        assert!(queue.post(2, Some(1)).is_empty());
        assert!(!queue.is_lit(Trigger::Drop, Some(Place::new(2, 0))), "one loop only");
    }

    #[test]
    fn triggers_armed_for_a_loop_already_posted_join_its_own() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Sweep, late(0));
        assert_eq!(queue.post(1, Some(0)), [Trigger::Sweep]);
        queue.toggle(Trigger::Fill, late(0));
        assert!(queue.is_waiting());
        assert_eq!(queue.post(1, Some(0)), [Trigger::Sweep, Trigger::Fill], "posted again, together");
        assert!(!queue.is_waiting());
        assert!(
            queue.is_lit(Trigger::Sweep, Some(Place::new(1, 0))) && queue.is_lit(Trigger::Fill, Some(Place::new(1, 0)))
        );
    }

    #[test]
    fn a_trigger_drawn_lights_for_its_loop_and_is_not_called_off() {
        let mut queue = PerformQueue::default();
        queue.plan(1, vec![Trigger::Fill]);
        assert!(queue.is_lit(Trigger::Fill, Some(Place::new(0, 0))) && queue.ticks_in(Trigger::Fill, 1).is_some());
        assert_eq!(queue.toggle(Trigger::Fill, late(0)), Press::Armed, "a press arms it on top");
        assert_eq!(queue.post(1, Some(0)), [Trigger::Fill]);
        queue.plan(1, Vec::new());
        assert!(queue.ticks_in(Trigger::Fill, 1).is_some(), "still pressed");
        queue.plan(2, vec![Trigger::Sweep]);
        queue.post(3, Some(3));
        assert!(!queue.is_lit(Trigger::Sweep, Some(Place::new(3, 0))), "its loop is over");
        queue.plan(4, vec![Trigger::Echo]);
        queue.clear();
        assert!(!queue.is_lit(Trigger::Echo, Some(Place::new(4, 0))));
    }

    #[test]
    fn a_trigger_let_go_while_heard_stops_on_the_next_beat() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Drop, at(0, 10, Some(TICK)));
        assert_eq!(queue.release(Trigger::Drop, at(0, 50, Some(TICK)).unwrap()), None, "not heard yet: latched");
        assert_eq!(queue.release(Trigger::Drop, at(0, TICK + 5, Some(2 * TICK)).unwrap()), Some(Press::Stopped));
        assert_eq!(queue.posted_with(0), [Cue { trigger: Trigger::Drop, ticks: TICK..2 * TICK }]);
        queue.toggle(Trigger::Fill, at(0, 2 * TICK + 5, Some(3 * TICK)));
        assert_eq!(
            queue.release(Trigger::Fill, at(0, 2 * TICK + 50, Some(3 * TICK)).unwrap()),
            None,
            "its beat to come"
        );
    }

    #[test]
    fn a_stutter_held_lets_go_the_one_held_before() {
        let mut queue = PerformQueue::default();
        queue.hold_stutter(Stutter::Beat, at(0, 10, Some(TICK)).unwrap());
        queue.hold_stutter(Stutter::Quarter, at(0, TICK + 5, Some(TICK + TICK / 4)).unwrap());
        assert_eq!(queue.stutter_light(Stutter::Beat, Some(Place::new(0, TICK + 10))), TriggerLight::Heard);
        assert_eq!(queue.stutter_light(Stutter::Beat, Some(Place::new(0, TICK + TICK / 4))), TriggerLight::Off);
        assert_eq!(queue.stutter_light(Stutter::Quarter, Some(Place::new(0, TICK + TICK / 4))), TriggerLight::Heard);
        assert!(!queue.let_go_stutter(Stutter::Beat, at(0, TICK + 20, None)), "no more held");
        assert!(queue.let_go_stutter(Stutter::Quarter, at(0, TICK + 30, Some(TICK + TICK / 2))));
        queue.post(1, Some(1));
        assert!(queue.stutters.is_empty(), "over with their loop");
    }

    #[test]
    fn a_stutter_clicked_plays_to_the_start_of_the_loop() {
        let mut queue = PerformQueue::default();
        queue.hold_stutter(Stutter::Eighth, at(0, 10, Some(TICK / 8)).unwrap());
        assert!(queue.click_stutter(Stutter::Eighth));
        assert_eq!(
            queue.stutter_light(Stutter::Eighth, Some(Place::new(0, 10))),
            TriggerLight::Armed,
            "before its first tick"
        );
        assert_eq!(queue.stutter_light(Stutter::Eighth, Some(Place::new(0, TICK / 8))), TriggerLight::Heard);
        assert_eq!(queue.stutter_light(Stutter::Eighth, Some(Place::new(0, 4 * TICK - 1))), TriggerLight::Heard);
        assert_eq!(
            queue.stutter_light(Stutter::Eighth, Some(Place::new(1, 0))),
            TriggerLight::Off,
            "the loop starts again"
        );
    }

    #[test]
    fn a_stutter_held_stops_a_clicked_one_where_it_starts() {
        let mut queue = PerformQueue::default();
        queue.hold_stutter(Stutter::Eighth, at(0, 10, Some(TICK / 8)).unwrap());
        queue.click_stutter(Stutter::Eighth);
        queue.hold_stutter(Stutter::Quarter, at(0, TICK / 2, Some(3 * TICK / 4)).unwrap());
        assert_eq!(queue.stutter_light(Stutter::Eighth, Some(Place::new(0, 3 * TICK / 4))), TriggerLight::Off);
        assert_eq!(queue.stutter_light(Stutter::Quarter, Some(Place::new(0, 3 * TICK / 4))), TriggerLight::Heard);
    }

    #[test]
    fn a_stutter_let_go_before_it_is_heard_is_forgotten() {
        let mut queue = PerformQueue::default();
        queue.hold_stutter(Stutter::Beat, at(0, 10, Some(TICK)).unwrap());
        let before = queue.clone();
        assert!(queue.let_go_stutter(Stutter::Beat, at(0, 20, Some(TICK))));
        assert!(queue.stutters.is_empty() && queue.plays_unlike(&before));
    }

    #[test]
    fn a_stop_forgets_every_trigger() {
        let mut queue = PerformQueue::default();
        queue.toggle(Trigger::Echo, late(0));
        queue.post(1, Some(0));
        queue.toggle(Trigger::Sweep, at(1, 0, Some(TICK)));
        queue.clear();
        assert!(
            !queue.is_lit(Trigger::Echo, Some(Place::new(1, 0)))
                && !queue.is_lit(Trigger::Sweep, Some(Place::new(1, 0)))
        );
    }
}
