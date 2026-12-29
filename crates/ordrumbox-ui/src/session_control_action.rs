//! What a pad hit or a knob turned on a MIDI controller asks the session for
//! ([`Action`]): Perform's moves and stutters, held as the mouse and the keys
//! hold them, the variation and the tempo, the transport, the patterns and the kits.

use std::time::Instant;

use ordrumbox_core::Macro;
use ordrumbox_core::pattern_macros::MACRO_MAX;
use ordrumbox_engine::{Action, Gesture};

use super::Session;
use super::session_perform_hold::{Holder, PerformControl};
use crate::command::Command;

/// The tempo of a knob all the way down: one BPM more a step, up to 187.
const KNOB_MIN_BPM: f64 = 60.0;
/// The highest value of a knob.
const KNOB_TOP: f64 = 127.0;

impl Session {
    /// `action` asked for by `gesture` at `now`.
    pub(super) fn run_action(&mut self, action: Action, gesture: Gesture, now: Instant) {
        match action {
            Action::Trigger(trigger) => self.hold_from_controller(PerformControl::Trigger(trigger), gesture, now),
            Action::Stutter(stutter) => self.hold_from_controller(PerformControl::Stutter(stutter), gesture, now),
            _ => match gesture {
                Gesture::Press => self.press_action(action),
                Gesture::Value(value) => self.set_action(action, f64::from(value)),
                Gesture::Release => {}
            },
        }
    }

    /// `control` held by a pad, or let go.
    fn hold_from_controller(&mut self, control: PerformControl, gesture: Gesture, now: Instant) {
        match gesture {
            Gesture::Press => self.press_perform(control, Holder::Midi, now),
            Gesture::Release => {
                self.release_perform(Holder::Midi, Some(control), now);
            }
            Gesture::Value(_) => {}
        }
    }

    /// The action of a button, done once a press.
    fn press_action(&mut self, action: Action) {
        // What it shows elsewhere closes an entry open, and says so.
        self.change_from_outside(|s| match action {
            Action::PerformAuto => s.toggle_perform_auto(),
            Action::Evolve => s.toggle_pattern_auto(),
            Action::Play => s.toggle_play(),
            Action::Panic => s.panic(),
            Action::PreviousPattern => s.step_pattern(-1),
            Action::NextPattern => s.step_pattern(1),
            Action::TapTempo => s.tap_tempo(),
            Action::Record => s.run(Command::Record),
            Action::Metronome => s.run(Command::Metronome),
            Action::PreviousKit => s.run(Command::PreviousKit),
            Action::NextKit => s.run(Command::NextKit),
            Action::Jam => s.toggle_stage(),
            // Held, or set by a value.
            Action::Trigger(_) | Action::Stutter(_) | Action::Variation | Action::Tempo => {}
        });
    }

    /// The value of a knob (0–127) given to `action`.
    fn set_action(&mut self, action: Action, value: f64) {
        match action {
            Action::Variation => self.set_macro(Macro::Variation, value / KNOB_TOP * MACRO_MAX),
            Action::Tempo => self.set_tempo(KNOB_MIN_BPM + value),
            _ => {}
        }
    }
}
