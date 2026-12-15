//! Project files: Save to `songs/` in the user data folder, Save as to a
//! folder picked, Load and Import, as `.odbox` files; Export song, a project
//! file of one song.

use std::time::{SystemTime, UNIX_EPOCH};

use ordrumbox_core::json::{Object, Value};

use super::Session;
use super::session_confirm::Pending;
use crate::frame;
use crate::menu_action::MenuAction;
use crate::panel::Rect;
use crate::panel::{Dropdown, Id};
use crate::store;
use ordrumbox_core::{Library, ProjectRecord};
use std::path::Path;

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

    /// Save: the project to `songs/<name>.odbox`.
    pub(super) fn save_project(&mut self) {
        let Some(dir) = &self.saving.projects_dir else {
            self.message = "Save failed: no user data folder".into();
            return;
        };
        let path = dir.join(self.project_file_name());
        let name = self.project_name();
        self.message = match store::save_project(&path, &self.project_record("savedAt")) {
            Ok(()) => {
                self.saving.saved_projects = true;
                format!("Project \"{name}\" saved")
            }
            Err(e) => format!("Save failed: {}: {e}", path.display()),
        };
    }

    /// Load: the projects saved, to choose from.
    pub(super) fn load_project_menu(&mut self) {
        let Some(dir) = &self.saving.projects_dir else {
            self.message = "No user data folder: no saved projects".into();
            return;
        };
        let files = match store::list_projects(dir) {
            Ok(files) => files,
            Err(e) => {
                self.message = format!("Projects not listed: {}: {e}", dir.display());
                return;
            }
        };
        if files.is_empty() {
            self.message = "No saved projects found".into();
            return;
        }
        let lines = files.into_iter().map(|f| {
            let label = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            (MenuAction::LoadProject(f), label)
        });
        let anchor = self.project_list_anchor();
        self.chrome
            .widgets
            .open_dropdown(Dropdown::from_actions(Id::SongMenu, anchor, lines, 0).with_title("Open Project"));
    }

    /// Where the Open list hangs: the middle of the window under the header.
    pub(super) fn project_list_anchor(&self) -> Rect {
        let (width, _, scale) = self.chrome.panel_size;
        Rect::new(width / 2 - 100 * scale, frame::body_top(scale), 200 * scale, 0)
    }

    /// The file a project is written to (`<name>.odbox`).
    pub(super) fn project_file_name(&self) -> String {
        format!("{}.odbox", store::safe_name(&self.project_name()))
    }

    /// Save as: the project to `path`.
    pub(super) fn save_project_as(&mut self, path: &Path) {
        let name = self.project_name();
        self.message = match store::save_project(path, &self.project_record("savedAt")) {
            Ok(()) => format!("Project \"{name}\" saved to {}", path.display()),
            Err(e) => format!("Save failed: {}: {e}", path.display()),
        };
    }

    /// The file of song `s` alone: the song, its patterns and the synth
    /// presets they play (`Library::song_record`). `None` past the last song.
    pub(super) fn song_record(&self, s: usize, stamp: &str) -> Option<Value> {
        self.editor.library().song_record(s, self.synths.presets.as_object(), (stamp, now_ms()))
    }

    /// Export song: the selected song alone to `path`.
    pub(super) fn export_song(&mut self, path: &Path) {
        self.message = match self.write_song(self.editor.selected_song(), path) {
            Ok(message) | Err(message) => message,
        };
    }

    /// Song `s` alone to `path`; what was written, or why not.
    pub(super) fn write_song(&self, s: usize, path: &Path) -> Result<String, String> {
        let name = self.editor.library().songs.get(s).ok_or("no song to export")?.name.clone();
        let record = self.song_record(s, "exportedAt").ok_or("no song to export")?;
        store::save_project(path, &record).map_err(|e| format!("not exported: {}: {e}", path.display()))?;
        Ok(format!("Song \"{name}\" exported to {}", path.display()))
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
            Ok(opened) => opened.message(done),
            Err(e) => e,
        };
    }

    /// `library` in the place of the library: one undo step, `description`.
    pub(super) fn put_library(&mut self, library: Library, description: &str) {
        self.editor.replace_library(library, 0, description);
        self.show_library_put(0);
    }

    /// The views after a library put in the place of the other: pattern
    /// `pattern_index` selected, the song panel back at its top.
    fn show_library_put(&mut self, pattern_index: usize) {
        self.pattern_index = pattern_index;
        self.song_panel.scroll = (0, 0);
        self.after_history(None);
    }

    /// The project file at `path`, read.
    fn project_file(&self, path: &Path) -> Result<ProjectRecord, String> {
        let value = store::load_json(path).map_err(|e| format!("Load failed: {e}"))?;
        Library::from_project_record(&value, &self.editor.library().info)
            .ok_or_else(|| format!("Load failed: {}: not a project file", path.display()))
    }

    /// Import song: the song of the song file at `path` added to the
    /// project with its patterns, its synth presets joining the library's
    /// own (one undo step), and selected; what was added, or why not.
    pub(super) fn import_song(&mut self, path: &Path) -> Result<String, String> {
        let record = self.project_file(path)?;
        let synths = record.library.synths.clone().map(|presets| self.with_own_synths(presets));
        let imported = self.editor.import_song(&record.library, synths)?;
        self.after_history(None);
        let mut message =
            format!("Song \"{}\" imported with {} new pattern(s)", imported.name, imported.added_pattern_count);
        if !imported.renamed.is_empty() {
            let renamed: Vec<String> = imported.renamed.iter().map(|(from, to)| format!("{from} → {to}")).collect();
            message += &format!("; renamed, as the project has those names: {}", renamed.join(", "));
        }
        if let Some(repaired) = record.report.summary(&path.file_name().unwrap_or_default().to_string_lossy()) {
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
        library.synths = library.synths.map(|presets| self.with_own_synths(presets));
        self.editor.load_library(library, record.selected_song);
        self.show_library_put(record.selected_pattern);
        let repaired = record.report.summary(&path.file_name().unwrap_or_default().to_string_lossy());
        Ok(OpenedProject { name, repaired })
    }

    /// The library's own synth presets with those of a song file, `presets`,
    /// joined or replacing them: opening a song keeps the other presets.
    /// One the assets hold as it is stays theirs.
    fn with_own_synths(&self, presets: Object) -> Object {
        let mut own = self.editor.library().synths.clone().unwrap_or_default();
        for (key, preset) in presets.iter() {
            if self.synths.assets.get(key) == Some(preset) {
                own.remove(key);
            } else {
                own.insert(key, preset.clone());
            }
        }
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
        let said = format!("Project \"{}\" {done}", self.name);
        match &self.repaired {
            Some(repaired) => format!("{said}; {repaired}"),
            None => said,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::OverlayKey;
    use super::*;
    use crate::menu::Command;
    use crate::picker::Export;
    use crate::session::session_song::tests::{clips, session};
    use ordrumbox_core::json;

    #[test]
    fn save_as_and_export_write_to_the_folder_picked() {
        let mut s = session();
        let dir = ordrumbox_test_support::scratch_dir("song-destination");
        s.chrome.last_dir = Some(dir.clone());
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
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn replacing_a_file_is_confirmed() {
        let mut s = session();
        let dir = ordrumbox_test_support::scratch_dir("song-replace");
        s.chrome.last_dir = Some(dir.clone());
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
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_exported_song_opens_alone_and_keeps_the_other_synth_presets() {
        let (library, _) = Library::parse(
            r#"{"songs":[{"name":"s","clips":[{"pattern":"b"}]},{"name":"other","clips":[{"pattern":"a"}]}],
                "patterns":[{"name":"a"},{"name":"b","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"lead"}]}]}"#,
        )
        .unwrap();
        let mut s = Session::new(library, crate::kits::KitSet::empty(), Vec::new());
        let lead = json::parse(r#"{"vco1":{"gain":0.5}}"#).unwrap();
        s.put_synths(&[("lead", Some(lead.clone())), ("pad", Some(lead.clone()))], "Presets".into(), None);
        let dir = ordrumbox_test_support::scratch_dir("song-export");
        let path = dir.join("s.odbox");
        s.message = s.write_song(0, &path).unwrap();
        assert_eq!(s.message, format!("Song \"s\" exported to {}", path.display()));

        // Another preset under the same key, one deleted: the song's comes back, the other stays.
        let other = json::parse(r#"{"vco1":{"gain":0.1}}"#).unwrap();
        s.put_synths(&[("lead", Some(other))], "Other lead".into(), None);
        s.put_synths(&[("pad", None)], "No pad".into(), None);
        s.put_synths(&[("keep", Some(lead.clone()))], "Keep".into(), None);
        s.load_project_file(&path);
        assert_eq!(s.message, "Project \"s\" opened");
        let library = s.editor.library();
        assert_eq!(library.songs.iter().map(|song| song.name.as_str()).collect::<Vec<_>>(), ["s"]);
        assert_eq!(library.patterns.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b"]);
        s.refresh_synths();
        assert_eq!(s.synths.presets.get("lead"), Some(&lead));
        assert_eq!(s.synths.presets.get("keep"), Some(&lead));
        assert_eq!(s.synths.presets.get("pad"), None, "a preset the song does not play is not in its file");
        std::fs::remove_dir_all(dir).unwrap();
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

        s.picked(crate::picker::Purpose::ImportSong, path.clone());
        assert_eq!(s.message, "Song \"s 2\" imported with 0 new pattern(s)");
        let library = s.editor.library();
        assert_eq!(library.songs.iter().map(|song| song.name.as_str()).collect::<Vec<_>>(), ["s", "s 2"]);
        assert_eq!(library.patterns.len(), 2, "b, the same, is played from the project");
        assert_eq!(s.editor.selected_song(), 1);
        assert_eq!(s.project_name(), "mine", "the project stays");
        s.refresh_synths();
        assert_eq!(s.synths.presets.get("lead"), Some(&lead));
        s.undo();
        assert_eq!(s.editor.library().songs.len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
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
        assert_eq!(s.message, "Project \"lib\" opened");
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
        assert_eq!(s.message, format!("Load failed: {}: not a project file", path.display()));
        // A file that is not JSON: its path, then why.
        std::fs::write(&path, "{").unwrap();
        s.load_project_file(&path);
        assert!(s.message.starts_with(&format!("Load failed: {}: ", path.display())), "{}", s.message);
        std::fs::remove_dir_all(dir).unwrap();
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
        assert!(s.message.starts_with("Project \"bad\" opened; bad.odbox: "), "{}", s.message);
        assert!(s.message.contains("value(s) repaired"), "{}", s.message);
        assert!(s.message.contains("song clip(s) dropped"), "{}", s.message);
        assert!(s.status.is_empty(), "an action, not the start: {:?}", s.status);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
