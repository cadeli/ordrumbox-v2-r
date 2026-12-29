//! The instrument menus: the catalog's categories, then a category's
//! instruments beside them, searched by a typed filter. They name a new
//! track or rename one (the grid's menus, Pattern > Add track) and set a
//! kit sample's instrument (the kit editor).

use super::Session;
use crate::menu;
use crate::menu_action::InstrumentAction;
use crate::panel::{Dropdown, Id, SUBMENU_MARK};
use ordrumbox_core::instruments::catalog;

/// The lines of an instrument menu that open a category's instruments
/// ([`Session::category_submenu`]): actions and labels.
pub(super) fn category_lines() -> Vec<(InstrumentAction, String)> {
    category_lines_where(|_| true)
}

/// The lines of an instrument menu whose categories hold an instrument that
/// `keep` keeps; the others are left out.
pub(super) fn category_lines_where(keep: impl Fn(&str) -> bool) -> Vec<(InstrumentAction, String)> {
    catalog()
        .categories
        .iter()
        .enumerate()
        .filter(|(_, (_, ids))| ids.iter().any(|id| keep(id)))
        .map(|(i, (category, _))| (InstrumentAction::Category(i), format!("{category}{SUBMENU_MARK}")))
        .collect()
}

/// Every instrument that `keep` keeps, one line each, whatever its category:
/// what a filter typed in the instrument menus searches.
pub(super) fn instrument_lines_where(keep: impl Fn(&str) -> bool) -> Vec<(InstrumentAction, String)> {
    let ids = catalog().categories.iter().flat_map(|(_, ids)| ids.iter());
    ids.filter(|id| keep(id)).map(|id| (InstrumentAction::Instrument(id.clone()), id.clone())).collect()
}

/// Where the "add track" menus open without the grid, per scale unit: from
/// the window's left, and under the menu bar.
const MENU_LEFT: i32 = 8;
const MENU_BELOW_BAR: i32 = 2;

impl Session {
    /// The "add track" menus at `(x, y)`: first the instrument categories.
    pub(super) fn add_track_menu(&mut self, x: i32, y: i32) {
        self.track_name_menu(None, |id, title, lines| Dropdown::menu(id, x, y, title, lines));
    }

    /// The "add track" menus under the button that adds a track (a click on
    /// it, Pattern > Add track), or under the menu bar when the grid is not shown.
    pub(super) fn add_track_menu_at_button(&mut self) {
        let size = self.chrome.panel_size;
        let scale = size.2;
        let beside_bar = (MENU_LEFT * scale, menu::bar_height(scale) + MENU_BELOW_BAR * scale);
        let (x, y) = self.grid_layout(size).map_or(beside_bar, |layout| {
            let button = layout.add_track_rect();
            (button.x, button.bottom())
        });
        self.add_track_menu(x, y);
    }

    /// The instrument categories that name a new track (`target` `None`) or
    /// rename track `t` (`Some(t)`, with a line to type any name), as `open`
    /// makes the menu of them.
    fn track_name_menu(
        &mut self,
        target: Option<usize>,
        open: impl FnOnce(Id, String, Vec<(InstrumentAction, String)>) -> Dropdown,
    ) {
        if self.pattern().is_none() {
            return;
        }
        if target.is_none()
            && let Err(e) = self.editor.room_for_tracks(self.pattern_index, 1)
        {
            self.message = e;
            return;
        }
        let mut lines = category_lines();
        let title = match target {
            Some(t) => {
                let Some(track) = self.track(t) else { return };
                lines.push((InstrumentAction::FreeName, "Free name...".to_owned()));
                format!("Rename {}", track.name)
            }
            None => "Add track".to_owned(),
        };
        let menu = open(Id::TrackNameMenu(target), title, lines).with_search(instrument_lines_where(|_| true), None);
        self.chrome.widgets.open_dropdown(menu);
    }

    /// A line of the instrument menus, picked in `menu`: a category opens the
    /// list of its instruments beside it, an instrument names the track,
    /// "Free name" asks for the name.
    pub(super) fn track_name_menu_pick(&mut self, target: Option<usize>, action: InstrumentAction, menu: Dropdown) {
        match (action, target) {
            (InstrumentAction::Category(index), _) => {
                self.category_submenu(Id::TrackNameMenu(target), index, menu, |_| true);
            }
            (InstrumentAction::Instrument(name), None) => self.add_track_named(&name),
            (InstrumentAction::Instrument(name), Some(t)) => self.commit_text(Id::TrackName(t), &name),
            (InstrumentAction::FreeName, Some(t)) => self.text_entry(Id::TrackName(t)),
            (InstrumentAction::FreeName, None) => {}
        }
    }

    /// The list of the instruments of category `index` that `keep` keeps,
    /// beside the instrument menu `menu` (of id `id`).
    pub(super) fn category_submenu(&mut self, id: Id, index: usize, menu: Dropdown, keep: impl Fn(&str) -> bool) {
        let Some((category, ids)) = catalog().categories.get(index) else { return };
        let lines = ids.iter().filter(|id| keep(id)).map(|id| (InstrumentAction::Instrument(id.clone()), id.clone()));
        let submenu = Dropdown::submenu(menu, self.chrome.window_size(), id, (*category).to_owned(), lines);
        self.chrome.widgets.open_dropdown(submenu);
    }

    /// The instrument menus beside the grid menu `menu`.
    pub(super) fn track_name_submenu(&mut self, target: Option<usize>, menu: Dropdown) {
        let size = self.chrome.window_size();
        self.track_name_menu(target, |id, title, lines| Dropdown::submenu(menu, size, id, title, lines));
    }
}
