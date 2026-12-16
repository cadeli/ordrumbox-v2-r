//! The synth editor's Cards list: every card, ▼ shown or ► folded; a pick
//! folds or unfolds it (`synth_fold.rs`). A choice of the view, not of the
//! preset: no undo step, kept with the place the user left.

use super::Session;
use crate::panel::{Dropdown, Id};
use crate::synth_bar::{BUTTONS, SynthButton};
use crate::synth_fold;

impl Session {
    /// The Cards list, under its button.
    pub(super) fn open_synth_cards(&mut self) {
        let Some((built, layout)) = self.synth_built(self.chrome.panel_size) else { return };
        let Some(at) = BUTTONS.iter().position(|(button, ..)| *button == SynthButton::Cards) else { return };
        let anchor = layout.bar.buttons[at];
        let folded = &self.synth_editor.folded;
        let labels = built.folds.iter().map(|key| synth_fold::line(key, folded.contains(key))).collect();
        let menu = Dropdown::new(Id::SynthCards, anchor, built.folds, labels, 0).with_title("Fold or unfold a card");
        self.chrome.widgets.open_dropdown(menu);
    }

    /// The card of `key` folded, or unfolded.
    pub(super) fn fold_synth_card(&mut self, key: &str) {
        self.synth_editor.toggle_fold(key);
        let state = if self.synth_editor.folded.iter().any(|k| k == key) { "folded" } else { "unfolded" };
        self.message = format!("{} {state}", synth_fold::label(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kits::KitSet;
    use crate::test_support::SIZE;
    use ordrumbox_core::Library;
    use ordrumbox_engine::synth_preset::SynthPresets;
    use ordrumbox_test_support::scratch_dir;

    fn session(settings: &std::path::Path) -> Session {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"b"}]}]}"#,
        )
        .unwrap();
        let mut s = Session::new(library, KitSet::empty(), Vec::new());
        let presets = ordrumbox_core::json::parse(r#"{"b":{"vco1":{"gain":0.5}}}"#).unwrap();
        s.set_asset_synths(SynthPresets::from_json(&presets).unwrap());
        s.set_size(SIZE);
        s.open_settings(Some(settings.to_owned()));
        s.toggle_synth();
        s
    }

    #[test]
    fn the_cards_list_folds_a_card_and_the_fold_is_kept_for_next_time() {
        let dir = scratch_dir("synth-fold");
        let path = dir.join("settings.json");
        let mut s = session(&path);
        s.synth_button(SynthButton::Cards);
        let lines = s.chrome.widgets.dropdown().map(|d| d.labels().to_vec()).unwrap_or_default();
        assert!(lines.iter().any(|l| l.ends_with("LFOs")), "{lines:?}");
        let undo = s.editor.history().next_undo().map(str::to_owned);
        s.synth_select(Id::SynthCards, "lfos");
        assert_eq!(s.synth_editor.folded, ["lfos"]);
        assert_eq!(s.editor.history().next_undo().map(str::to_owned), undo, "no undo step");
        let (built, _) = s.synth_built(SIZE).unwrap();
        // Its strips and their controls hidden; its card as tall as its row (the matrix's).
        assert!(built.cards.iter().any(|c| c.group == "lfos"));
        assert!(!built.cards.iter().any(|c| c.group == "lfo" || c.group == "lfo2"), "the strips hidden");

        s.save_resume();
        let mut again = session(&path);
        again.load_resume();
        assert_eq!(again.status, Vec::<String>::new());
        assert_eq!(again.synth_editor.folded, ["lfos"]);
        again.synth_select(Id::SynthCards, "lfos");
        assert!(again.synth_editor.folded.is_empty(), "unfolded");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
