//! The tries the generations leave (`crate::tries`), and going back to one.

use super::Editor;
use crate::generate::pattern_style_name;
use crate::tries::{Keeping, Tries};

impl Editor {
    /// The tries of the patterns.
    #[must_use]
    pub const fn tries(&self) -> &Tries {
        &self.tries
    }

    /// Pattern `p` as it is now, among its tries.
    pub(super) fn add_try(&mut self, p: usize) {
        if let Some(pattern) = self.library.patterns.get(p) {
            self.tries.add(pattern, self.library.bpm);
        }
    }

    /// Run `generate` on pattern `p`, which it was and which it becomes
    /// among its tries.
    pub(super) fn trying<R>(&mut self, p: usize, generate: impl FnOnce(&mut Self) -> R) -> R {
        self.add_try(p);
        let result = generate(self);
        self.add_try(p);
        result
    }

    /// Keep pattern `p` as it is among its tries, or let it go when it is
    /// kept already; `None` when there is no such pattern.
    pub fn toggle_kept_try(&mut self, p: usize) -> Option<Keeping> {
        Some(self.tries.toggle_kept(self.library.patterns.get(p)?, self.library.bpm))
    }

    /// Pattern `p` as its try at `place` was, its id, name and description
    /// kept; the tempo of the try too when its style is another one, which
    /// brought it. One undo step; whether it changed something.
    pub fn go_back_to_try(&mut self, p: usize, place: usize) -> bool {
        let Some(pattern) = self.library.patterns.get(p) else { return false };
        let Some(Some(found)) = self.tries.of(&pattern.id).get(place) else { return false };
        let tempo = (pattern_style_name(pattern) != pattern_style_name(found.pattern())).then_some(found.bpm());
        let mut restored = found.pattern().clone();
        restored.id.clone_from(&pattern.id);
        restored.name.clone_from(&pattern.name);
        restored.description.clone_from(&pattern.description);
        let description = format!("Back to try {} of \"{}\"", place + 1, pattern.display_name());
        let revision = self.revision;
        self.batch(&description, |e| {
            e.edit(p, |_| description.clone(), None, |pattern| *pattern = restored);
            e.set_style_tempo(tempo);
        });
        self.revision != revision
    }
}

#[cfg(test)]
mod tests {
    use crate::Editor;
    use crate::tries::Keeping;
    use ordrumbox_core::{Library, Rng, Scales, Styles};

    fn editor() -> Editor {
        let json = r#"{"bpm":100,"patterns":[{"name":"rock","tracks":[{"name":"KICK","notes":[{},{"beat":2}]}]},{"name":"b"}]}"#;
        Editor::new(Library::parse(json).unwrap().0)
    }

    fn styles() -> Styles {
        let text = ordrumbox_test_support::asset_text("styles.json");
        Styles::from_json(&ordrumbox_core::json::parse(&text).unwrap()).0
    }

    fn try_count(e: &Editor) -> usize {
        e.tries().of(&e.library().patterns[0].id).iter().flatten().count()
    }

    #[test]
    fn a_generation_leaves_two_tries_and_one_goes_back_in_one_step() {
        let mut e = editor();
        let (first, styles) = (e.library().patterns[0].clone(), styles());
        assert!(e.regenerate_pattern(0, &Scales::default(), &styles, Some("techno"), &mut Rng::new(1)));
        let (second, tempo) = (e.library().patterns[0].clone(), e.library().bpm);
        assert_eq!((try_count(&e), e.tries().place_of(&second)), (2, Some(1)));
        assert_eq!(e.write_drums(0, &Scales::default(), &styles, None, &mut Rng::new(9)), Ok(true));
        assert_eq!(try_count(&e), 3, "what it was is a try already");

        assert_eq!(e.rename_pattern(0, "mine"), Ok(true));
        let steps = e.history().undo_len();
        assert!(e.go_back_to_try(0, 0));
        assert_eq!((e.library().patterns[0].tracks.clone(), e.library().bpm), (first.tracks, 100.0));
        assert_eq!(e.library().patterns[0].display_name(), "mine", "the name stays");
        assert_eq!((e.history().undo_len(), e.history().next_undo()), (steps + 1, Some("Back to try 1 of \"mine\"")));
        assert!(!e.go_back_to_try(0, 0), "there already");
        assert!(e.go_back_to_try(0, 1));
        assert_eq!((e.library().patterns[0].tracks.clone(), e.library().bpm), (second.tracks, tempo));
        assert!(!e.go_back_to_try(0, 6) && !e.go_back_to_try(9, 0), "no such try");
    }

    #[test]
    fn a_tempo_set_by_hand_stays_within_a_style() {
        let mut e = editor();
        e.add_try(0);
        assert!(e.clear_pattern(0) && e.set_bpm(131.0, crate::UndoStep::Own));
        assert!(e.go_back_to_try(0, 0));
        assert_eq!(e.library().bpm, 131.0);
    }

    #[test]
    fn the_tries_go_with_their_pattern_and_their_library() {
        let mut e = editor();
        assert_eq!(e.toggle_kept_try(0), Some(Keeping::Kept));
        assert_eq!((e.toggle_kept_try(1), e.toggle_kept_try(2)), (Some(Keeping::Empty), None));
        let id = e.library().patterns[0].id.clone();
        assert!(e.remove_pattern(0).is_ok());
        e.undo();
        assert_eq!(e.library().patterns[0].id, id);
        assert_eq!(try_count(&e), 1, "back with its pattern");
        assert!(e.remove_pattern(0).is_ok());
        assert_eq!(e.add_pattern(Some("rock")), 1);
        assert_eq!(e.library().patterns[1].id, id, "a new pattern of the same id");
        assert_eq!(e.tries().of(&id).iter().flatten().count(), 0);
        let mut e = editor();
        e.toggle_kept_try(0);
        e.load_library(editor().library().clone(), 0);
        assert_eq!(try_count(&e), 0);
    }
}
