//! Where the user left off: the pattern shown, the song selected, the
//! view under the header, the play mode, the editors each view shows or folds
//! and the synth editor's cards folded. They are kept in `settings.json`
//! (`resume`) at quit, and before the session is loaded again, and are read
//! back at start. The pattern and
//! the song are kept by id, so they are found again after a reorder.

use std::path::Path;

use super::Session;
use super::session_types::Workspace;
use crate::panel::ViewButton;
use crate::panes::{EditorPane, Panes};
use crate::play_mode::PlayMode;
use ordrumbox_core::json::{Object, Value};
use ordrumbox_system::store;

/// The key of the place in `settings.json`.
const KEY: &str = "resume";
/// The key, in `resume`, of the synth editor's cards folded.
const SYNTH_FOLDED_KEY: &str = "synthFolded";

/// The keys, in `resume`, of the views that show the track editor and of those that show the note editor.
const TRACK_EDITOR_KEY: &str = "trackEditor";
const NOTE_EDITOR_KEY: &str = "noteEditor";
/// The song view's track editor, kept apart by an earlier release: read, never written.
const SONG_TRACK_EDITOR_KEY: &str = "songTrackEditor";

impl Workspace {
    /// The view named `name` in `settings.json`.
    fn from_setting(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.view_button().setting() == name)
    }
}

/// The play modes, as `resume` names them.
const PATTERN_MODE: &str = "pattern";
const SONG_MODE: &str = "song";

/// What the first start says, in the simple view: how to hear the starter
/// library first, then where the rest is.
const SIMPLE_START: &str =
    "SPACE plays this pattern; a click on an empty step adds a note; File > Demos has more songs";

/// An editor that goes over the view shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverEditor {
    /// The pedals; before the kit editor, which goes over them.
    Pedals,
    Kit,
}

impl OverEditor {
    const ALL: [Self; 2] = [Self::Pedals, Self::Kit];

    /// Its key in `resume`.
    const fn key(self) -> &'static str {
        match self {
            Self::Kit => "kitEditor",
            Self::Pedals => "pedals",
        }
    }
}

/// Whether the program starts for the first time: it has a settings file
/// `settings` to keep its place in, and the file is not there yet (a
/// folder it cannot look into is no first start).
pub(super) fn is_first_start(settings: Option<&Path>) -> bool {
    settings.is_some_and(|path| matches!(path.try_exists(), Ok(false)))
}

impl Session {
    /// The place of the settings file's `resume`, if it has one, shown: what
    /// it names that is gone or wrong is a status line, and left as it is.
    /// On the first start, the simple view instead, on the starter library.
    pub(super) fn load_resume(&mut self) {
        if self.saving.is_first_start {
            self.start_simple();
            return;
        }
        let Some(value) = self.saving.setting(KEY) else { return };
        let Some(place) = value.as_object() else {
            self.status.push(format!("settings.json: {KEY}: {} is not an object, not used", value.to_json()));
            return;
        };
        let message = std::mem::take(&mut self.message);
        let mut wrong = Vec::new();
        self.resume_pattern(place, &mut wrong);
        self.resume_song(place, &mut wrong);
        // The view first: a change of view closes the kit editor.
        self.resume_view(place, &mut wrong);
        self.resume_panes(place, &mut wrong);
        self.resume_over(place, &mut wrong);
        self.resume_synth_folded(place, &mut wrong);
        self.resume_mode(place, &mut wrong);
        self.message = message;
        if !wrong.is_empty() {
            self.status.push(format!("settings.json: {KEY}: {}", wrong.join("; ")));
        }
    }

    fn resume_pattern(&mut self, place: &Object, wrong: &mut Vec<String>) {
        let Some(id) = place.get("pattern") else { return };
        let found = id.as_str().and_then(|id| self.editor.library().pattern_index(id));
        match found {
            Some(index) => self.pattern_index = index,
            None => wrong.push(format!("no pattern {}, the first one shown", id.to_json())),
        }
    }

    fn resume_song(&mut self, place: &Object, wrong: &mut Vec<String>) {
        let Some(id) = place.get("song") else { return };
        let found = id.as_str().and_then(|id| self.editor.library().song_index(id));
        match found {
            Some(index) => {
                self.editor.set_selected_song(index);
            }
            None => wrong.push(format!("no song {}, the first one selected", id.to_json())),
        }
    }

    /// The editors beside each view.
    fn resume_panes(&mut self, place: &Object, wrong: &mut Vec<String>) {
        let panes = &mut self.chrome.panes;
        for (key, pane) in [(TRACK_EDITOR_KEY, EditorPane::Track), (NOTE_EDITOR_KEY, EditorPane::Note)] {
            if let Some(value) = place.get(key) {
                panes.read_setting(pane, (key, value), wrong);
            }
        }
        if let Some(is_shown) = place.get(SONG_TRACK_EDITOR_KEY).and_then(Value::as_bool) {
            panes.set_shown(EditorPane::Track, ViewButton::Song, is_shown);
        }
    }

    /// The pedals and the kit editor, over the view.
    fn resume_over(&mut self, place: &Object, wrong: &mut Vec<String>) {
        for editor in OverEditor::ALL {
            let key = editor.key();
            let Some(value) = place.get(key) else { continue };
            let Some(is_open) = value.as_bool() else {
                wrong.push(format!("{key}: {} is not true or false, left as it was", value.to_json()));
                continue;
            };
            if is_open != self.is_over(editor) {
                match editor {
                    OverEditor::Kit => self.toggle_kit_editor(),
                    OverEditor::Pedals => self.toggle_pedals(),
                }
            }
        }
    }

    fn resume_synth_folded(&mut self, place: &Object, wrong: &mut Vec<String>) {
        let Some(value) = place.get(SYNTH_FOLDED_KEY) else { return };
        let keys: Option<Vec<String>> =
            value.as_array().and_then(|keys| keys.iter().map(|k| k.as_str().map(str::to_owned)).collect());
        match keys {
            Some(keys) => self.synth_editor.set_folded(keys),
            None => wrong.push(format!("{SYNTH_FOLDED_KEY}: {} is not a list of cards, none folded", value.to_json())),
        }
    }

    fn resume_view(&mut self, place: &Object, wrong: &mut Vec<String>) {
        let Some(value) = place.get("view") else { return };
        match value.as_str().and_then(Workspace::from_setting) {
            Some(Workspace::Grid) => {}
            Some(workspace) => self.show_view(workspace.view_button()),
            None => wrong.push(format!("view: {} is not a view, the grid shown", value.to_json())),
        }
    }

    /// The play mode; a file kept before the mode had a key of its own was
    /// in song mode in the song panel.
    fn resume_mode(&mut self, place: &Object, wrong: &mut Vec<String>) {
        let Some(value) = place.get("mode") else {
            if self.workspace == Workspace::Song {
                self.set_play_mode(PlayMode::Song);
            }
            return;
        };
        match value.as_str() {
            Some(SONG_MODE) => self.set_play_mode(PlayMode::Song),
            Some(PATTERN_MODE) => self.set_play_mode(PlayMode::Pattern),
            _ => wrong.push(format!("mode: {} is not a mode, the pattern mode used", value.to_json())),
        }
    }

    /// The first start: the simple view, the grid alone and nothing over it, one key away from a sound.
    fn start_simple(&mut self) {
        self.chrome.panes = Panes::folded();
        self.message = SIMPLE_START.to_owned();
    }

    /// Whether `editor` is over the view.
    fn is_over(&self, editor: OverEditor) -> bool {
        match editor {
            OverEditor::Kit => self.kit_editor.is_open(),
            OverEditor::Pedals => self.chrome.has_pedals,
        }
    }

    /// Where the user is, as `resume` keeps it.
    fn resume_record(&self) -> Value {
        let mut place = Object::new();
        if let Some(pattern) = self.pattern() {
            place.insert("pattern", Value::from(pattern.id.as_str()));
        }
        if let Some(song) = self.song() {
            place.insert("song", Value::from(song.id.as_str()));
        }
        place.insert("view", Value::from(self.workspace.view_button().setting()));
        place.insert("mode", Value::from(if self.is_song_mode() { SONG_MODE } else { PATTERN_MODE }));
        for (key, pane) in [(TRACK_EDITOR_KEY, EditorPane::Track), (NOTE_EDITOR_KEY, EditorPane::Note)] {
            place.insert(key, self.chrome.panes.setting(pane));
        }
        for editor in OverEditor::ALL {
            place.insert(editor.key(), Value::from(self.is_over(editor)));
        }
        let folded = self.synth_editor.folded().iter().map(|key| Value::from(key.as_str())).collect();
        place.insert(SYNTH_FOLDED_KEY, Value::Array(folded));
        Value::from(place)
    }

    /// Keep where the user is in the settings file, to start there next
    /// time (at quit, before a reload).
    pub fn save_resume(&mut self) {
        let Some(path) = &self.saving.settings_file else { return };
        if let Err(e) = store::save_setting(path, KEY, self.resume_record()) {
            let message = store::failed("place not kept for next time", path, e);
            self.save_failed(message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;
    use ordrumbox_test_support::scratch_dir;
    use std::path::PathBuf;

    /// Three patterns, two songs, its settings in `path`, read as they are now.
    fn session(path: &std::path::Path) -> Session {
        let (library, _) = Library::parse(
            r#"{"songs":[{"name":"verse"},{"name":"chorus"}],
                "patterns":[{"name":"a"},{"name":"b"},{"name":"c"}]}"#,
        )
        .unwrap();
        let mut s = Session::for_tests(library);
        s.open_settings(Some(PathBuf::from(path)));
        s
    }

    #[test]
    fn the_session_starts_where_it_was_left() {
        let dir = scratch_dir("resume");
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"colorScheme":2}"#).unwrap();
        let mut s = session(&path);
        s.show_pattern(2);
        s.select_song(1);
        s.show_mode(PlayMode::Song);
        s.show_view(crate::panel::ViewButton::Grid);
        s.toggle_note_editor();
        s.save_resume();
        assert!(store::load_setting(&path, "colorScheme").unwrap().is_some(), "the other settings are kept");

        let mut again = session(&path);
        again.load_resume();
        assert_eq!(again.status, Vec::<String>::new());
        assert_eq!((again.pattern_index, again.editor.selected_song()), (2, 1));
        assert_eq!((again.workspace, again.mode), (Workspace::Grid, PlayMode::Song));
        assert!(again.is_track_editor_shown() && !again.note_editor_shown());
        assert_eq!(OverEditor::ALL.map(|editor| again.is_over(editor)), [false, false]);
    }

    #[test]
    fn every_view_the_pedals_and_the_kit_editor_over_it_come_back() {
        let dir = scratch_dir("resume-views");
        let path = dir.join("settings.json");
        for workspace in Workspace::ALL {
            let mut s = session(&path);
            s.set_workspace(workspace);
            s.toggle_pedals();
            s.toggle_kit_editor();
            s.save_resume();
            let mut again = session(&path);
            again.load_resume();
            assert_eq!((again.workspace, again.kit_editor.is_open()), (workspace, true));
            again.toggle_kit_editor();
            assert!(again.is_pedals_open(), "under the kit editor");
        }
    }

    #[test]
    fn what_is_gone_or_wrong_is_reported_and_left_as_it_was() {
        let dir = scratch_dir("resume-wrong");
        let path = dir.join("settings.json");
        std::fs::write(
            &path,
            r#"{"resume":{"pattern":"gone","song":3,"view":"tape","mode":"tape","noteEditor":"no","trackEditor":false}}"#,
        )
        .unwrap();
        let mut s = session(&path);
        s.load_resume();
        assert_eq!(
            s.status,
            [
                r#"settings.json: resume: no pattern "gone", the first one shown; no song 3, the first one selected; view: "tape" is not a view, the grid shown; noteEditor: "no" is not the views that show it, left as it was; mode: "tape" is not a mode, the pattern mode used"#
            ]
        );
        assert_eq!((s.pattern_index, s.editor.selected_song(), s.workspace), (0, 0, Workspace::Grid));
        assert!(!s.is_track_editor_shown(), "what is right is used");
        std::fs::write(&path, r#"{"resume":1}"#).unwrap();
        let mut s = session(&path);
        s.load_resume();
        assert_eq!(s.status, ["settings.json: resume: 1 is not an object, not used"]);
    }

    #[test]
    fn the_first_start_shows_the_simple_view_which_is_kept_after() {
        let dir = scratch_dir("resume-simple");
        let path = dir.join("settings.json");
        assert!(is_first_start(Some(&path)));
        assert!(!is_first_start(None), "nowhere to keep it: no first start");
        let mut s = session(&path);
        s.saving.is_first_start = true;
        s.load_resume();
        assert_eq!(s.shown(), crate::view::Shown::grid_alone());
        assert_eq!(s.message, SIMPLE_START);
        assert!(s.chrome.overlay.is_none(), "nothing between the user and PLAY");
        s.save_resume();
        assert!(!is_first_start(Some(&path)));
        let mut again = session(&path);
        again.load_resume();
        assert_eq!(again.shown(), crate::view::Shown::grid_alone(), "the next start where it was left");
        // View > Simple view: both editors back, then both folded again.
        again.chrome.toggle_simple_view();
        assert_eq!(again.shown(), crate::view::Shown::all());
        again.toggle_note_editor();
        again.chrome.toggle_simple_view();
        assert_eq!(again.shown(), crate::view::Shown::grid_alone(), "from one editor shown: the simple view");
    }

    #[test]
    fn each_view_has_its_button() {
        let labels = Workspace::ALL.map(|w| w.view_button().label());
        assert_eq!(labels, ["GRID", "ORBIT", "ROLL", "SONG", "SYNTH", "MIX", "STAGE"]);
    }
}
