//! The menu of the chords a step can take, beside the right-click menus of
//! the grid, Orbit and the piano roll; a drum has none.

use ordrumbox_core::Track;
use ordrumbox_core::drum_taxonomy::instrument_family;
use ordrumbox_logic::composition::Chord;

use super::Session;
use crate::menu_action::MenuAction;
use crate::panel::Dropdown;

/// The line that opens the menu.
pub(super) const ADD_CHORD: &str = "Add chord";

/// Whether the menus of `track` offer a chord: it plays notes, not a drum.
pub(super) fn plays_chords(track: &Track) -> bool {
    instrument_family(&track.name).is_melodic()
}

impl Session {
    /// The chords, beside `menu`, each running its `action`.
    pub(super) fn chord_submenu<A: Into<MenuAction>>(&mut self, menu: Dropdown, action: impl Fn(Chord) -> A) {
        let lines = Chord::ALL.map(|chord| (action(chord), chord.name().to_owned()));
        let (size, id) = (self.chrome.window_size(), menu.id());
        self.chrome.widgets.open_dropdown(Dropdown::submenu(menu, size, id, ADD_CHORD.to_owned(), lines));
    }
}
