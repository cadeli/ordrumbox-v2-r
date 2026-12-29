//! JAM's LEARN button: lit, a click on a control of JAM chooses it instead of
//! playing it, and the next pad hit or knob turned on a MIDI controller is
//! bound to it. A control bound shows its pad or its knob. Edit > MIDI
//! controls binds the same controls from a list (`session_controls.rs`).

use ordrumbox_core::Macro;
use ordrumbox_engine::{Action, Control, ControlSource, ControlTrack};

use super::Session;
use super::session_panel::PanelLayout;
use crate::canvas::{Canvas, small_char_width};
use crate::command::Command;
use crate::panel::{Id, JamControl, Rect, fill_rounded, stroke};
use crate::scale::Scale;
use crate::theme::{self, WHITE};

/// What the LEARN button waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Learn {
    /// A click on a control.
    Control,
    /// A pad or a knob, for the control clicked.
    Source(Control),
}

/// What a MIDI controller moves in the place of `id`, a control of the stage or of JAM.
fn control_of(id: Id) -> Option<Control> {
    let action = match id {
        Id::Command(Command::Perform(trigger)) => Action::Trigger(trigger),
        Id::Command(Command::PerformAuto) => Action::PerformAuto,
        Id::Command(Command::PreviousPattern) => Action::PreviousPattern,
        Id::Command(Command::NextPattern) => Action::NextPattern,
        Id::Command(Command::TapTempo) => Action::TapTempo,
        Id::Command(Command::Record) => Action::Record,
        Id::Command(Command::Metronome) => Action::Metronome,
        Id::Jam(JamControl::Pads) => Action::Jam,
        Id::Stutter(stutter) => Action::Stutter(stutter),
        Id::AutoAll => Action::Evolve,
        Id::Macro(Macro::Variation) => Action::Variation,
        Id::Bpm => Action::Tempo,
        Id::Transport => Action::Play,
        Id::Panic => Action::Panic,
        Id::Master(_) => return Some(Control::Master),
        Id::Jam(JamControl::Filter) => return Some(Control::MixFilter),
        Id::Jam(JamControl::Echo) => return Some(Control::MixEcho),
        Id::Jam(JamControl::Track(t)) => return ControlTrack::new(t).map(Control::Mute),
        _ => return None,
    };
    Some(Control::Action(action))
}

/// What `source` is bound to when `control` was clicked: a character takes a
/// pad for its mute and a knob for its volume.
pub(super) const fn control_for(source: ControlSource, control: Control) -> Control {
    match (source, control) {
        (ControlSource::Knob(_), Control::Mute(t)) => Control::Volume(t),
        _ => control,
    }
}

/// `source` in the few letters a control has room for.
fn short(source: ControlSource) -> String {
    match source {
        ControlSource::Knob(knob) => format!("CC{}.{}", knob.controller, knob.channel + 1),
        ControlSource::Pad(note) => format!("N{}.{}", note.key, note.channel + 1),
    }
}

impl Session {
    /// The LEARN button: lit, or no more.
    pub(super) fn toggle_learn(&mut self) {
        let is_on = self.chrome.stage.learn.is_some();
        self.chrome.stage.learn = (!is_on).then_some(Learn::Control);
        self.say(if is_on {
            "LEARN: the controls play again"
        } else {
            "LEARN: click a control, then hit a pad or turn a knob of your controller"
        });
    }

    /// A press on `id` while the LEARN button is lit chooses it; whether it
    /// did not play (the LEARN button itself, the lists and the header's other
    /// buttons stay what they are).
    pub(super) fn learn_press(&mut self, id: Id) -> bool {
        if self.chrome.stage.learn.is_none() || !self.is_stage_open() {
            return false;
        }
        let Some(control) = control_of(id) else {
            if let Id::Jam(JamControl::Track(t)) = id {
                self.say(format!("LEARN: track {} is past those a controller moves", t + 1));
                return true;
            }
            return false;
        };
        self.chrome.stage.learn = Some(Learn::Source(control));
        let wanted = match control {
            Control::Action(action) if action.has_value() => "turn a knob",
            Control::MixFilter | Control::MixEcho | Control::Master => "turn a knob, or hit a pad",
            Control::Mute(_) => "hit a pad to mute it, turn a knob for its volume",
            _ => "hit a pad",
        };
        self.say(format!("LEARN, {}: {wanted}", self.control_label(control)));
        true
    }

    /// Over the stage and JAM, while the LEARN button is lit: what the controls are bound to, and the one chosen.
    pub(super) fn draw_learn(&self, canvas: &mut Canvas, layout: &PanelLayout, s: Scale) {
        let Some(learn) = self.chrome.stage.learn.filter(|_| self.is_stage_open()) else { return };
        let controls = layout.items.iter().filter_map(|item| Some((control_of(item.id?)?, item.rect)));
        let players = self.players();
        let stage = self.stage_layout((canvas.width(), canvas.height(), s));
        for (control, rect) in controls {
            // On the character, over its name.
            let player = if let Control::Mute(t) = control { players.get(t.index()) } else { None };
            let body = player.zip(stage.as_ref()).map(|(&player, stage)| stage.player_box(player));
            let rect = body.unwrap_or(rect);
            if let Control::Mute(t) = control
                && let Some(source) = self.controls.source_of(Control::Volume(t))
            {
                let head = Rect::new(rect.x, rect.y, rect.w, rect.h / 3);
                draw_binding(canvas, head, &short(source), theme::LIVE, s);
            }
            if learn == Learn::Source(control) {
                stroke(canvas, rect.inset(-2 * s), 6 * s.px(), theme::ink());
                stroke(canvas, rect, 3 * s.px(), WHITE);
                draw_binding(canvas, rect, "?", WHITE, s);
            } else if let Some(source) = self.controls.source_of(control) {
                draw_binding(canvas, rect, &short(source), theme::LIVE, s);
            }
        }
    }
}

/// `text` on a plate of `ground` at the foot of `rect`, in its middle.
fn draw_binding(canvas: &mut Canvas, rect: Rect, text: &str, ground: theme::Rgb, s: Scale) {
    let w = text.chars().count() as i32 * small_char_width(s) + 6 * s;
    let plate = Rect::new(rect.x + (rect.w - w) / 2, rect.bottom() - 9 * s, w, 10 * s);
    fill_rounded(canvas, plate, theme::ink(), 3 * s);
    fill_rounded(canvas, plate.inset(s.px()), ground, 2 * s);
    canvas.small_text(plate.x + 3 * s, plate.text_top(s), text, s, theme::ink());
}

#[cfg(test)]
#[path = "session_jam_learn/tests.rs"]
mod tests;
