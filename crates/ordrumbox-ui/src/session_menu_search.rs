//! Help > Search the menus, in the session: the panel opened (Ctrl+F or the
//! menu bar's Search), its keys and clicks, and the command chosen run.

use super::Session;
use super::session_overlay::Overlay;
use crate::menu::search::{MenuSearch, Outcome, SearchLayout};
use crate::overlay_key::OverlayKey;
use crate::scale::Scale;

impl Session {
    /// Ctrl+F: the search, nothing typed.
    pub(super) fn open_menu_search(&mut self) {
        // As when a menu opens: some of its lines depend on it.
        self.look_for_projects();
        self.chrome.overlay = Some(Overlay::MenuSearch(MenuSearch::default()));
    }

    /// A key while the search is open; whether it was.
    pub(super) fn menu_search_key(&mut self, key: &OverlayKey) -> bool {
        let (width, height, scale) = self.chrome.window_size();
        let layout = SearchLayout::new(width, height, scale);
        self.menu_search_input(|search, menus| search.key(key, menus, &layout))
    }

    /// A click while the search is open; whether it was.
    pub(super) fn menu_search_click(&mut self, width: i32, height: i32, scale: Scale, x: i32, y: i32) -> bool {
        let layout = SearchLayout::new(width, height, scale);
        self.menu_search_input(|search, menus| search.click(menus, &layout, x, y))
    }

    /// `input` given to the search, if open, and what it asks done; whether it was.
    fn menu_search_input(&mut self, input: impl FnOnce(&mut MenuSearch, &[crate::menu::Menu]) -> Outcome) -> bool {
        if !matches!(self.chrome.overlay, Some(Overlay::MenuSearch(_))) {
            return false;
        }
        let menus = self.menus();
        let Some(Overlay::MenuSearch(search)) = &mut self.chrome.overlay else { return false };
        match input(search, &menus) {
            Outcome::Searching => {}
            Outcome::Close => self.chrome.overlay = None,
            Outcome::Run(command) => {
                self.chrome.overlay = None;
                self.run(command);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::session::session_song::tests::session;
    use crate::test_support::SIZE;

    fn search_for(s: &mut Session, text: &str) {
        s.set_size(SIZE);
        s.run(Command::SearchMenus);
        for c in text.chars() {
            s.overlay_key(OverlayKey::Letter(c));
        }
    }

    #[test]
    fn a_command_found_runs_and_closes_the_search() {
        let mut s = session();
        search_for(&mut s, "metro");
        assert!(s.overlay_open());
        s.overlay_key(OverlayKey::Enter);
        assert!(!s.overlay_open() && s.transport.is_metronome_on);
    }

    #[test]
    fn a_command_that_opens_a_panel_leaves_it_open() {
        let mut s = session();
        search_for(&mut s, "about");
        s.overlay_key(OverlayKey::Enter);
        assert!(matches!(s.chrome.overlay, Some(Overlay::About(_))));
    }
}
