//! The kit editor's table of samples: which rows it shows, its scroll bar
//! (held by the mouse), the wheel over it and the menu of a sample.

use super::Session;
use crate::command::Command;
use crate::menu;
use crate::menu_action::KitAction;
use crate::panel::{Dropdown, Id};
use crate::scale::Scale;
use crate::view::KitLayout;
use ordrumbox_engine::kit::file_name;

/// Where the wheel or the bar left the kit table: the sample selected then,
/// and the first row shown then.
#[derive(Debug, Clone, Copy, Default)]
struct KitScroll {
    selected: usize,
    first: usize,
}

/// Where the kit table is scrolled to, and whether its bar is held.
#[derive(Debug, Default)]
pub(super) struct KitList {
    scroll: KitScroll,
    /// The scroll bar is held by the mouse.
    bar_held: bool,
}

impl KitList {
    /// Whether the scroll bar is held by the mouse.
    pub(super) const fn is_bar_held(&self) -> bool {
        self.bar_held
    }

    /// The mouse took the scroll bar.
    const fn hold_bar(&mut self) {
        self.bar_held = true;
    }

    /// The mouse let go of the scroll bar.
    pub(super) const fn release_bar(&mut self) {
        self.bar_held = false;
    }
}

impl Session {
    /// Where the kit editor places its table and details in a window of `size`.
    pub(crate) fn kit_layout(&self, size: (i32, i32, Scale)) -> KitLayout {
        let body = self.body(size);
        KitLayout::new(body.main_w, body.editor_h, size.2, self.status.len())
    }

    /// The table's first row shown: where the wheel or the bar left it, moved
    /// just enough to show a sample selected since.
    pub fn kit_first(&self, layout: &KitLayout) -> usize {
        let KitScroll { selected: at, mut first } = self.kit_editor.list.scroll;
        let selected = self.kit_editor.sample.unwrap_or(0);
        if at != selected {
            first = first.clamp(selected.saturating_sub(layout.shown().saturating_sub(1)), selected);
        }
        first.min(layout.last_first(self.kit_sample_count()))
    }

    /// Whether the table, the sample and its waveform are shown: not under the map of sounds.
    pub(super) const fn is_kit_table_shown(&self) -> bool {
        self.kit_editor.is_open() && !self.is_sound_map_open()
    }

    /// A press on the table's scroll bar, when there is one: the thumb goes
    /// to `y`, and follows the mouse until it is released.
    pub fn kit_bar_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let layout = self.kit_layout(size);
        if !self.is_kit_table_shown()
            || self.kit_sample_count() <= layout.shown()
            || !layout.scroll_bar().contains(x, y)
        {
            return false;
        }
        self.kit_editor.list.hold_bar();
        self.kit_bar_to(size, y);
        true
    }

    /// A right-click at `(x, y)` on a sample of the table: the sample
    /// selected, and its menu; whether it was on one.
    pub fn kit_menu(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        if !self.is_kit_table_shown() {
            return false;
        }
        let layout = self.kit_layout(size);
        let Some(sample) = layout.sample_at(self.kit_first(&layout), self.kit_sample_count(), x, y) else {
            return false;
        };
        self.choose_kit_sample(sample);
        let Some(title) = self.kits.sample(self.kit_index, sample).map(|s| file_name(&s.path).to_owned()) else {
            return false;
        };
        let (lines, shortcuts): (Vec<_>, Vec<_>) = [
            (KitAction::Hear, "Hear sample", "Enter".to_owned()),
            (KitAction::Replace, "Replace sample...", menu::shortcut(Command::ReplaceSample).into_owned()),
            (KitAction::InstrumentFromName, "Instrument from its name", String::new()),
            (KitAction::Remove, "Remove from the kit...", "Delete".to_owned()),
        ]
        .map(|(action, label, key)| ((action, label.to_owned()), key))
        .into_iter()
        .unzip();
        let menu = Dropdown::menu(Id::KitMenu, x, y, title, lines).with_shortcuts(shortcuts);
        self.chrome.widgets.open_dropdown(menu);
        true
    }

    /// A line of a sample's menu picked: it acts on the sample selected.
    pub(super) fn kit_menu_pick(&mut self, action: KitAction) {
        match action {
            KitAction::Hear => self.kit_audition(0.0),
            KitAction::Replace => self.run(Command::ReplaceSample),
            KitAction::InstrumentFromName => {
                if let Some(sample) = self.kit_editor.sample {
                    self.kit_auto_instrument(sample);
                }
            }
            KitAction::Remove => self.kit_remove(),
        }
    }

    /// The held bar moved to `y`; whether to redraw.
    pub(super) fn kit_bar_to(&mut self, size: (i32, i32, Scale), y: i32) -> bool {
        let layout = self.kit_layout(size);
        let count = self.kit_sample_count();
        let first = layout.first_at(y, count);
        let changed = first != self.kit_first(&layout);
        self.kit_editor.list.scroll = KitScroll { selected: self.kit_editor.sample.unwrap_or(0), first };
        changed
    }

    /// The wheel over the table, `lines` notches (positive show what is
    /// before); whether it was the table's.
    pub fn kit_wheel(&mut self, size: (i32, i32, Scale), x: i32, y: i32, lines: isize) -> bool {
        // An open list or entry is over the table.
        if !self.is_kit_table_shown() || self.popup_open() || lines == 0 {
            return false;
        }
        let layout = self.kit_layout(size);
        let count = self.kit_sample_count();
        if !layout.table_contains(x, y) || count <= layout.shown() {
            return false;
        }
        let first = self.kit_first(&layout).saturating_add_signed(lines.saturating_neg()).min(layout.last_first(count));
        self.kit_editor.list.scroll = KitScroll { selected: self.kit_editor.sample.unwrap_or(0), first };
        true
    }
}
