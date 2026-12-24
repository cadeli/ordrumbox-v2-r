//! The hills over the song: one pulled up or down sets the energy of its
//! clip, on the release (one undo step); its menu gives a few energies.

use super::Session;
use super::session_song_panel::DragSource;
use crate::menu_action::SongAction;
use crate::panel::{Dropdown, Id};
use crate::song_view::{SongLayout, energy_label};

/// The energies of a hill's menu, the most intense first.
const MENU_ENERGIES: [(f64, &str); 5] =
    [(100.0, "Wildest"), (50.0, "Wilder"), (0.0, "As written"), (-50.0, "Calmer"), (-100.0, "Calmest")];

impl Session {
    /// The clip whose hill is held and the energy it would take.
    pub(super) fn song_pulled_hill(&self, layout: &SongLayout) -> Option<(usize, f64)> {
        let drag = self.live_song_drag()?;
        let DragSource::Hill(clip) = drag.source else { return None };
        let patterns = &self.editor.library().patterns;
        let energy = layout.pulled_energy(patterns, self.song()?.clips.get(clip)?, drag.press.1 - drag.y)?;
        Some((clip, energy))
    }

    /// A right-click on the hill of clip `clip`: a few energies to pick.
    pub(super) fn hill_menu(&mut self, clip: usize, x: i32, y: i32) {
        let Some(shown) = self.song().and_then(|song| song.clips.get(clip)) else { return };
        let title = format!("Energy of {}: {}", self.pattern_label(&shown.pattern_id), energy_label(shown.energy));
        let lines = MENU_ENERGIES.map(|(energy, label)| (SongAction::ClipEnergy { clip, energy }, label.to_owned()));
        self.chrome.widgets.open_dropdown(Dropdown::menu(Id::SongMenu, x, y, title, lines));
    }

    /// Clip `clip` played at `energy`.
    pub(super) fn set_clip_energy(&mut self, clip: usize, energy: f64) {
        if !self.editor.set_song_clip_energy(None, clip, energy) {
            return;
        }
        let Some(edited) = self.song().and_then(|song| song.clips.get(clip)) else { return };
        let message = format!("\"{}\" energy: {}", self.pattern_label(&edited.pattern_id), energy_label(edited.energy));
        self.song_edit_result(Ok(message));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::session_song::tests::{find_spot, menu, session};
    use crate::song_view::SongSpot;
    use crate::test_support::SIZE;
    use crate::ui_input::{Button, PointerShape};

    fn energies(s: &Session) -> Vec<f64> {
        s.song().unwrap().clips.iter().map(|clip| clip.energy).collect()
    }

    /// The hill of clip 0 pulled by `dy` pixels.
    fn pull(s: &mut Session, dy: i32) {
        let (x, y) = find_spot(s, |spot| spot == SongSpot::Hill(0));
        assert!(s.song_click(SIZE, x, y, Button::Left));
        s.mouse_move(SIZE, x, y + dy, false);
        s.song_release(SIZE);
    }

    #[test]
    fn a_hill_pulled_sets_the_energy_of_its_clip_in_one_step() {
        let mut s = session();
        let (x, y) = find_spot(&s, |spot| spot == SongSpot::Hill(0));
        assert_eq!(s.pointer_shape(SIZE, x, y), PointerShape::ResizeVertical);
        let clips = |s: &Session| find_spot(s, |spot| matches!(spot, SongSpot::Clip(_)));
        let before = clips(&s);
        assert!(s.song_click(SIZE, x, y, Button::Left));
        s.mouse_move(SIZE, x, y - 200, false);
        assert_eq!(energies(&s)[0], 0.0, "nothing edited before the release");
        assert_eq!(s.with_song_view(SIZE, |_, view| view.pulled_hill), Some((0, 100.0)));
        assert_eq!(clips(&s), before, "nothing moves under it");
        assert!(s.song_release(SIZE));
        assert_eq!(energies(&s)[0], 100.0);
        pull(&mut s, 400);
        assert_eq!(energies(&s)[0], -100.0);
        s.editor.undo();
        s.editor.undo();
        assert_eq!(energies(&s)[0], 0.0);
    }

    #[test]
    fn a_click_on_a_hill_selects_its_clip_and_its_menu_sets_it() {
        let mut s = session();
        pull(&mut s, 0);
        assert_eq!((s.selected_clips(), energies(&s)[0]), (vec![0], 0.0));
        let (x, y) = find_spot(&s, |spot| spot == SongSpot::Hill(0));
        assert!(s.song_click(SIZE, x, y, Button::Right));
        assert_eq!(menu(&s).len(), MENU_ENERGIES.len());
        s.song_menu_pick(SongAction::ClipEnergy { clip: 0, energy: -50.0 });
        assert_eq!(energies(&s)[0], -50.0);
        assert!(s.message.ends_with("energy: -50"), "{}", s.message);
    }
}
