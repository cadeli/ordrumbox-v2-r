//! Project files: Save to `songs/` in the user data folder, Save as to a
//! folder picked, Load and Import, as `.odbox` files; Export song, a project
//! file of one song.

use std::time::{SystemTime, UNIX_EPOCH};

use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::wording::count_label;

use super::Session;
use super::session_confirm::Pending;
use super::session_overlay::Overlay;
use crate::file_request::{Export, FileTarget};
use crate::frame;
use crate::menu_action::MenuAction;
use crate::panel::{Dropdown, Id};
use crate::rect::Rect;
use crate::view::NoticeButton;
use ordrumbox_core::{Library, ProjectRecord};
use ordrumbox_logic::OPEN_PROJECT;
use ordrumbox_system::store;
use std::path::Path;

/// The undo step of File > Import library.
pub(super) const IMPORT_LIBRARY: &str = "Import library";
/// The undo step of File > Load the starter library.
pub(super) const LOAD_STARTER: &str = "Load the starter library";

/// The time now, in milliseconds since 1970 (negative for a clock set before).
fn now_ms() -> f64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(since) => since.as_secs_f64() * 1000.0,
        Err(before) => -before.duration().as_secs_f64() * 1000.0,
    }
}

impl Session {
    /// The project file of the library: its patterns, its songs, what is selected.
    pub(super) fn project_record(&self, stamp: &str) -> Value {
        let library = self.editor.library();
        library.project_record(&self.project_name(), self.pattern_index, self.editor.selected_song(), (stamp, now_ms()))
    }

    /// Save: the project to `songs/<name>.odbox`, once confirmed when that
    /// file may be another project ([`Self::may_replace_project`]).
    pub(super) fn save_project(&mut self) {
        let Some(dir) = &self.saving.projects_dir else {
            self.message = "save failed: no user data folder".into();
            return;
        };
        let path = dir.join(self.project_file_name());
        if self.may_replace_project(&path) {
            let (export, focus) = (Export::Project, NoticeButton::Keep);
            self.chrome.overlay = Some(Overlay::ConfirmOverwrite { export, target: FileTarget::Whole, path, focus });
            return;
        }
        let name = self.project_name();
        self.message = match self.write_project(&path) {
            Ok(()) => {
                self.saving.has_saved_projects = true;
                format!("project \"{name}\" saved")
            }
            Err(e) => store::failed("Save failed", &path, e),
        };
    }

    /// There is a file at `path` that the library was neither opened from
    /// nor saved to: another project, whose name gives the same file name.
    pub(super) fn may_replace_project(&self, path: &Path) -> bool {
        path.exists() && self.saving.project_file.as_deref() != Some(path)
    }

    /// The project to `path`, which is its file from now on.
    pub(super) fn write_project(&mut self, path: &Path) -> std::io::Result<()> {
        store::save_project(path, &self.project_record("savedAt"))?;
        self.saving.project_file = Some(path.to_path_buf());
        Ok(())
    }

    /// After the undo or the redo of step `description`: when it put another
    /// library in the place of this one, which file that one is in is not known.
    pub(super) fn forget_project_file(&mut self, description: &str) {
        if [OPEN_PROJECT, IMPORT_LIBRARY, LOAD_STARTER].contains(&description) {
            self.saving.project_file = None;
        }
    }

    /// Load: the projects saved, to choose from.
    pub(super) fn load_project_menu(&mut self) {
        let Some(dir) = &self.saving.projects_dir else {
            self.message = "no user data folder: no saved projects".into();
            return;
        };
        let files = match store::list_projects(dir) {
            Ok(files) => files,
            Err(e) => {
                self.message = store::failed("projects not listed", dir, e);
                return;
            }
        };
        if files.is_empty() {
            self.message = "no saved projects found".into();
            return;
        }
        let lines = files.into_iter().map(|f| {
            let label = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            (MenuAction::LoadProject(f), label)
        });
        let anchor = self.project_list_anchor();
        self.chrome
            .widgets
            .show_dropdown(Dropdown::from_actions(Id::SongMenu, anchor, lines, 0).with_title("Open Project"));
    }

    /// Where the Open list hangs: the middle of the window under the header.
    pub(super) fn project_list_anchor(&self) -> Rect {
        let (width, _, scale) = self.chrome.window_size();
        Rect::new(width / 2 - 100 * scale, frame::body_top(scale), 200 * scale, 0)
    }

    /// The file a project is written to (`<name>.odbox`).
    pub(super) fn project_file_name(&self) -> String {
        format!("{}.odbox", store::safe_name(&self.project_name()))
    }

    /// Save as: the project to `path`.
    pub(super) fn save_project_as(&mut self, path: &Path) {
        let name = self.project_name();
        self.message = match self.write_project(path) {
            Ok(()) => format!("project \"{name}\" saved to {}", path.display()),
            Err(e) => store::failed("Save failed", path, e),
        };
    }

    /// The file of song `s` alone: the song, its patterns and the synth
    /// presets they play (`Library::song_record`). `None` past the last song.
    pub(super) fn song_record(&self, s: usize, stamp: &str) -> Option<Value> {
        self.editor.library().song_record(s, self.synths.presets().as_object(), (stamp, now_ms()))
    }

    /// Song `s` alone to `path`; what was written, or why not.
    pub(super) fn write_song(&self, s: usize, path: &Path) -> Result<String, String> {
        let name = self.editor.library().songs.get(s).ok_or("no song to export")?.name.clone();
        let record = self.song_record(s, "exportedAt").ok_or("no song to export")?;
        store::save_project(path, &record).map_err(|e| store::failed("not exported", path, e))?;
        Ok(format!("song \"{name}\" exported to {}", path.display()))
    }

    /// A saved project chosen in the Open list.
    pub(super) fn load_project_file(&mut self, path: &Path) {
        self.open_project_file(path, "opened");
    }

    /// Import (the file picker), or a `.odbox` dropped on the window.
    pub(super) fn import_project(&mut self, path: &Path) {
        self.ask(Pending::ImportProject(path.to_path_buf()));
    }

    /// The import confirmed.
    pub(super) fn import_project_now(&mut self, path: &Path) {
        self.open_project_file(path, "imported");
    }

    /// The project at `path` in the place of the library; the message says
    /// it was `done`, or why not.
    fn open_project_file(&mut self, path: &Path, done: &str) {
        self.message = match self.read_project_file(path) {
            Ok(opened) => self.with_missing_kit(opened.message(done)),
            Err(e) => e,
        };
    }

    /// `library` in the place of the library: one undo step, `description`.
    pub(super) fn put_library(&mut self, library: Library, description: &str) {
        self.editor.replace_library(library, 0, description);
        self.saving.project_file = None;
        self.show_library_put(0);
    }

    /// `library`, this one with more at the end of its lists, in its place:
    /// one undo step, `description`; what is selected and shown stays.
    pub(super) fn put_grown_library(&mut self, library: Library, description: &str) {
        self.editor.grow_library(library, self.editor.selected_song(), description);
        let shown = self.shown_place();
        self.after_history(shown.as_ref());
    }

    /// The views after a library put in the place of the other: pattern
    /// `pattern_index` selected, the song panel back at its top, the loops
    /// and the lanes taken back of the other forgotten.
    fn show_library_put(&mut self, pattern_index: usize) {
        self.pattern_index = pattern_index;
        self.song_panel.scroll_to_start();
        // Another library may hold the same ids, for other songs and patterns.
        self.transport.song_loop = None;
        self.transport.pattern_loop = None;
        self.forget_taken_back();
        self.after_history(None);
    }

    /// The project file at `path`, read.
    fn project_file(&self, path: &Path) -> Result<ProjectRecord, String> {
        let value = store::load_json(path).map_err(|e| format!("load failed: {e}"))?;
        Library::from_project_record(&value, &self.editor.library().info)
            .ok_or_else(|| format!("load failed: {}: not a project file", path.display()))
    }

    /// Import song: the song of the song file at `path` added to the
    /// project with its patterns, its synth presets joining the library's
    /// own (one undo step), and selected; what was added, or why not.
    pub(super) fn import_song(&mut self, path: &Path) -> Result<String, String> {
        let record = self.project_file(path)?;
        let synths = record.library.synths.as_ref().map(|presets| self.with_own_synths(presets));
        let imported = self.editor.import_song(&record.library, synths)?;
        self.after_history(None);
        let mut message = format!(
            "song \"{}\" imported with {}",
            imported.name,
            count_label(imported.added_pattern_count, "new pattern")
        );
        if !imported.renamed.is_empty() {
            let renamed: Vec<String> = imported.renamed.iter().map(|(from, to)| format!("{from} → {to}")).collect();
            message += &format!("; renamed, as the project has those names: {}", renamed.join(", "));
        }
        if let Some(repaired) = record.report.summary(&store::shown_file_name(path)) {
            message += &format!("; {repaired}");
        }
        Ok(message)
    }

    /// Read a project file and put it in the place of the library
    /// (one undo step); its name, and what had to be repaired.
    pub(super) fn read_project_file(&mut self, path: &Path) -> Result<OpenedProject, String> {
        let record = self.project_file(path)?;
        let fallback = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let name = record.name.clone().unwrap_or(fallback);
        let mut library = record.library;
        library.info.insert("name", Value::from(name.as_str()));
        library.synths = library.synths.map(|presets| self.with_own_synths(&presets));
        self.editor.load_library(library, record.selected_song);
        self.saving.project_file = Some(path.to_path_buf());
        self.show_library_put(record.selected_pattern);
        let repaired = record.report.summary(&store::shown_file_name(path));
        Ok(OpenedProject { name, repaired })
    }

    /// The library's own synth presets with those of a song file, `presets`,
    /// joined or replacing them: opening a song keeps the other presets.
    /// One the assets hold as it is stays theirs.
    fn with_own_synths(&self, presets: &Object) -> Object {
        let mut own = self.editor.library().synths.clone().unwrap_or_default();
        let (shipped, others): (Vec<_>, Vec<_>) =
            presets.iter().partition(|(key, preset)| self.synths.assets().get(key) == Some(preset));
        for (key, _) in shipped {
            own.remove(key);
        }
        own.extend(others.into_iter().map(|(key, preset)| (key.to_owned(), preset.clone())));
        own
    }
}

/// A project file read in the place of the library.
#[derive(Debug)]
pub(super) struct OpenedProject {
    pub(super) name: String,
    /// What loading it repaired or left out (values that took their
    /// default, song clips dropped), if anything.
    pub(super) repaired: Option<String>,
}

impl OpenedProject {
    /// What the action tells: the project `done`, and what was repaired.
    fn message(&self, done: &str) -> String {
        let said = format!("project \"{}\" {done}", self.name);
        match &self.repaired {
            Some(repaired) => format!("{said}; {repaired}"),
            None => said,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::file_request::Export;
    use crate::overlay_key::OverlayKey;
    use crate::session::session_song::tests::{clips, session};
    use ordrumbox_core::json;

    #[test]
    fn save_as_and_export_write_to_the_folder_picked() {
        let mut s = session();
        let dir = ordrumbox_test_support::scratch_dir("song-destination");
        s.chrome.last_dir = Some(dir.to_path_buf());
        let name = store::safe_name(&s.project_name());
        let path = dir.join(format!("{name}.odbox"));

        // Escape writes nothing.
        s.run(Command::SaveProjectAs);
        assert!(s.overlay_open());
        s.overlay_key(OverlayKey::Escape);
        assert!(!path.exists());

        let song_path = dir.join("s.odbox");
        for (command, path, stamp) in
            [(Command::SaveProjectAs, &path, "savedAt"), (Command::ExportSong, &song_path, "exportedAt")]
        {
            s.run(command);
            s.overlay_key(OverlayKey::Enter);
            assert!(!s.overlay_open());
            assert!(s.message.contains(&path.display().to_string()), "{}", s.message);
            assert!(std::fs::read_to_string(path).unwrap().contains(stamp), "{command:?}");
            std::fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn replacing_a_file_is_confirmed() {
        let mut s = session();
        let dir = ordrumbox_test_support::scratch_dir("song-replace");
        s.chrome.last_dir = Some(dir.to_path_buf());
        let path = dir.join(s.export_file_name(Export::Song).unwrap());
        std::fs::write(&path, "old").unwrap();

        // Escape keeps the file.
        s.run(Command::ExportSong);
        s.overlay_key(OverlayKey::Enter);
        assert!(s.overlay_open());
        s.overlay_key(OverlayKey::Escape);
        assert!(!s.overlay_open());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");

        // Enter is the default button: it keeps too.
        s.run(Command::ExportSong);
        s.overlay_key(OverlayKey::Enter);
        s.overlay_key(OverlayKey::Enter);
        assert!(!s.overlay_open());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");

        // Arrows move to "Replace it", Enter runs it.
        s.run(Command::ExportSong);
        s.overlay_key(OverlayKey::Enter);
        s.overlay_key(OverlayKey::Move(1));
        s.overlay_key(OverlayKey::Enter);
        assert!(!s.overlay_open());
        assert!(std::fs::read_to_string(&path).unwrap().contains("exportedAt"));
    }

    #[test]
    fn an_exported_song_opens_alone_and_keeps_the_other_synth_presets() {
        let (library, _) = Library::parse(
            r#"{"songs":[{"name":"s","clips":[{"pattern":"b"}]},{"name":"other","clips":[{"pattern":"a"}]}],
                "patterns":[{"name":"a"},{"name":"b","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"lead"}]}]}"#,
        )
        .unwrap();
        let mut s = Session::for_tests(library);
        let lead = json::parse(r#"{"vco1":{"gain":0.5}}"#).unwrap();
        s.put_synths(&[("lead", Some(lead.clone())), ("pad", Some(lead.clone()))], "Presets".into(), None);
        let dir = ordrumbox_test_support::scratch_dir("song-export");
        let path = dir.join("s.odbox");
        s.message = s.write_song(0, &path).unwrap();
        assert_eq!(s.message, format!("song \"s\" exported to {}", path.display()));

        // Another preset under the same key, one deleted: the song's comes back, the other stays.
        let other = json::parse(r#"{"vco1":{"gain":0.1}}"#).unwrap();
        s.put_synths(&[("lead", Some(other))], "Other lead".into(), None);
        s.put_synths(&[("pad", None)], "No pad".into(), None);
        s.put_synths(&[("keep", Some(lead.clone()))], "Keep".into(), None);
        s.load_project_file(&path);
        assert_eq!(s.message, "project \"s\" opened");
        let library = s.editor.library();
        assert_eq!(library.songs.iter().map(|song| song.name.as_str()).collect::<Vec<_>>(), ["s"]);
        assert_eq!(library.patterns.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b"]);
        s.refresh_synths();
        assert_eq!(s.synths.presets().get("lead"), Some(&lead));
        assert_eq!(s.synths.presets().get("keep"), Some(&lead));
        assert_eq!(s.synths.presets().get("pad"), None, "a preset the song does not play is not in its file");
    }

    #[test]
    fn an_imported_song_joins_the_project() {
        let mut s = session();
        let dir = ordrumbox_test_support::scratch_dir("song-import");
        let path = dir.join("s.odbox");
        s.write_song(0, &path).unwrap();
        let lead = json::parse(r#"{"vco1":{"gain":0.5}}"#).unwrap();
        let mut record = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        record
            .as_object_mut()
            .unwrap()
            .insert("synthPresets", json::parse(r#"{"lead":{"vco1":{"gain":0.5}}}"#).unwrap());
        std::fs::write(&path, record.to_json()).unwrap();
        s.commit_text(Id::ProjectName, "mine");

        s.picked(crate::file_request::Purpose::ImportSong, &FileTarget::Whole, path.clone());
        assert_eq!(s.message, "song \"s 2\" imported with 0 new patterns");
        let library = s.editor.library();
        assert_eq!(library.songs.iter().map(|song| song.name.as_str()).collect::<Vec<_>>(), ["s", "s 2"]);
        assert_eq!(library.patterns.len(), 2, "b, the same, is played from the project");
        assert_eq!(s.editor.selected_song(), 1);
        assert_eq!(s.project_name(), "mine", "the project stays");
        s.refresh_synths();
        assert_eq!(s.synths.presets().get("lead"), Some(&lead));
        s.undo();
        assert_eq!(s.editor.library().songs.len(), 1);
    }

    #[test]
    fn project_files_load_as_one_undo_step() {
        let mut s = session();
        let dir = ordrumbox_test_support::scratch_dir("song-load");
        let path = dir.join("lib.odbox");
        store::save_project(&path, &s.project_record("savedAt")).unwrap();
        s.editor.add_pattern_at_measure("a", 5, None, None).unwrap();
        s.commit_text(Id::ProjectName, "changed");
        s.load_project_file(&path);
        assert_eq!(s.message, "project \"lib\" opened");
        assert_eq!(clips(&s), [("b".into(), 0, 2.0)]);
        assert_eq!(s.editor.history().next_undo(), Some("Open project"));
        s.undo();
        assert_eq!(clips(&s).len(), 2);
        assert_eq!(s.project_name(), "changed");
        std::fs::write(&path, r#"{"songs":[]}"#).unwrap();
        s.import_project(&path);
        // The confirm's default keeps: ENTER closes it, the import did not run.
        s.overlay_key(OverlayKey::Enter);
        assert!(!s.overlay_open());
        // Confirming it runs it, and the invalid file is reported.
        s.import_project(&path);
        s.overlay_key(OverlayKey::Move(1));
        s.overlay_key(OverlayKey::Enter);
        assert_eq!(s.message, format!("load failed: {}: not a project file", path.display()));
        // A file that is not JSON: its path, then why.
        std::fs::write(&path, "{").unwrap();
        s.load_project_file(&path);
        assert!(s.message.starts_with(&format!("load failed: {}: ", path.display())), "{}", s.message);
    }

    #[test]
    fn what_opening_a_project_repaired_is_told() {
        let mut s = session();
        let dir = ordrumbox_test_support::scratch_dir("song-repaired");
        let path = dir.join("bad.odbox");
        std::fs::write(
            &path,
            r#"{"name":"bad","patterns":[{"name":"a","beatCount":"four"}],"songs":[{"name":"s","clips":[{"pattern":"gone","measure":0}]}],"selectedPattern":9}"#,
        )
        .unwrap();
        s.load_project_file(&path);
        assert!(s.message.starts_with("project \"bad\" opened; bad.odbox: "), "{}", s.message);
        assert!(s.message.contains(" repaired"), "{}", s.message);
        assert!(s.message.contains(" dropped, first"), "{}", s.message);
        assert!(s.status.is_empty(), "an action, not the start: {:?}", s.status);
    }
}
