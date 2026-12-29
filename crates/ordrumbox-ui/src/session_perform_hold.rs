//! Perform's controls held, by the mouse on their button, by their key or
//! by a pad of a MIDI controller:
//! a stutter plays while it is held, from the next tick of its grid, stops on
//! the next one once let go, or plays to the loop's start when clicked; a
//! trigger held past its first beat heard, and longer than a click, stops on
//! the next beat once let go, where a quick press leaves it playing to the end
//! of its loop.

use std::time::{Duration, Instant};

use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Stutter, Trigger};

use super::Session;
use crate::command::Command;
use crate::panel::Id;

/// A press shorter than this is a click: the trigger stays on once let go,
/// the stutter plays to the start of the loop.
const HOLD: Duration = Duration::from_millis(350);

/// A control of the live bar that can be held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerformControl {
    Trigger(Trigger),
    Stutter(Stutter),
}

impl PerformControl {
    /// The control of a live bar's button, if it is one.
    #[must_use]
    pub(super) const fn of(id: Id) -> Option<Self> {
        match id {
            Id::Command(Command::Perform(trigger)) => Some(Self::Trigger(trigger)),
            Id::Stutter(stutter) => Some(Self::Stutter(stutter)),
            _ => None,
        }
    }
}

/// What holds a control: the mouse, its key, or a pad of a MIDI controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    Pointer,
    Key,
    Midi,
}

/// A control held, by what, and since when.
#[derive(Debug, Clone, Copy)]
pub(super) struct PerformHold {
    control: PerformControl,
    holder: Holder,
    since: Instant,
}

impl Session {
    /// `control` pressed by `holder` at `now`: a trigger as a click starts
    /// it, a stutter held. Held until [`Self::release_perform`].
    pub fn press_perform(&mut self, control: PerformControl, holder: Holder, now: Instant) {
        let holds = &mut self.chrome.widgets.perform_holds;
        holds.retain(|h| h.holder != holder || h.control != control);
        holds.push(PerformHold { control, holder, since: now });
        match control {
            PerformControl::Trigger(trigger) => self.trigger_perform(trigger),
            PerformControl::Stutter(stutter) => self.hold_stutter(stutter),
        }
    }

    /// What `holder` held let go at `now` (`control`: that one only, else
    /// all it holds). Whether one was held.
    pub fn release_perform(&mut self, holder: Holder, control: Option<PerformControl>, now: Instant) -> bool {
        let holds = &mut self.chrome.widgets.perform_holds;
        let (released, kept): (Vec<PerformHold>, _) =
            holds.drain(..).partition(|h| h.holder == holder && control.is_none_or(|c| c == h.control));
        *holds = kept;
        for hold in &released {
            match hold.control {
                PerformControl::Trigger(trigger) if now.duration_since(hold.since) >= HOLD => {
                    self.release_trigger(trigger);
                }
                PerformControl::Trigger(_) => {}
                PerformControl::Stutter(stutter) if now.duration_since(hold.since) >= HOLD => {
                    self.let_go_stutter(stutter);
                }
                PerformControl::Stutter(stutter) => self.click_stutter(stutter),
            }
        }
        !released.is_empty()
    }

    /// `stutter` as a click on its button plays it: to the start of the next loop.
    pub(super) fn tap_stutter(&mut self, stutter: Stutter) {
        self.hold_stutter(stutter);
        self.click_stutter(stutter);
    }

    /// `stutter` held: from the next tick of its grid, the stretch heard
    /// last again and again. Refused, with a message, unless a pattern plays.
    fn hold_stutter(&mut self, stutter: Stutter) {
        let label = stutter.label();
        if !self.is_perform_live(|| format!("Stutter {label}: held while a pattern plays")) {
            return;
        }
        let every = stutter.length_ticks();
        let is_held = self.playback.change_perform(&self.editor, every, |queue, at| {
            at.inspect(|&at| queue.hold_stutter(stutter, at)).is_some()
        });
        // Before the first pass is heard there is no stretch to repeat yet.
        self.say(if is_held {
            format!(
                "Stutter {label}: {} again and again, while held; a click, to the loop's start",
                stutter.description()
            )
        } else {
            format!("Stutter {label}: the pattern is only starting, hold it again")
        });
    }

    /// `stutter` let go: it stops on the next tick of its grid.
    fn let_go_stutter(&mut self, stutter: Stutter) {
        let every = stutter.length_ticks();
        self.playback.change_perform(&self.editor, every, |queue, at| queue.let_go_stutter(stutter, at));
    }

    /// `stutter` clicked: it stops where the loop starts again.
    fn click_stutter(&mut self, stutter: Stutter) {
        let label = stutter.label();
        let every = stutter.length_ticks();
        let clicked = self.playback.change_perform(&self.editor, every, |queue, _| queue.click_stutter(stutter));
        if clicked {
            self.say(format!("Stutter {label}: {} again and again, to the start of the loop", stutter.description()));
        }
    }

    /// `trigger` let go after it was held: stopped on the next beat if its move is heard.
    fn release_trigger(&mut self, trigger: Trigger) {
        let stopped =
            self.playback.change_perform(&self.editor, TICK, |queue, at| at.and_then(|at| queue.release(trigger, at)));
        if stopped.is_some() {
            self.say(format!("{} let go: stops on the next beat", trigger.label()));
        }
    }
}
