//! The keys and the typed text on the editors' widgets: the focused one,
//! the open list, the number entry.

use super::Session;
use super::session_panel::{PanelKey, control_name};
use super::session_pattern_tags::PatternPick;
use crate::control::{Spec, Stride};
use crate::edge::Edge;
use crate::panel::{self, BreedControl, ChordControl, Dropdown, Entry, Id, Item, Kind};
use crate::scale::Scale;
use ordrumbox_core::num;

impl Session {
    /// A key for the widgets (the focused one, the open list or entry);
    /// whether it was theirs.
    pub fn panel_key(&mut self, size: (i32, i32, Scale), key: PanelKey, shift: bool, ctrl: bool) -> bool {
        self.chrome.panel_size = size;
        if self.chrome.widgets.entry().is_some() {
            self.entry_key(key, shift);
            return true;
        }
        if self.chrome.widgets.dropdown().is_some() {
            self.dropdown_key(key);
            return true;
        }
        if self.chrome.widgets.lfo_popup.is_some() {
            self.lfo_popup_key(size, key, Stride::held(shift, ctrl), shift);
            return true;
        }
        self.focused_key(size, key, shift, ctrl)
    }

    /// A key while the number or text entry is open: it takes them all
    /// (Shift+Tab: a form's field before).
    pub(super) fn entry_key(&mut self, key: PanelKey, shift: bool) {
        let Some(entry) = self.chrome.widgets.entry_mut() else { return };
        match key {
            PanelKey::Enter => self.commit_entry(),
            PanelKey::Escape => self.chrome.widgets.close_entry(),
            PanelKey::Backspace => {
                if let Some(text) = entry.text_mut() {
                    text.pop();
                }
            }
            PanelKey::Space if entry.spec().is_none() => {
                if let Some(text) = entry.text_mut() {
                    text.push(' ');
                }
            }
            // A form's fields, round.
            PanelKey::Tab if shift => entry.step_field(-1),
            PanelKey::Tab | PanelKey::Down => entry.step_field(1),
            PanelKey::Up => entry.step_field(-1),
            _ => {}
        }
    }

    /// A key while a drop-down list is open: it takes them all.
    pub(super) fn dropdown_key(&mut self, key: PanelKey) {
        let Some(dropdown) = self.chrome.widgets.dropdown_mut() else { return };
        match key {
            PanelKey::Up => dropdown.step(-1),
            PanelKey::Down => dropdown.step(1),
            PanelKey::PageUp => dropdown.step(-10),
            PanelKey::PageDown => dropdown.step(10),
            PanelKey::Home => dropdown.step_to(Edge::Start),
            PanelKey::End => dropdown.step_to(Edge::End),
            // Right opens a submenu as Enter does.
            PanelKey::Enter | PanelKey::Right if key != PanelKey::Right || dropdown.opens_submenu() => {
                if let Some(at) = dropdown.picked() {
                    self.pick(at);
                }
            }
            // The filter's last character first, then back to the menu above.
            PanelKey::Backspace if dropdown.erase() => {}
            // The filter cleared first, then back (Escape closes the last one).
            PanelKey::Escape if dropdown.clear_filter() => {}
            PanelKey::Left | PanelKey::Backspace if dropdown.parent().is_some() => {
                self.chrome.widgets.dropdown_back();
            }
            PanelKey::Escape => {
                self.chrome.widgets.dropdown_back();
            }
            _ => {}
        }
    }

    /// A key for the focused widget; whether it was its.
    pub(super) fn focused_key(&mut self, size: (i32, i32, Scale), key: PanelKey, shift: bool, ctrl: bool) -> bool {
        let (width, height, scale) = size;
        let layout = self.panel_layout(width, height, scale);
        // A track's volume is a fader of the grid, set with the mouse; Tab
        // goes through the editors' widgets only.
        let focusable: Vec<Item> =
            layout.items.into_iter().filter(|i| !matches!(i.id, Some(Id::TrackVolume(_)))).collect();
        if key == PanelKey::Tab {
            let next = panel::next_focus(&focusable, self.chrome.widgets.focus, if shift { -1 } else { 1 });
            if next.is_none() {
                return false;
            }
            self.chrome.widgets.focus = next;
            self.breed_hover(next);
            self.sound_map_hover(next);
            return true;
        }
        let Some(id) = self.chrome.widgets.focus else { return false };
        let Some(item) = panel::find(&focusable, id).cloned() else {
            self.chrome.widgets.focus = None;
            return false;
        };
        if key == PanelKey::Escape {
            self.chrome.widgets.focus = None;
            return true;
        }
        self.widget_key(item, key, Stride::held(shift, ctrl), size.2)
    }

    /// A key for the focused widget `item`, by what it is; whether it was its.
    pub(super) fn widget_key(&mut self, item: Item, key: PanelKey, stride: Stride, scale: Scale) -> bool {
        let Some(id) = item.id else { return false };
        if id == Id::Chord(ChordControl::Wheel) {
            return self.chord_wheel_key(key);
        }
        let opens = key == PanelKey::Enter;
        match item.kind {
            Kind::Value { spec, value, .. } => {
                let value = self.turned_from(id, value);
                if key == PanelKey::Enter {
                    self.open_entry(id, spec, value);
                    return true;
                }
                let Some(delta) = arrow_delta(key, UpKey::Raises) else { return false };
                let v = spec.nudge(value, delta > 0, stride);
                if v != value {
                    self.set_value(id, v);
                }
                true
            }
            Kind::Select { values, labels, selected } | Kind::Screen { values, labels, selected, .. } => {
                self.list_key(id, item.rect, (values, labels, selected), key, UpKey::Previous)
            }
            // As its ▲ and ▼: up is the next one; Enter opens the list on its screen.
            Kind::Spin { values, labels, selected, .. } => {
                let screen = panel::spin_parts(item.rect, scale)[1];
                self.list_key(id, screen, (values, labels, selected), key, UpKey::Raises)
            }
            Kind::TwoState { values, selected, .. } => {
                let to = match arrow_delta(key, UpKey::Previous) {
                    Some(delta) => usize::from(delta > 0),
                    None if opens => 1 - selected.min(1),
                    None => return false,
                };
                if to != selected
                    && let Some(value) = values.get(to)
                {
                    self.select(id, value);
                }
                true
            }
            _ if opens => {
                self.activate(id);
                true
            }
            _ => false,
        }
    }

    /// A key for a list widget `id` (a select, a screen, a spin box): an
    /// arrow moves through its `values`, Enter opens them under
    /// `rect`; whether it was its.
    fn list_key(
        &mut self,
        id: Id,
        rect: crate::rect::Rect,
        (values, labels, selected): (Vec<String>, Vec<String>, usize),
        key: PanelKey,
        up: UpKey,
    ) -> bool {
        if key == PanelKey::Enter {
            self.open_select(id, rect, values, labels, selected);
            return true;
        }
        let Some(delta) = arrow_delta(key, up) else { return false };
        if let Some(value) = select_value_at(&values, selected, delta) {
            self.select(id, value);
        }
        true
    }

    /// A typed character (the number entry, the open list's filter).
    pub fn panel_text(&mut self, c: char) -> bool {
        if let Some(entry) = self.chrome.widgets.entry_mut() {
            let accepted = match entry.spec() {
                Some(_) => is_number_char(c),
                None => !c.is_control(),
            };
            if accepted && let Some(text) = entry.text_mut() {
                text.push(c);
            }
            return true;
        }
        if let Some(dropdown) = self.chrome.widgets.dropdown_mut() {
            if !c.is_control() {
                dropdown.type_char(c);
            }
            return true;
        }
        if let Some(popup) = &mut self.chrome.widgets.lfo_popup {
            if is_number_char(c) {
                popup.type_char(c);
            }
            return true;
        }
        false
    }

    /// The list of select `id`, under `rect`; a kit sample's or a track's
    /// instrument opens the instrument menus instead, its categories first,
    /// and a synth preset's the preset menus, its instruments and styles first.
    pub(super) fn open_select(
        &mut self,
        id: Id,
        rect: crate::rect::Rect,
        values: Vec<String>,
        labels: Vec<String>,
        selected: usize,
    ) {
        match id {
            Id::KitSampleInstrument(sample) => self.kit_instrument_menu(sample, rect),
            Id::Instrument => self.instrument_menu(values.get(selected).map_or("", String::as_str), rect),
            Id::PatternList => self.open_pattern_styles(rect, PatternPick::Show),
            Id::Synth | Id::SynthPreset | Id::Breed(BreedControl::Other) => {
                self.synth_preset_menu(id, values.get(selected).map_or("", String::as_str), rect);
            }
            _ => self.chrome.widgets.open_dropdown(Dropdown::new(id, rect, values, labels, selected)),
        }
    }

    // ─── Number entry ────────────────────────────────────────────────────────

    /// Open the typed-number entry: `Enter value for LABEL (min–max unit):`.
    pub(super) fn open_entry(&mut self, id: Id, spec: Spec, value: f64) {
        let (label, unit) = (self.control_title(id), control_name(id).1);
        let unit = spec.shown_unit().unwrap_or(unit);
        let unit = if unit.is_empty() { String::new() } else { format!(" {unit}") };
        let (min, max) = (num::text(spec.shown(spec.min)), num::text(spec.shown(spec.max)));
        let title = format!("Enter value for {label} ({min}–{max}{unit}):");
        let text = num::text(spec.shown(value));
        self.show_entry(id, Some(spec), title, text);
    }

    /// The entry of `id` (a number by `spec`, else a text), titled `title`,
    /// holding `text`, opened at the mouse.
    pub(super) fn show_entry(&mut self, id: Id, spec: Option<Spec>, title: String, text: String) {
        let at = self.chrome.widgets.window_pointer;
        self.chrome.widgets.open_entry(Entry::new(id, spec, title, text, at));
    }

    /// A click beside the open entry: what was typed in it is set, and an
    /// entry left as it opened only closes.
    pub(super) fn leave_entry(&mut self) {
        if self.chrome.widgets.entry().is_some_and(Entry::is_changed) {
            self.commit_entry();
        } else {
            self.chrome.widgets.close_entry();
        }
    }

    /// The number or text typed in the open entry, set on its control.
    pub(super) fn commit_entry(&mut self) {
        let Some(entry) = self.chrome.widgets.take_entry() else { return };
        if entry.is_form() {
            let texts: Vec<&str> = entry.texts().collect();
            return self.commit_form(entry.id(), &texts);
        }
        let Some(spec) = entry.spec() else { return self.commit_text(entry.id(), entry.text()) };
        self.set_typed_number(entry.id(), spec, entry.text());
    }

    /// Control `id`, of range `spec`, set to the number `typed`; nothing typed leaves it.
    pub(super) fn set_typed_number(&mut self, id: Id, spec: Spec, typed: &str) {
        let typed = typed.trim();
        if typed.is_empty() {
            return;
        }
        match typed.parse::<f64>().ok().filter(|n| n.is_finite()) {
            Some(number) => self.set_value(id, spec.typed(spec.typed_shown(number))),
            None => self.say(format!("\"{typed}\" is not a number")),
        }
    }
}

/// Whether `c` is part of a typed number.
const fn is_number_char(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')
}

/// What the Up key does on a widget: raise its value (a knob, a spin box, as
/// their ▲), or go to the item above in a list drawn top down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UpKey {
    Raises,
    Previous,
}

/// The way an arrow, + or − moves a widget whose Up key does `up`: +1 toward
/// its end, −1 toward its start; `None` for another key. Right and + always
/// go forward.
fn arrow_delta(key: PanelKey, up: UpKey) -> Option<isize> {
    let up_delta = match up {
        UpKey::Raises => 1,
        UpKey::Previous => -1,
    };
    match key {
        PanelKey::Right | PanelKey::Plus => Some(1),
        PanelKey::Left | PanelKey::Minus => Some(-1),
        PanelKey::Up => Some(up_delta),
        PanelKey::Down => Some(-up_delta),
        _ => None,
    }
}

/// The value of a select `delta` lines from `selected`, held at its ends;
/// `None` when that is the one selected, or the select is empty.
pub(super) fn select_value_at(values: &[String], selected: usize, delta: isize) -> Option<&String> {
    let last = values.len().checked_sub(1)?;
    let at = selected.saturating_add_signed(delta).min(last);
    if at == selected { None } else { values.get(at) }
}

#[cfg(test)]
mod tests {
    use super::{PanelKey, UpKey, arrow_delta, select_value_at};

    #[test]
    fn up_raises_a_knob_and_goes_back_in_a_list() {
        let keys = [PanelKey::Up, PanelKey::Down, PanelKey::Left, PanelKey::Right, PanelKey::Minus, PanelKey::Plus];
        let deltas = |up| keys.map(|key| arrow_delta(key, up));
        assert_eq!(deltas(UpKey::Raises), [1, -1, -1, 1, -1, 1].map(Some));
        assert_eq!(deltas(UpKey::Previous), [-1, 1, -1, 1, -1, 1].map(Some));
        assert_eq!(arrow_delta(PanelKey::Enter, UpKey::Raises), None);
    }

    #[test]
    fn a_select_moves_and_stops_at_its_ends() {
        let values: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(select_value_at(&values, 0, 1).map(String::as_str), Some("b"));
        assert_eq!(select_value_at(&values, 1, 5).map(String::as_str), Some("c"));
        assert_eq!(select_value_at(&values, 1, -5).map(String::as_str), Some("a"));
        assert_eq!(select_value_at(&values, 2, 1), None, "held at its end");
        assert_eq!(select_value_at(&[], 0, 1), None, "an empty select (no synth preset) does not panic");
    }
}
