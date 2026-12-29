//! The session's side of the tries (`tries_view.rs`): the card of the live
//! bar that shows what the generations made of the pattern. A click on one
//! goes back to it; KEEP keeps the pattern as it is among them, or lets it go.

use ordrumbox_logic::tries::Keeping;

use super::Session;
use super::session_panel::PanelLayout;
use crate::canvas::Canvas;
use crate::panel::{Id, Item, Kind};
use crate::scale::Scale;
use crate::view::{self, TryControls};
use crate::{theme, tries_view};

impl Session {
    /// The card's title, the places that hold a try, and KEEP, lit while the
    /// pattern shown is kept.
    pub(super) fn try_items(&self, layout: &mut PanelLayout, (c, text_y): (&TryControls, i32), s: Scale) {
        let Some(pattern) = self.pattern() else { return };
        let title_x = c.places[0].x;
        layout.items.push(Item::text(title_x, text_y, view::TRIES_TITLE, theme::text(), s));
        let tries = self.editor.tries();
        let places = tries.of(&pattern.id);
        for (i, (rect, _)) in c.places.iter().zip(places).enumerate().filter(|(_, (_, place))| place.is_some()) {
            layout.items.push(Item::new(Some(Id::Try(i)), *rect, Kind::Drawn));
        }
        let shown = tries.place_of(pattern).and_then(|i| places[i].as_ref());
        let on = shown.is_some_and(|t| t.is_kept());
        layout.items.push(Item::new(Some(Id::KeepTry), c.keep, Kind::Button { label: view::KEEP_LABEL.into(), on }));
    }

    /// The pictures of the tries, where the generation card is shown.
    pub(super) fn draw_tries(&self, canvas: &mut Canvas, s: Scale) {
        let Some(pattern) = self.pattern().filter(|_| !self.is_song_mode()) else { return };
        let bar = view::live_bar(canvas.width(), canvas.height(), s);
        let tries = self.editor.tries();
        let shown = tries.place_of(pattern);
        for (i, (rect, found)) in bar.tries.places.iter().zip(tries.of(&pattern.id)).enumerate() {
            tries_view::draw_place(canvas, *rect, (i, found.as_ref()), shown == Some(i), s);
        }
    }

    /// The pattern as its try at `place` was.
    pub(super) fn go_back_to_try(&mut self, place: usize) {
        if self.editor.go_back_to_try(self.pattern_index, place) {
            self.selection.selected = None;
            self.clamp_selection();
            self.edited();
        } else {
            self.message = format!("the pattern is as try {} already", place + 1);
        }
    }

    /// KEEP: the pattern as it is kept among its tries, or let go.
    pub(super) fn toggle_kept_try(&mut self) {
        self.message = match self.editor.toggle_kept_try(self.pattern_index) {
            Some(Keeping::Kept) => "kept: no other try takes its place",
            Some(Keeping::LetGo) => "let go: another try can take its place",
            Some(Keeping::Full) => "every place holds a kept try: go to one and let it go",
            Some(Keeping::Empty) | None => "nothing to keep: the pattern has no note",
        }
        .into();
    }
}

#[cfg(test)]
mod tests {
    use super::super::Session;
    use crate::canvas::Canvas;
    use crate::command::Command;
    use crate::panel::{self, Id, Item, Kind};
    use crate::scale::Scale;
    use crate::ui_input::Button;
    use crate::view::{self, Shown, min_window_size};
    use ordrumbox_core::Library;

    fn session() -> Session {
        let json = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{},{"beat":2}]}]},{"name":"empty"}]}"#;
        Session::for_tests(Library::parse(json).unwrap().0)
    }

    /// The smallest window with every editor: in a lower one, the track editor is over the live bar.
    fn size() -> (i32, i32, Scale) {
        let (width, height) = min_window_size(Scale::ONE, Shown::all());
        (width, height, Scale::ONE)
    }

    fn items(s: &Session) -> Vec<Item> {
        let (width, height, scale) = size();
        s.panel_layout(width, height, scale).items
    }

    fn click_on(s: &mut Session, id: Id) {
        let (x, y) = panel::find(&items(s), id).unwrap().rect.center();
        s.mouse_down(size(), x, y, Button::Left, false);
        s.mouse_up();
    }

    fn is_kept(s: &Session) -> bool {
        matches!(panel::find(&items(s), Id::KeepTry).unwrap().kind, Kind::Button { on: true, .. })
    }

    #[test]
    fn a_click_goes_back_to_a_try_and_undo_leaves_it() {
        let mut s = session();
        assert!(panel::find(&items(&s), Id::Try(0)).is_none(), "no try yet");
        let first = s.pattern().unwrap().tracks.clone();
        s.run(Command::GenerateDrums);
        let second = s.pattern().unwrap().tracks.clone();
        assert_ne!(first, second);
        click_on(&mut s, Id::Try(0));
        assert_eq!(s.pattern().unwrap().tracks, first);
        assert_eq!(s.message, "back to try 1 of \"p\"");
        click_on(&mut s, Id::Try(0));
        assert_eq!(s.message, "the pattern is as try 1 already");
        s.undo();
        assert_eq!(s.pattern().unwrap().tracks, second);
    }

    #[test]
    fn keep_lights_while_the_pattern_shown_is_kept() {
        let mut s = session();
        click_on(&mut s, Id::KeepTry);
        assert!(is_kept(&s) && panel::find(&items(&s), Id::Try(0)).is_some());
        s.run(Command::GenerateDrums);
        assert!(!is_kept(&s), "another try");
        click_on(&mut s, Id::Try(0));
        assert!(is_kept(&s));
        click_on(&mut s, Id::KeepTry);
        assert!(!is_kept(&s));
        s.select_pattern_now(1);
        click_on(&mut s, Id::KeepTry);
        assert_eq!(s.message, "nothing to keep: the pattern has no note");
    }

    #[test]
    fn the_card_never_moves_and_shows_what_it_holds() {
        let mut s = session();
        let (w, h) = (size().0, size().1);
        let draw = |s: &mut Session| {
            let mut pixels = vec![0; (w * h) as usize];
            s.draw(&mut Canvas::new(&mut pixels, w as usize, h as usize), Scale::ONE);
            let r = view::live_bar(w, h, Scale::ONE).tries.places[1];
            (r.y..r.bottom())
                .flat_map(|y| (r.x..r.right()).map(move |x| (x, y)))
                .map(|(x, y)| pixels[(y * w + x) as usize])
                .collect::<Vec<_>>()
        };
        let keep = panel::find(&items(&s), Id::KeepTry).unwrap().rect;
        let empty = draw(&mut s);
        s.run(Command::GenerateDrums);
        assert_ne!(draw(&mut s), empty, "its picture");
        assert_eq!(panel::find(&items(&s), Id::KeepTry).unwrap().rect, keep);
        s.set_play_mode(crate::play_mode::PlayMode::Song);
        assert!(panel::find(&items(&s), Id::KeepTry).is_none(), "as the generation card");
    }
}
