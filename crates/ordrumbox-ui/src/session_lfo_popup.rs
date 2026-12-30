//! The LFO popup in the session: the control it opens from, what its keys
//! and its buttons do, and the range of each LFO shown on its control.

use ordrumbox_core::AutomationTarget;
use ordrumbox_core::json::Value;
use ordrumbox_core::lfo::{SYNC_RATES, WAVE_NAMES};
use ordrumbox_logic::UndoStep;

use super::Session;
use super::session_panel::{PanelKey, PanelLayout};
use crate::control::{Spec, Stride, Style};
use crate::editors::{self, DECAY_KEY, LfoView};
use crate::lfo_popup::{LfoPopup, Shown};
use crate::lfo_wave::LaneLfo;
use crate::menu_action::ControlAction;
use crate::panel::{self, Dropdown, Id, Item, Kind, LfoControl, SwingPath};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::ui_input::Button;

impl Session {
    /// The setting control `id` shows that an LFO can move: its place in
    /// `LFO_TARGETS`, and its track.
    pub(super) fn lfo_place(&self, id: Id) -> Option<(u8, usize)> {
        let (t, key) = match id {
            Id::MixerKnob(t, key) => (t, key),
            Id::TrackVolume(t) => (t, "volume"),
            Id::KnobBar(key) | Id::Fx(key) | Id::Generation(key) => (self.editor_track()?, key),
            Id::Decay => (self.editor_track()?, DECAY_KEY),
            _ => return None,
        };
        Some((editors::lfo_index(key)?, t))
    }

    /// The LFO popup of target `index` on track `t`, beside `anchor`; the
    /// track is the one edited.
    pub(super) fn open_lfo_popup(&mut self, index: u8, t: usize, anchor: Rect) {
        self.select_track(t);
        self.chrome.widgets.focus = None;
        self.chrome.widgets.close_popup();
        self.chrome.widgets.lfo_popup = Some(LfoPopup::new(index, (self.pattern_index, t), anchor));
    }

    /// The popup of target `index`, beside its row of the LFO tab.
    pub(super) fn edit_listed_lfo(&mut self, t: usize, index: u8) {
        let Some(led) = self.shown_rect(Id::LfoPower(index)) else { return };
        self.open_lfo_popup(index, t, led);
    }

    /// The + ADD LFO list, under its button.
    pub(super) fn open_lfo_list(&mut self, t: usize) {
        let (Some(track), Some(rect)) = (self.track(t), self.shown_rect(Id::LfoAdd)) else { return };
        let (values, labels) = editors::lfo_choices(track);
        self.chrome.widgets.open_dropdown(Dropdown::new(Id::LfoAdd, rect, values, labels, 0));
    }

    /// The setting chosen in the + ADD LFO list: its LFO on, and its popup.
    pub(super) fn add_lfo(&mut self, t: usize, index: u8) {
        let is_on = self.track(t).and_then(|track| LfoView::new(track, index)).is_some_and(|lfo| lfo.is_on());
        if !is_on {
            self.activate(Id::LfoPower(index));
        }
        self.edit_listed_lfo(t, index);
    }

    /// The popup open, and the name of its track.
    pub(super) fn lfo_popup_track(&self) -> Option<(LfoPopup, String)> {
        let popup = self.chrome.widgets.lfo_popup.clone()?;
        let name = self.track_name(popup.place().1);
        Some((popup, name))
    }

    /// `open`, as [`Self::lfo_popup_track`] gave it before an undo, open again
    /// if its track is still in its place.
    pub(super) fn keep_lfo_popup(&mut self, open: Option<(LfoPopup, String)>) {
        let Some((popup, name)) = open else { return };
        let (p, t) = popup.place();
        if p == self.pattern_index && self.track(t).is_some_and(|track| track.name == name) {
            self.chrome.widgets.lfo_popup = Some(popup);
        }
    }

    /// Whether the LFO popup is open, no list or entry over it.
    #[must_use]
    pub fn is_lfo_popup_on_top(&self) -> bool {
        let widgets = &self.chrome.widgets;
        widgets.lfo_popup.is_some() && widgets.dropdown().is_none() && widgets.entry().is_none()
    }

    /// Where control `id` is in the window.
    pub(super) fn shown_rect(&self, id: Id) -> Option<Rect> {
        let (width, height, scale) = self.chrome.panel_size;
        panel::find(&self.panel_layout(width, height, scale).items, id).map(|item| item.rect)
    }

    /// The popup closed when its track is no longer the one edited.
    pub(super) fn close_stale_lfo_popup(&mut self) {
        let edited = self.editor_track().map(|t| (self.pattern_index, t));
        if self.chrome.widgets.lfo_popup.as_ref().is_some_and(|popup| Some(popup.place()) != edited) {
            self.chrome.widgets.lfo_popup = None;
        }
    }

    /// The popup's controls, over those of `layout`.
    pub(super) fn lfo_popup_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale)) {
        layout.over = layout.items.len();
        let Some(popup) = &self.chrome.widgets.lfo_popup else { return };
        let (_, t) = popup.place();
        let (Some(track), Some(target)) = (self.track(t), popup.target()) else { return };
        let shown = Shown { track, setting: self.own_setting(t, target.prop.key), tick: self.playback.tick() };
        layout.items.extend(popup.items(shown, size));
    }

    /// Setting `key` of track `t`, whatever its LFO makes of it now.
    fn own_setting(&self, t: usize, key: &str) -> f64 {
        if key == DECAY_KEY {
            return self.track_decay(t);
        }
        self.track(t).map_or(0.0, |track| editors::number(track, key))
    }

    /// The value control `id` is turned from, `shown` on it: its own setting
    /// where an LFO moves what it shows.
    pub(super) fn turned_from(&self, id: Id, shown: f64) -> f64 {
        let Some((index, t)) = self.lfo_place(id).filter(|&(index, t)| self.swing_of(index, t).is_some()) else {
            return shown;
        };
        editors::lfo_target(index).map_or(shown, |target| self.own_setting(t, target.prop.key))
    }

    /// The control that sets the popup's setting, its range and its value.
    fn popup_setting(&self) -> Option<(Id, Spec, f64)> {
        let popup = self.chrome.widgets.lfo_popup.as_ref()?;
        let ((_, t), target) = (popup.place(), popup.target()?);
        let key = target.prop.key;
        let id = match key {
            DECAY_KEY => Id::Decay,
            "volume" | "pan" | "transpose" => Id::KnobBar(key),
            "probability" => Id::Generation(key),
            "echoSend" | "reverbSend" => Id::MixerKnob(t, key),
            _ => Id::Fx(key),
        };
        Some((id, target.spec(), self.own_setting(t, key)))
    }

    /// A press at `at` while the popup is open, outside of it: it closes, but
    /// for the transport and its own control, which are used beside it.
    /// Whether the press ends there; a right click goes on to what it is on.
    pub(super) fn press_beside_lfo_popup(&mut self, size: (i32, i32, Scale), at: (i32, i32), button: Button) -> bool {
        let Some(popup) = &self.chrome.widgets.lfo_popup else { return false };
        if popup.rect(size).contains(at.0, at.1) {
            return false;
        }
        let own = (popup.index(), popup.place().1);
        let layout = self.panel_layout(size.0, size.1, size.2);
        let under = panel::item_at(&layout.items, at.0, at.1).and_then(|item| item.id);
        if under == Some(Id::Transport) || under.and_then(|id| self.lfo_place(id)) == Some(own) {
            return false;
        }
        self.chrome.widgets.lfo_popup = None;
        button == Button::Left
    }

    /// A key while the popup is open: a number typed sets its value, Tab goes
    /// round its controls, which take the arrows and Enter.
    pub(super) fn lfo_popup_key(&mut self, size: (i32, i32, Scale), key: PanelKey, stride: Stride, is_back: bool) {
        let layout = self.panel_layout(size.0, size.1, size.2);
        let items = &layout.items[layout.over..];
        let focused = self.chrome.widgets.focus.and_then(|id| panel::find(items, id)).cloned();
        let Some(popup) = &mut self.chrome.widgets.lfo_popup else { return };
        match (key, focused) {
            (PanelKey::Escape, _) => self.chrome.widgets.lfo_popup = None,
            (PanelKey::Backspace, _) => popup.erase(),
            (PanelKey::Tab, _) => {
                let delta = if is_back { -1 } else { 1 };
                self.chrome.widgets.focus = panel::next_focus(items, self.chrome.widgets.focus, delta);
            }
            (PanelKey::Enter, _) if popup.typed().is_some() => self.commit_lfo_popup(),
            (_, Some(item)) => {
                self.widget_key(item, key, stride, size.2);
            }
            (PanelKey::Enter, None) => self.chrome.widgets.lfo_popup = None,
            _ => {}
        }
    }

    /// The number typed in the popup set on its setting, and the popup closed.
    fn commit_lfo_popup(&mut self) {
        let setting = self.popup_setting();
        let Some(popup) = self.chrome.widgets.lfo_popup.take() else { return };
        let (Some((id, spec, _)), Some(typed)) = (setting, popup.typed()) else { return };
        self.set_typed_number(id, spec, typed);
    }

    /// One of the popup's own buttons pressed.
    pub(super) fn lfo_popup_activate(&mut self, control: LfoControl) {
        let action = match control {
            LfoControl::Close => {
                self.chrome.widgets.lfo_popup = None;
                return;
            }
            // The value is typed wherever the focus is.
            LfoControl::Ground | LfoControl::Value => return,
            LfoControl::Default => ControlAction::Default,
            LfoControl::Copy => ControlAction::Copy,
            LfoControl::Paste => ControlAction::Paste,
        };
        let Some(setting) = self.popup_setting() else { return };
        self.control_action(action, setting);
        if let Some(popup) = &mut self.chrome.widgets.lfo_popup {
            popup.forget_typed();
        }
    }

    /// Wave `wave` of [`WAVE_NAMES`] set on the LFO of target `index`, which it turns on.
    pub(super) fn set_lfo_wave(&mut self, t: usize, index: u8, wave: u8) {
        let Some(name) = WAVE_NAMES.get(usize::from(wave)) else { return };
        self.update_lfo(t, index, ("type", Value::from(*name)), ("wave", UndoStep::Own));
    }

    /// Rate `rate` of [`SYNC_RATES`] set on the LFO of target `index`, which it turns on.
    pub(super) fn set_lfo_rate(&mut self, t: usize, index: u8, rate: u8) {
        let Some((name, _)) = SYNC_RATES.get(usize::from(rate)) else { return };
        self.update_lfo(t, index, ("sync", Value::from(*name)), ("rate", UndoStep::Own));
    }

    /// `key` of the LFO of target `index` on track `t` set to `value`, the LFO
    /// turned on if it was off; `what` names it in the history.
    pub(super) fn update_lfo(
        &mut self,
        t: usize,
        index: u8,
        (key, value): (&'static str, Value),
        (what, undo): (&str, UndoStep),
    ) {
        let Some(target) = editors::lfo_target(index) else { return };
        let Some(mut lfo) = self.track(t).and_then(|track| LfoView::new(track, index)).map(LfoView::into_object) else {
            return;
        };
        if key == "sync" {
            lfo.remove("freq");
        }
        lfo.insert(key, value);
        let description = format!("LFO {what} on {}", self.track_name(t));
        self.update_track(t, &[(target.lfo_key, Value::Object(lfo))], &description, undo);
    }

    // ─── On the controls ─────────────────────────────────────────────────────

    /// Between which values the LFO of target `index` moves track `t`; `None`
    /// when it is off, or a lane of the song has its setting.
    fn swing_of(&self, index: u8, t: usize) -> Option<(f64, f64)> {
        let lfo = LfoView::new(self.track(t)?, index).filter(|lfo| lfo.is_on() && lfo.unheard().is_none())?;
        let key = editors::lfo_target(index)?.prop.key;
        let lane = AutomationTarget::from_track_key(key).and_then(|target| self.automated_now(t, target));
        lane.is_none().then(|| lfo.range())
    }

    /// The LFO that moves what the lane under the grid or the piano roll sets
    /// on its track, over the loop playing, else the first.
    pub(super) fn lane_lfo(&self) -> Option<LaneLfo> {
        let index = editors::lane_lfo_index(usize::from(self.editors.lane))?;
        self.swing_of(index, self.editor_track()?)?;
        let loop_start = self.shown_pattern_tick().zip(self.playback.tick()).map(|(at, tick)| tick.saturating_sub(at));
        Some(LaneLfo { index, first_tick: loop_start.unwrap_or(0) })
    }

    /// The value the LFO of setting `key` gives track `t` now, if it moves it.
    pub(super) fn lfo_now(&self, t: usize, key: &str) -> Option<f64> {
        let index = editors::lfo_index(key)?;
        self.swing_of(index, t)?;
        LfoView::new(self.track(t)?, index).zip(self.playback.tick()).map(|(lfo, tick)| lfo.value_at(tick as f64))
    }

    /// Marks each control among `items` whose setting an LFO moves: in the
    /// LFO's colour, with its range and its tag, playing or not.
    pub(super) fn mark_lfos(&self, items: &mut Vec<Item>, size: (i32, i32, Scale)) {
        let (s, grid) = (size.2, self.grid_layout(size));
        let mut marks = Vec::new();
        for item in items.iter_mut() {
            let Some((index, t)) = item.id.and_then(|id| self.lfo_place(id)) else { continue };
            let Kind::Value { spec, label, text, lfo, .. } = &mut item.kind else { continue };
            let Some((from, to)) = self.swing_of(index, t) else { continue };
            *lfo = true;
            let bars = (label.is_some(), !text.is_empty());
            let Some((path, rect)) = swing_place(item.rect, spec.style, bars, s) else { continue };
            marks.push(Item::new(None, rect, Kind::Swing { path, from: spec.fraction(from), to: spec.fraction(to) }));
            let tag = match (path, &grid) {
                (SwingPath::Arc, _) => Some(panel::knob_tag_rect(item.rect, s)),
                (SwingPath::Up, _) => Some(tag_at(rect.x - 2 * s, rect.y - 4 * s, s)),
                (SwingPath::Across, Some(grid)) if item.id == Some(Id::TrackVolume(t)) => grid.lfo_tag_rect(t),
                (SwingPath::Across, _) => {
                    Some(tag_at(rect.x - (panel::TAG.0 + 4) * s, item.rect.center().1 - panel::TAG.1 * s / 2, s))
                }
            };
            marks.extend(tag.map(|tag| Item::new(None, tag, Kind::LfoTag)));
        }
        items.extend(marks);
    }
}

/// An LFO's tag, its top left corner at (`x`, `y`).
fn tag_at(x: i32, y: i32, s: Scale) -> Rect {
    Rect::new(x, y, panel::TAG.0 * s, panel::TAG.1 * s)
}

/// Where the range of an LFO goes on a control of `style` in `r`: round a
/// knob, under a slider's bar, beside a fader's groove; none on a stepper.
fn swing_place(r: Rect, style: Style, (labelled, valued): (bool, bool), s: Scale) -> Option<(SwingPath, Rect)> {
    match style {
        Style::Knob => Some((SwingPath::Arc, r)),
        Style::Slider => {
            let (x, w) = panel::slider_bar(r, labelled, valued, s);
            Some((SwingPath::Across, Rect::new(x, r.y + r.h / 2 + 3 * s, w, 2 * s.px())))
        }
        Style::Fader => {
            let (y, h) = panel::fader_bar(r, s);
            Some((SwingPath::Up, Rect::new(r.x + r.w / 2 + 8 * s, y, 2 * s, h)))
        }
        Style::Stepper => None,
    }
}
