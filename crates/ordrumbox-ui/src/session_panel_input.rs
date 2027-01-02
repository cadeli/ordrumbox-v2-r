//! The mouse, the wheel and the keys on the editors' widgets: what a click,
//! a drag, a hover, a key or a typed number on them does.

use crate::scale::Scale;
use ordrumbox_core::json::Value;
use ordrumbox_core::num;
use ordrumbox_logic::UndoStep;

use super::Session;
use super::session_chrome::{Drag, GridHold};
use super::session_panel::history_label;
use super::session_panel_keys::select_value_at;
use super::session_perform_hold::{Holder, PerformControl};
use crate::control::{Spec, Stride, Style};
use crate::menu_action::ControlAction;
use crate::panel::{self, ChordControl, Dropdown, Id, Item, Kind};
use crate::ui_input::Button;
use std::time::Instant;

/// Which texts a value control shows beside it: a label, a value.
#[derive(Debug, Clone, Copy)]
struct Captions {
    labelled: bool,
    valued: bool,
}

impl Session {
    // ─── The mouse ───────────────────────────────────────────────────────────

    /// A press at `(x, y)`; whether the widgets took it.
    pub fn mouse_down(&mut self, size: (i32, i32, Scale), x: i32, y: i32, button: Button, shift: bool) -> bool {
        self.point_at((x, y));
        let (width, height, scale) = size;
        if let Some(dropdown) = self.chrome.widgets.take_dropdown() {
            self.press_dropdown(dropdown, size, (x, y), button);
            return true;
        }
        if let Some(entry) = self.chrome.widgets.entry_mut() {
            if entry.rect(width, height, scale).contains(x, y) {
                entry.click(x, y, width, height, scale);
            } else {
                // What was typed is kept, as a list's choice is; Esc leaves it.
                self.leave_entry();
            }
            return true;
        }
        self.chrome.panel_size = size;
        if self.press_beside_lfo_popup(size, (x, y), button) {
            return true;
        }
        let is_on_popup = self.chrome.widgets.lfo_popup.as_ref().is_some_and(|popup| popup.rect(size).contains(x, y));
        if button == Button::Left && !is_on_popup && self.press_wave_handle(size, x, y) {
            return true;
        }
        let layout = self.panel_layout(width, height, scale);
        let Some(item) = panel::item_at(&layout.items, x, y).cloned() else {
            self.chrome.widgets.focus = None;
            // A click on the track editor's background is its own.
            return layout.right > 0 && x >= width - layout.right;
        };
        let Some(id) = item.id else { return false };
        if matches!(id, Id::Jam(panel::JamControl::Track(_))) && self.is_on_stage_grip(size, x, y) {
            // Painted over the name: the stage takes it.
            return false;
        }
        if let Id::TrackVolume(t) = id
            && self.is_grid_shown()
        {
            self.select_track(t);
        }
        if button == Button::Left && self.learn_press(id) {
            return true;
        }
        if button == Button::Right {
            // A knob or a slider: the popup of its value and its LFO, or its
            // menu when it takes none (type a value, its default, copy,
            // paste). The other widgets have no menu of their own.
            let is_value = matches!(item.kind, Kind::Value { .. });
            if let Some((index, t)) = self.lfo_place(id).filter(|_| is_value) {
                self.open_lfo_popup(index, t, item.rect);
            } else if is_value {
                self.control_menu(id, x, y);
            } else if let Id::Jam(panel::JamControl::Track(t)) | Id::MixerName(t) = id {
                self.select_track(t);
                self.track_menu(t, x, y);
            }
            return true;
        }
        let now = Instant::now();
        if let Some(control) = PerformControl::of(id) {
            self.press_perform(control, Holder::Pointer, now);
            return true;
        }
        let double = self.chrome.widgets.last_click.is_double(id, now);
        self.press_item(item, id, (x, y), (scale, shift, double));
        true
    }

    /// A left press at `(x, y)` on `item`, widget `id`: what it is does it
    /// (`double`: the second click of a double-click).
    fn press_item(&mut self, item: Item, id: Id, (x, y): (i32, i32), (scale, shift, double): (Scale, bool, bool)) {
        match item.kind {
            Kind::Value { spec, value, ref label, ref text, .. } => {
                self.chrome.widgets.focus = Some(id);
                self.press_value(
                    &item,
                    (id, spec, self.turned_from(id, value)),
                    Captions { labelled: label.is_some(), valued: !text.is_empty() },
                    (x, y),
                    (scale, shift, double),
                );
            }
            Kind::Select { values, labels, selected } | Kind::Screen { values, labels, selected, .. } => {
                self.chrome.widgets.focus = Some(id);
                self.open_select(id, item.rect, values, labels, selected);
            }
            Kind::Spin { values, selected, .. } => {
                self.chrome.widgets.focus = Some(id);
                self.press_spin(item.rect, (id, values, selected), (x, y), (scale, shift));
            }
            Kind::TwoState { values, selected, .. } => {
                self.chrome.widgets.focus = Some(id);
                let half = panel::two_state_half_at(item.rect, x);
                if half != selected {
                    self.select(id, &values[half]);
                }
            }
            _ if id == Id::Chord(ChordControl::Wheel) => self.press_chord_wheel(item.rect, (x, y), (scale, double)),
            _ => self.activate(id),
        }
    }

    /// A press on choice spin `rect` (`id`, its options and the one shown) at
    /// `(x, y)`: its ▲ or ▼ steps, its screen is held (a drag steps, a
    /// click opens its list: `session_spin.rs`).
    fn press_spin(
        &mut self,
        rect: crate::rect::Rect,
        (id, values, selected): (Id, Vec<String>, usize),
        (x, y): (i32, i32),
        (scale, shift): (Scale, bool),
    ) {
        let [down, screen, up] = panel::spin_parts(rect, scale);
        if let Some(delta) = self.step_button([(down, -1), (up, 1)], x, y) {
            if let Some(value) = select_value_at(&values, selected, delta) {
                self.select(id, value);
            }
        } else if screen.contains(x, y) {
            self.hold_spin(id, selected, y, shift);
        }
    }

    /// The value of the button of `buttons` at `(x, y)`, if any: a button is
    /// one step a click, however fast the clicks, never a double-click.
    fn step_button<T: Copy>(&mut self, buttons: [(crate::rect::Rect, T); 2], x: i32, y: i32) -> Option<T> {
        let (_, value) = buttons.into_iter().find(|(r, _)| r.contains(x, y))?;
        self.chrome.widgets.last_click.forget();
        Some(value)
    }

    /// A press at `at` while `dropdown` is open: on its scroll bar (its thumb
    /// follows the mouse), on one of its lines, on a menu above it, or
    /// elsewhere (it closes). A line is picked by a left click.
    fn press_dropdown(&mut self, mut dropdown: Dropdown, size: (i32, i32, Scale), at: (i32, i32), button: Button) {
        let left = button == Button::Left;
        let (width, height, scale) = size;
        let (x, y) = at;
        if dropdown.scroll_bar(width, height, scale).is_some_and(|bar| bar.contains(x, y)) {
            if left {
                dropdown.hold_bar(true);
                dropdown.bar_to(size, y);
            }
            self.chrome.widgets.show_dropdown(dropdown);
        } else if let Some(i) = dropdown.option_at(width, height, scale, x, y) {
            self.chrome.widgets.show_dropdown(dropdown);
            if left {
                self.pick(i);
            }
        } else if let Some((menu, i)) = dropdown.parent_at(width, height, scale, x, y) {
            // Back to a menu above: its submenus close, a line of it is picked.
            self.chrome.widgets.show_dropdown(menu);
            if let (true, Some(i)) = (left, i) {
                self.pick(i);
            }
        }
    }

    /// Control `id` given back its default: `None` unsets its setting (a
    /// compose setting follows its style again).
    pub(super) fn reset_value(&mut self, id: Id, default: Option<f64>) {
        if let Some(value) = default {
            return self.set_value(id, value);
        }
        let (Id::Compose(key), Some(t)) = (id, self.editor_track()) else { return };
        let name = self.track_name(t);
        self.update_track(t, &[(key, Value::Null)], &format!("{} on {name}", history_label(id)), UndoStep::Joined);
    }

    /// A press on a knob, slider or stepper `item` (`id`, its `spec`, its
    /// `value` and its captions) at `(x, y)`: a step, a reset on a double
    /// click, or the start of a drag.
    fn press_value(
        &mut self,
        item: &Item,
        (id, spec, value): (Id, Spec, f64),
        Captions { labelled, valued }: Captions,
        (x, y): (i32, i32),
        (scale, shift, double): (Scale, bool, bool),
    ) {
        if spec.style == Style::Stepper {
            let [down, field, up] = panel::stepper_parts(item.rect, labelled, scale);
            if is_on_label(x, down.x, scale) {
                self.select_row(id);
                return;
            }
            if let Some(up) = self.step_button([(down, false), (up, true)], x, y) {
                self.set_value(id, spec.nudge(value, up, Stride::Normal));
                return;
            }
            if !field.contains(x, y) {
                return;
            }
        }
        if double {
            // Double-click: the default value.
            self.chrome.widgets.last_click.forget();
            self.reset_value(id, spec.default);
            return;
        }
        let mut drag = Drag { id, spec, start: value, x, y, bar: None };
        // A slider's or a fader's bar, and where along it the press is.
        let pressed = match spec.style {
            Style::Slider => {
                let (left, w) = panel::slider_bar(item.rect, labelled, valued, scale);
                if is_on_label(x, left, scale) {
                    self.select_row(id);
                    return;
                }
                Some(((left, w), slider_fraction(x, left, w)))
            }
            Style::Fader => {
                let (top, h) = panel::fader_bar(item.rect, scale);
                Some(((top, h), fader_fraction(y, top, h)))
            }
            _ => None,
        };
        self.editor.start_gesture();
        // Shift drags finely, from the value: the bar does not follow the mouse.
        if let Some((bar, fraction)) = pressed
            && !shift
        {
            drag.bar = Some(bar);
            drag.start = spec.slider_at(fraction);
            self.set_value(id, drag.start);
        }
        self.chrome.widgets.drag = Some(drag);
    }

    /// The mouse moved; whether to redraw.
    pub fn mouse_move(&mut self, size: (i32, i32, Scale), x: i32, y: i32, shift: bool) -> bool {
        self.point_at((x, y));
        if let Some(held) = self.held() {
            return self.held_move(held, size, (x, y), shift);
        }
        let (width, height, scale) = size;
        if let Some(dropdown) = self.chrome.widgets.dropdown_mut() {
            if dropdown.is_bar_held() {
                return dropdown.bar_to(size, y);
            }
            if let Some(i) = dropdown.option_at(width, height, scale, x, y).filter(|&i| i != dropdown.at()) {
                dropdown.highlight(i);
                return true;
            }
            return false;
        }
        self.control_drag_move(size, x, y, shift)
    }

    /// The mouse is at `at`: in the window under an open list or entry, else over the UI.
    fn point_at(&mut self, at: (i32, i32)) {
        let is_in_window = self.is_list_or_entry_open();
        let widgets = &mut self.chrome.widgets;
        widgets.window_pointer = if is_in_window { at } else { widgets.part.point_in_window(at) };
        if !is_in_window {
            widgets.pointer = at;
        }
    }

    /// The mouse moved with a knob, slider, stepper or fader held: its value
    /// follows (finer with `shift` on a knob); whether to redraw.
    fn control_drag_move(&mut self, size: (i32, i32, Scale), x: i32, y: i32, shift: bool) -> bool {
        let Some(drag) = self.chrome.widgets.drag else { return false };
        let layout = self.panel_layout(size.0, size.1, size.2);
        let item = panel::find(&layout.items, drag.id);
        let value = match (drag.spec.style, drag.bar) {
            (Style::Knob, _) => drag.spec.drag(drag.start, f64::from(drag.y - y), Stride::held(shift, false)),
            (Style::Stepper, _) => drag.spec.drag(drag.start, f64::from(drag.y - y), Stride::Normal),
            (Style::Slider, Some((left, w))) => drag.spec.slider_at(slider_fraction(x, left, w)),
            (Style::Slider, None) => {
                let w = bar_length(item, size.2).max(1);
                drag.spec.slider_fine(drag.start, f64::from(x - drag.x) / f64::from(w))
            }
            (Style::Fader, Some((top, h))) => drag.spec.slider_at(fader_fraction(y, top, h)),
            (Style::Fader, None) => {
                let h = bar_length(item, size.2).max(1);
                drag.spec.slider_fine(drag.start, f64::from(drag.y - y) / f64::from(h))
            }
        };
        // Only a value that moved.
        let current = item.and_then(|item| match item.kind {
            Kind::Value { value, .. } => Some(self.turned_from(drag.id, value)),
            _ => None,
        });
        if current != Some(value) {
            self.set_value(drag.id, value);
            return true;
        }
        false
    }

    pub fn mouse_up(&mut self) {
        self.chrome.widgets.drag = None;
        if let Some(dropdown) = self.chrome.widgets.dropdown_mut() {
            dropdown.hold_bar(false);
        }
        self.song_panel.release_bar();
        self.kit_editor.list_mut().release_bar();
        self.release_mixer_bar();
        self.release_synth_matrix_bar();
        match self.chrome.grid_hold.take() {
            Some(GridHold::Zone(drag)) => self.zone_release(drag),
            Some(GridHold::Cell(drag)) => self.cell_release(drag),
            Some(GridHold::Chord(drag)) => self.chord_release(drag),
            Some(GridHold::Surface(hold)) => self.surface_release(hold),
            _ => {}
        }
        self.roll_release();
        self.release_wave_handle();
        self.release_spin();
        self.release_perform(Holder::Pointer, None, Instant::now());
        self.editor.end_gesture();
    }

    /// The right-click menu of a knob or a slider: type a value, its
    /// default, copy it, paste one copied.
    fn control_menu(&mut self, id: Id, x: i32, y: i32) {
        let lines = [
            (ControlAction::Type, "Type a value..."),
            (ControlAction::Default, "Default value"),
            (ControlAction::Copy, "Copy value"),
            (ControlAction::Paste, "Paste value"),
        ]
        .map(|(action, label)| (action, label.to_owned()));
        let menu = Dropdown::menu(Id::ControlMenu, x, y, self.control_title(id), lines).with_control(id);
        self.chrome.widgets.open_dropdown(menu);
    }

    /// A line of a control's right-click menu picked (`control`: whose).
    pub(super) fn control_menu_pick(&mut self, action: ControlAction, control: Option<Id>) {
        let Some(id) = control else { return };
        let size = self.chrome.panel_size;
        let layout = self.panel_layout(size.0, size.1, size.2);
        let Some(item) = panel::find(&layout.items, id) else { return };
        let Kind::Value { spec, value: current, .. } = item.kind else { return };
        if action == ControlAction::Type {
            self.chrome.widgets.focus = Some(id);
        }
        self.control_action(action, (id, spec, current));
    }

    /// `action` on control `id`, of range `spec`, at the value `current`.
    pub(super) fn control_action(&mut self, action: ControlAction, (id, spec, current): (Id, Spec, f64)) {
        match action {
            ControlAction::Type => self.open_entry(id, spec, current),
            ControlAction::Default => self.reset_value(id, spec.default),
            ControlAction::Copy => {
                self.chrome.widgets.copied_value = Some(spec.shown(current));
                self.message = format!("value {} copied", num::text(spec.shown(current)));
            }
            ControlAction::Paste => match self.chrome.widgets.copied_value {
                Some(copied) if (spec.shown(spec.min)..=spec.shown(spec.max)).contains(&copied) => {
                    self.set_value(id, spec.typed_shown(copied));
                }
                Some(copied) => {
                    self.message = format!(
                        "{} is out of this value's {}–{}",
                        num::text(copied),
                        num::text(spec.shown(spec.min)),
                        num::text(spec.shown(spec.max))
                    )
                }
                None => self.message = "no value copied".into(),
            },
        }
    }

    /// The wheel over the widgets (one notch: one step); whether it was
    /// theirs. Over a control it is only theirs: the window never scrolls
    /// under a knob a wheel turn would turn, a fine delta included.
    pub fn wheel(&mut self, size: (i32, i32, Scale), x: i32, y: i32, lines: isize, shift: bool, ctrl: bool) -> bool {
        if let Some(dropdown) = self.chrome.widgets.dropdown_mut() {
            dropdown.scroll(-lines);
            return true;
        }
        if self.chrome.widgets.entry().is_some() {
            return false;
        }
        let (width, height, scale) = size;
        let layout = self.panel_layout(width, height, scale);
        let Some(item) = panel::item_at(&layout.items, x, y).cloned() else {
            return self.mixer_wheel(size, x, y, lines) || self.synth_matrix_wheel(size, x, y, lines);
        };
        let Some(id) = item.id else { return false };
        match item.kind {
            Kind::Value { spec, value, .. } => {
                let value = self.turned_from(id, value);
                let mut v = value;
                for _ in 0..lines.unsigned_abs() {
                    v = spec.nudge(v, lines > 0, Stride::held(shift, ctrl));
                }
                if v != value {
                    self.set_value(id, v);
                }
            }
            Kind::Select { values, selected, .. }
            | Kind::Screen { values, selected, .. }
            | Kind::Spin { values, selected, .. } => {
                if let Some(value) = select_value_at(&values, selected, lines) {
                    self.select(id, value);
                }
            }
            // Its values are an array, not a `Vec`: an arm of its own.
            Kind::TwoState { values, selected, .. } => {
                if let Some(value) = select_value_at(&values, selected, lines) {
                    self.select(id, value);
                }
            }
            _ => {}
        }
        true
    }
}

/// The length of the bar of slider `item`, or of the groove of a fader.
fn bar_length(item: Option<&Item>, scale: Scale) -> i32 {
    match item {
        Some(Item { rect, kind: Kind::Value { spec, .. }, .. }) if spec.style == Style::Fader => {
            panel::fader_bar(*rect, scale).1
        }
        Some(Item { rect, kind: Kind::Value { label, text, .. }, .. }) => {
            panel::slider_bar(*rect, label.is_some(), !text.is_empty(), scale).1
        }
        _ => 1,
    }
}

/// Where `x` is along a slider's bar from `left`, `width` wide: 0 at its left end, 1 at its right.
fn slider_fraction(x: i32, left: i32, width: i32) -> f64 {
    f64::from(x - left) / f64::from(width.max(1))
}

/// Where `y` is up a fader's groove `height` high from `top`, 0 at its foot to 1 at its top.
fn fader_fraction(y: i32, top: i32, height: i32) -> f64 {
    1.0 - f64::from(y - top) / f64::from(height.max(1))
}

/// The gap between a control's label and its control, per scale unit.
const LABEL_GAP: i32 = 2;

/// Whether `x` is on the label left of a control that starts at `start`:
/// a press there selects the row.
fn is_on_label(x: i32, start: i32, scale: Scale) -> bool {
    x < start - LABEL_GAP * scale
}

#[cfg(test)]
mod tests {
    use super::fader_fraction;

    #[test]
    fn a_fader_is_full_at_its_top_and_empty_at_its_foot() {
        assert_eq!(fader_fraction(10, 10, 100), 1.0);
        assert_eq!(fader_fraction(110, 10, 100), 0.0);
        assert_eq!(fader_fraction(60, 10, 100), 0.5);
    }
}
