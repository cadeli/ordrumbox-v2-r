//! A value typed on a level lane of the song's automation: a right click on
//! one of its steps opens a menu that types or erases the level of its
//! segment; a right button dragged erases, as on any lane.

use super::Session;
use super::session_song::is_drag_start;
use crate::menu_action::AutomationAction;
use crate::panel::{Dropdown, Id};
use crate::scale::Scale;
use crate::ui_input::Button;
use ordrumbox_core::automation::{AutomationKind, AutomationStroke, step_label};

/// A level lane pressed with the right button, not dragged yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LanePress {
    lane: usize,
    step: u32,
    at: (i32, i32),
}

impl Session {
    /// Lane `lane` of the song shown sets a level.
    pub(super) fn is_level_lane(&self, lane: usize) -> bool {
        self.song()
            .and_then(|song| song.automations.get(lane))
            .is_some_and(|lane| lane.target().kind() == AutomationKind::Level)
    }

    /// The right button on `step` of level lane `lane`, at `at`.
    pub(super) fn press_lane_right(&mut self, lane: usize, step: u32, at: (i32, i32)) {
        self.song_panel.lane_press = Some(LanePress { lane, step, at });
    }

    /// The pointer moved with that button held: a drag erases from the step
    /// pressed; whether to redraw.
    pub(super) fn lane_press_move(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32), shift: bool) -> bool {
        let Some(press) = self.song_panel.lane_press else { return false };
        if !is_drag_start(press.at, x, y) {
            return false;
        }
        self.song_panel.lane_press = None;
        self.press_lane(size, press.lane, (press.step, press.at.1), Button::Right, shift);
        self.lane_paint_move(size, (x, y), shift);
        true
    }

    /// Released without a drag: the menu of the value there; whether it was pressed.
    pub(super) fn lane_press_release(&mut self) -> bool {
        let Some(LanePress { lane, step, at }) = self.song_panel.lane_press.take() else { return false };
        let Some(shown) = self.song().and_then(|song| song.automations.get(lane)) else { return true };
        let value = shown.value_at(step);
        let label = value.map_or_else(|| "as the pattern".to_owned(), |v| shown.target().value_label(v));
        let title = format!("{} {} at {}: {label}", shown.instrument(), shown.target().label(), step_label(step));
        let enter = (AutomationAction::EnterValue(lane, step), "Enter a value...".to_owned());
        let erase = value.map(|_| (AutomationAction::Erase(lane, step), "Erase".to_owned()));
        let menu = Dropdown::menu(Id::AutomationMenu, at.0, at.1, title, std::iter::once(enter).chain(erase));
        self.chrome.widgets.open_dropdown(menu);
        true
    }

    /// The entry of the level of lane `lane`'s segment at `step`.
    pub(super) fn lane_value_entry(&mut self, lane: usize, step: u32) {
        let Some(shown) = self.song().and_then(|song| song.automations.get(lane)) else { return };
        let title = format!("{} ({}):", shown.target().label(), shown.target().typed_unit());
        self.show_entry(Id::LaneValue(lane, step), None, title, String::new());
    }

    /// `text` typed for the segment of lane `lane` at `step`.
    pub(super) fn commit_lane_value(&mut self, lane: usize, step: u32, text: &str) {
        if text.is_empty() {
            return;
        }
        let Some(target) = self.song().and_then(|song| song.automations.get(lane)).map(|l| l.target()) else { return };
        match target.typed_value(text) {
            Some(value) => self.set_lane_segment(lane, step, Some(value)),
            None => self.message = format!("\"{text}\" is not a value in {}", target.typed_unit()),
        }
    }

    /// The segment of lane `lane` at `step` set to `value` (`None`: as the
    /// pattern has it). Where the lane sets nothing, the beat, measure or step
    /// the zoom selects.
    pub(super) fn set_lane_segment(&mut self, lane: usize, step: u32, value: Option<f64>) {
        let Some(base) = self.song().and_then(|song| song.automations.get(lane)).cloned() else { return };
        let count = self.song_step_count();
        let (first, last) = if base.value_at(step).is_some() {
            base.segment_at(step, count)
        } else {
            let snap = self.song_layout(self.chrome.panel_size).snap_steps().max(1);
            (step / snap * snap, (step / snap * snap + snap - 1).min(count - 1))
        };
        let key = format!("lane-value:{lane}:{}", self.editor.revision());
        let stroke = AutomationStroke::Fill(value);
        match self.editor.paint_automation(None, lane, &base, (first, last), stroke, &key) {
            Ok(()) => {
                let target = base.target();
                let label = value.map_or_else(|| "as the pattern".to_owned(), |v| target.value_label(v));
                let message = format!("{} {} {label} at {}", base.instrument(), target.label(), step_label(first));
                self.song_edit_result(Ok(message));
            }
            Err(message) => self.message = message,
        }
    }
}
