//! The dialogs of settings over the window (the preferences, Quantize,
//! Humanize, the exports of a pattern's loops): the keys and the clicks they
//! all take the same way. ENTER runs the lit button wherever the focus is, a
//! choice opens its list, and a click beside a dialog whose settings changed
//! leaves it open: Esc and Cancel alone leave the changes.

use std::fmt;

use super::Session;
use super::session_overlay::Overlay;
use crate::overlay_key::OverlayKey;
use crate::panel::{Dropdown, Id, Step};
use crate::scale::Scale;
use crate::view::{Field, Modal, ModalHit};

/// What a click beside a dialog whose settings changed says.
const KEPT_OPEN: &str = "Enter keeps the changes, Esc leaves them";

/// Where the focus of a dialog is, and whether one of its settings changed.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct FormState {
    /// The control focused: the settings, then Cancel and the lit button.
    row: usize,
    is_changed: bool,
}

impl FormState {
    /// The control focused.
    pub(super) const fn row(self) -> usize {
        self.row
    }
}

/// A dialog of settings: its draft, applied by its lit button only.
pub(super) trait SettingsDraft: fmt::Debug {
    /// The dialog: a control for each setting, then Cancel and the lit button.
    fn modal(&self) -> Modal;
    fn state(&self) -> FormState;
    fn state_mut(&mut self) -> &mut FormState;
    /// Setting `setting` at its option `option` (a toggle's: 0 off, 1 on).
    fn choose(&mut self, setting: usize, option: usize);
}

impl Overlay {
    /// The dialog of settings open, if it is one.
    fn form(&self) -> Option<&dyn SettingsDraft> {
        match self {
            Self::Preferences(draft) => Some(draft),
            Self::NoteTool(draft) => Some(draft),
            Self::LoopExport(draft) => Some(draft),
            _ => None,
        }
    }

    fn form_mut(&mut self) -> Option<&mut dyn SettingsDraft> {
        match self {
            Self::Preferences(draft) => Some(draft),
            Self::NoteTool(draft) => Some(draft),
            Self::LoopExport(draft) => Some(draft),
            _ => None,
        }
    }
}

impl Session {
    /// The dialog of settings open, drawn or clicked.
    pub(super) fn form_modal(&self) -> Option<Modal> {
        self.chrome.overlay.as_ref().and_then(Overlay::form).map(SettingsDraft::modal)
    }

    fn form_state(&self) -> Option<FormState> {
        self.chrome.overlay.as_ref().and_then(Overlay::form).map(SettingsDraft::state)
    }

    /// Whether a dialog of settings is open, one of them changed: nothing but
    /// its own buttons and keys closes it.
    pub fn is_form_changed(&self) -> bool {
        self.form_state().is_some_and(|state| state.is_changed)
    }

    /// A key while a dialog of settings is open; whether one was.
    pub(super) fn form_key(&mut self, key: &OverlayKey) -> bool {
        let (Some(modal), Some(FormState { row, .. })) = (self.form_modal(), self.form_state()) else { return false };
        let cancel = modal.setting_count();
        let last = cancel + 1;
        match key {
            OverlayKey::Escape => self.close_overlay(),
            OverlayKey::Enter if row == cancel => self.close_overlay(),
            OverlayKey::Enter => self.run_form(),
            OverlayKey::Move(delta) => self.focus_form(row.saturating_add_signed(*delta).min(last)),
            OverlayKey::Edge(edge) => self.focus_form(edge.index_in(last + 1)),
            OverlayKey::Side(step) => match modal.stepped(row, *step) {
                Some(option) => self.choose_form_setting(row, option),
                None if row < cancel => {}
                None => self.focus_form(if *step == Step::Previous { cancel } else { last }),
            },
            OverlayKey::Letter(' ') => self.press_form(&modal, row),
            OverlayKey::Back | OverlayKey::Letter(_) => {}
        }
        true
    }

    /// A click while a dialog of settings is open: on a control it presses
    /// it, beside the dialog it leaves it, unless a setting changed; whether one was.
    pub(super) fn form_click(&mut self, width: i32, height: i32, scale: Scale, x: i32, y: i32) -> bool {
        let Some(modal) = self.form_modal() else { return false };
        match modal.hit((width, height), scale, (x, y)) {
            ModalHit::Outside if self.is_form_changed() => self.message = KEPT_OPEN.into(),
            ModalHit::Outside => self.close_overlay(),
            ModalHit::Control(index) => {
                self.focus_form(index);
                self.press_form(&modal, index);
            }
            ModalHit::Inside => {}
        }
        true
    }

    fn focus_form(&mut self, row: usize) {
        if let Some(draft) = self.chrome.overlay.as_mut().and_then(Overlay::form_mut) {
            draft.state_mut().row = row;
        }
    }

    /// Control `index` of the dialog `modal` pressed: a choice opens its
    /// list, a toggle flips, a button does what it says.
    fn press_form(&mut self, modal: &Modal, index: usize) {
        match modal.setting(index) {
            Some(Field::Choice { labels, selected }) => {
                let (width, height, scale) = self.chrome.window_size();
                let Some(rect) = modal.control_rect((width, height), scale, index) else { return };
                let values = (0..labels.len()).map(|i| i.to_string()).collect();
                let list = Dropdown::new(Id::ModalControl(index), rect, values, labels.clone(), *selected);
                self.chrome.widgets.show_dropdown(list);
            }
            Some(Field::Toggle(is_on)) => self.choose_form_setting(index, usize::from(!is_on)),
            Some(Field::Text(_)) => {}
            None if index == modal.setting_count() => self.close_overlay(),
            None => self.run_form(),
        }
    }

    /// Setting `setting` of the dialog open at `option`: its draft only, but
    /// for the colour scheme, shown at once.
    pub(super) fn choose_form_setting(&mut self, setting: usize, option: usize) {
        let Some(draft) = self.chrome.overlay.as_mut().and_then(Overlay::form_mut) else { return };
        draft.choose(setting, option);
        draft.state_mut().is_changed = true;
        self.preview_preferences();
    }

    /// The dialog's lit button.
    fn run_form(&mut self) {
        match &self.chrome.overlay {
            Some(Overlay::Preferences(_)) => self.apply_preferences(),
            Some(Overlay::NoteTool(_)) => self.apply_note_tool(),
            Some(Overlay::LoopExport(_)) => self.confirm_loop_export(),
            _ => {}
        }
    }
}
