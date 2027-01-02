//! The user's files from the File menu (`user_data.rs`): the library
//! exported to a file and imported from one, the starter library loaded again,
//! the user data folder backed up, restored, changed and opened.
//!
//! What replaces the library is one undo step. What replaces the user's
//! files moves the ones there to `backups/` first, then loads the session
//! again from the files, as at start.

use super::session_confirm::Pending;
use super::session_project_files::{IMPORT_LIBRARY, LOAD_STARTER};
use super::{LibrarySource, Session, no_output};
use crate::file_request::{FileTarget, Purpose};
use ordrumbox_core::json::Object;
use ordrumbox_core::wording::count_label;
use ordrumbox_core::{Library, LoadReport};
use ordrumbox_system::{assets, single_instance, store, user_data};
use std::path::{Path, PathBuf};

/// The file File > Export library writes: never named as the library the
/// app saves to, so an export to the user data folder replaces nothing.
pub(super) const LIBRARY_FILE_NAME: &str = "ordrumbox-library.json";

pub(super) const NO_USER_FOLDER: &str = "no user data folder";
/// The refusal of an export a tool asks for without a user data folder.
pub(super) const NO_EXPORTS_DIR: &str = "no user data folder to export to";

/// A library file read: the library, and what reading it repaired or left out.
pub(super) fn read_library(path: &Path) -> Result<(Library, LoadReport), String> {
    store::load_chosen(path)?.ok_or_else(|| format!("{}: not found", path.display()))
}

/// `message`, then what loading the file at `path` repaired or left out.
fn with_repaired(message: String, report: &LoadReport, path: &Path) -> String {
    match report.summary(&store::shown_file_name(path)) {
        Some(repaired) => format!("{message}; {repaired}"),
        None => message,
    }
}

impl Session {
    /// The user data folder: the library file's, else the one the store
    /// names; none for a library held in memory, which touches no file of the user's.
    pub(super) fn user_folder(&self) -> Option<PathBuf> {
        if !self.saving.has_user_files {
            return None;
        }
        self.saving.library_path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).or_else(store::user_dir)
    }

    /// The library was edited and has no file to save to: to load the
    /// session again, or to quit, loses the edits.
    pub(super) fn has_unsavable_edits(&self) -> bool {
        self.saving.has_unsavable_edits(self.library_revision())
    }

    /// What the notice of an action that loads the session again adds when edits would be lost.
    pub(super) fn lost_edits_warning(&self) -> Option<String> {
        self.has_unsavable_edits()
            .then(|| "Your edits are in no file and will be lost: File > Export library keeps them.".to_owned())
    }

    /// The assets' library file (the starter library).
    pub(super) fn starter_library_path(&self) -> Option<PathBuf> {
        Some(self.assets_dir.as_ref()?.join("data").join(assets::LIBRARY))
    }

    /// Whether the starter library can be loaded.
    pub(super) fn has_starter(&self) -> bool {
        self.assets_dir.is_some()
    }

    /// File > Export library: the library to `path`, as the app saves it.
    pub(super) fn export_library(&mut self, path: &Path) {
        self.message = match store::save(path, self.editor.library()) {
            Ok(()) => format!("library exported to {}", path.display()),
            Err(e) => store::failed("not exported", path, e),
        };
    }

    /// File > Import library, once confirmed: its synth presets join the
    /// presets, replacing those of the same name; one undo step.
    pub(super) fn import_library_now(&mut self, path: &Path) {
        self.message = match read_library(path) {
            Ok((mut library, report)) => {
                let mut synths = self.editor.library().synths.clone().unwrap_or_default();
                let imported: Vec<_> =
                    library.synths.iter().flat_map(Object::iter).filter(|(_, p)| !p.is_null()).collect();
                let presets = match imported.len() {
                    0 => String::new(),
                    count => format!(", {}", count_label(count, "synth preset")),
                };
                for (key, preset) in imported {
                    synths.insert(key, preset.clone());
                }
                library.synths = Some(synths);
                self.put_library(library, IMPORT_LIBRARY);
                self.with_missing_kit(with_repaired(
                    format!("library imported from {}{presets}", path.display()),
                    &report,
                    path,
                ))
            }
            Err(e) => format!("not imported: {e}"),
        };
    }

    /// File > Load the starter library, once confirmed.
    pub(super) fn load_starter_library_now(&mut self) {
        let Some(path) = self.starter_library_path() else {
            self.message = "no assets folder: no starter library".into();
            return;
        };
        self.message = match read_library(&path) {
            Ok((library, report)) => {
                self.put_library(library, LOAD_STARTER);
                self.with_missing_kit(with_repaired(
                    "starter library loaded (Edit > Undo brings yours back)".to_owned(),
                    &report,
                    &path,
                ))
            }
            Err(e) => format!("starter library not loaded: {e}"),
        };
    }

    /// The session loaded again from the user's files, as at start: what
    /// starts the sound output (closed first), the update check's waker, the MCP link, the action log
    /// and what the program was asked for or gave (its lock) kept; `message`
    /// shown, with the settings that could not be saved before. The library
    /// and the kits are written first ([`Self::write_pending`]).
    pub(super) fn reload(&mut self, message: String) {
        let message = self.with_failures(message);
        let program = std::mem::take(&mut self.program);
        let action_log = std::mem::take(&mut self.action_log);
        let waker = self.updates.take_waker();
        let mcp = self.mcp.take();
        let start_output = self.playback.close_output().unwrap_or_else(|| Box::new(no_output));
        let offers = self.playback.offers();
        *self = Self::load(start_output, LibrarySource::UserFile);
        *self.playback.offers_mut() = offers;
        self.action_log = action_log;
        self.program = program;
        self.program.follow_user_folder();
        // The settings may be other ones, which choose other ports.
        self.program.midi_changed = true;
        if let Some(waker) = waker {
            self.updates.keep_waker(waker);
        }
        // The folder may have changed: `ordrumbox --mcp` looks for the link in the new one.
        if let Some(mcp) = mcp {
            if let Err(e) =
                store::mcp_endpoint_path().ok_or_else(|| NO_USER_FOLDER.to_owned()).and_then(|p| mcp.announce(&p))
            {
                self.status.push(format!("MCP not available: {e}"));
            }
            self.mcp = Some(mcp);
        }
        self.message = message;
    }

    /// `message`, then the writes that failed since [`Self::write_pending`]
    /// began, which it would hide.
    fn with_failures(&mut self, message: String) -> String {
        std::iter::once(message).chain(self.saving.take_failures()).collect::<Vec<_>>().join("; ")
    }

    /// File > Back up user data: the user's files to folder `to`.
    pub(super) fn back_up_user_data(&mut self, to: &Path) {
        let Some(dir) = self.user_folder() else {
            self.message = format!("not backed up: {NO_USER_FOLDER}");
            return;
        };
        if let Err(e) = Self::other_library_refusal().and_then(|()| self.write_pending()) {
            self.message = format!("not backed up: {e}");
            return;
        }
        let message = match user_data::back_up(&dir, to) {
            Ok(names) => {
                let missing = if self.has_unsavable_edits() { "; your edits are in no file, nor in it" } else { "" };
                format!("user data backed up to {} ({}){missing}", to.display(), names.join(", "))
            }
            Err(e) => format!("not backed up: {e}"),
        };
        self.message = self.with_failures(message);
    }

    /// File > Restore user data: pick the backup's folder, from the files
    /// moved aside when there are some.
    pub(super) fn open_restore(&mut self) {
        let backups = self.user_folder().map(|d| d.join(user_data::BACKUPS_DIR)).filter(|d| d.is_dir());
        let start = backups.or_else(|| self.chrome.last_dir.clone());
        self.ask_file(Purpose::RestoreUserData, FileTarget::Whole, start.as_deref(), None);
    }

    /// The backup's folder is picked: asked, unless it holds nothing to restore.
    pub(super) fn ask_restore(&mut self, backup: PathBuf) {
        if user_data::present(&backup).is_empty() {
            self.message = format!("not restored: no orDrumbox user files in {}", backup.display());
            return;
        }
        self.ask(Pending::RestoreUserData(backup));
    }

    /// File > Restore user data, once confirmed: the user's files moved
    /// aside, the backup's put in their place, the session loaded again.
    pub(super) fn restore_user_data_now(&mut self, backup: &Path) {
        let Some(dir) = self.user_folder() else {
            self.message = format!("not restored: {NO_USER_FOLDER}");
            return;
        };
        if let Err(e) = Self::other_library_refusal().and_then(|()| self.write_pending()) {
            self.message = format!("not restored: {e}");
            return;
        }
        match user_data::restore(backup, &dir, &user_data::now_stamp()) {
            Ok(restored) => {
                let kept = restored
                    .aside
                    .map_or_else(String::new, |a| format!("; the files before it are in {}", a.folder.display()));
                self.reload(format!("restored from {} ({}){kept}", backup.display(), restored.names.join(", ")));
            }
            Err(e) => self.message = self.with_failures(format!("not restored: {e}")),
        }
    }

    /// The refusal of what works on the user's files by their names, when
    /// `$ORDRUMBOX_LIBRARY` gives the library another one: it would be left out.
    fn other_library_refusal() -> Result<(), String> {
        match store::env_library() {
            Some(file) if file.file_name().is_none_or(|name| name != store::FILE_NAME) => Err(format!(
                "{} names the library file {}, not {}: copy it yourself",
                store::ENV_VAR,
                file.display(),
                store::FILE_NAME
            )),
            _ => Ok(()),
        }
    }

    /// Why the user data folder cannot be changed from the app, if it cannot.
    fn user_folder_refusal(&self) -> Option<String> {
        if !self.saving.has_user_files {
            return Some(format!("{NO_USER_FOLDER}: the library is held in memory"));
        }
        store::env_library().map(|file| {
            format!(
                "{} names the library file ({}): its folder is the user data folder",
                store::ENV_VAR,
                file.display()
            )
        })
    }

    /// File > Change user data folder: pick it, from the current one's parent.
    pub(super) fn open_user_folder_picker(&mut self) {
        if let Some(refusal) = self.user_folder_refusal() {
            self.message = refusal;
            return;
        }
        let start = self.user_folder().and_then(|d| d.parent().map(Path::to_path_buf));
        self.ask_file(Purpose::UserFolder, FileTarget::Whole, start.as_deref(), None);
    }

    /// File > Use the default user data folder.
    pub(super) fn use_default_user_folder(&mut self) {
        if let Some(refusal) = self.user_folder_refusal() {
            self.message = refusal;
            return;
        }
        match store::default_dir() {
            Some(dir) => self.ask_user_folder(dir),
            None => self.message = "no default user data folder on this system".into(),
        }
    }

    /// Folder `dir` is picked as the user data folder: asked, unless it is already.
    pub(super) fn ask_user_folder(&mut self, dir: PathBuf) {
        if self.user_folder().is_some_and(|current| store::same_folder(&current, &dir)) {
            self.message = format!("{} is already the user data folder", dir.display());
            return;
        }
        self.ask(Pending::UserFolder(dir));
    }

    /// The text of the notice asking to use `dir` as the user data folder.
    pub(super) fn user_folder_text(dir: &Path) -> String {
        if user_data::present(dir).is_empty() {
            format!("The user files are copied to {}; the current folder stays as it is.", dir.display())
        } else {
            format!("The user files already in {} are used; the current folder stays as it is.", dir.display())
        }
    }

    /// The user data folder is `dir` from now on, once confirmed: the
    /// user's files copied there when it holds none, the session loaded
    /// again from it.
    pub(super) fn change_user_folder_now(&mut self, dir: &Path) {
        if let Some(refusal) = self.user_folder_refusal() {
            self.message = refusal;
            return;
        }
        match self.move_to_folder(dir) {
            Ok(message) => self.reload(message),
            Err(e) => self.message = self.with_failures(format!("folder not changed: {e}")),
        }
    }

    /// The user's files written, copied to `dir` when it holds none, and
    /// `dir` noted as the user data folder, its lock held: what to say once
    /// the session is loaded again. One that another orDrumbox uses is refused.
    fn move_to_folder(&mut self, dir: &Path) -> Result<String, String> {
        self.write_pending()?;
        let instance = single_instance::claim_folder(dir)?;
        let copied = match self.user_folder().filter(|_| user_data::present(dir).is_empty()) {
            Some(current) => user_data::copy_files(&current, dir).map_err(|e| store::failed_at(dir, e))?,
            None => Vec::new(),
        };
        store::choose_dir(dir)?;
        let how = if copied.is_empty() { "its own files".to_owned() } else { format!("copied: {}", copied.join(", ")) };
        let notice = instance.notice.as_ref().map_or_else(String::new, |notice| format!("; {notice}"));
        self.program.hold_instance(instance);
        Ok(format!("user data folder: {} ({how}){notice}", dir.display()))
    }

    /// File > Open user data folder: in the Finder or the Explorer (made
    /// first if it is not there yet).
    pub(super) fn open_user_folder(&mut self) {
        let Some(dir) = self.user_folder() else {
            self.message = NO_USER_FOLDER.into();
            return;
        };
        match user_data::make(&dir) {
            Ok(()) => self.open_outside(dir),
            Err(e) => self.message = e,
        }
    }

    /// Help > Factory reset, once confirmed: the user's files moved to
    /// `backups/`, the session loaded again from the assets, as at first start.
    pub fn factory_reset(&mut self) {
        self.chrome.close_popups();
        let Some(dir) = self.user_folder() else {
            self.message = format!("factory reset: {NO_USER_FOLDER}");
            return;
        };
        if let Err(e) = Self::other_library_refusal().and_then(|()| self.write_pending()) {
            self.message = format!("factory reset not done: {e}");
            return;
        }
        match user_data::move_aside(&dir, &user_data::now_stamp(), "reset") {
            Ok(aside) => self.reload(match aside {
                None => "factory settings restored (no user files found)".into(),
                Some(aside) => format!(
                    "factory settings restored ({} moved to {}: File > Restore user data brings them back)",
                    aside.names.join(", "),
                    aside.folder.display()
                ),
            }),
            Err(e) => self.message = self.with_failures(format!("factory reset failed: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ordrumbox_test_support::scratch_dir;

    use super::*;
    use crate::command::Command;
    use crate::file_request::Export;
    use crate::overlay_key::OverlayKey;

    const MINE: &str = r#"{"patterns":[{"name":"mine","tracks":[{"name":"KICK","notes":[{}]}]}]}"#;

    fn session() -> Session {
        let mut s = Session::for_tests(Library::parse(MINE).unwrap().0);
        s.assets_dir = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
        s
    }

    fn first_pattern(s: &Session) -> Option<&str> {
        s.editor.library().patterns.first().and_then(|p| p.name.as_deref())
    }

    #[test]
    fn the_library_goes_out_to_a_file_and_comes_back_in_one_undo_step() {
        let dir = scratch_dir("session-data-library");
        let mut s = session();
        // A preset of mine: it goes out with the library.
        let lead = ordrumbox_core::json::parse(r#"{"vco1":{"gain":0.5}}"#).unwrap();
        s.put_synths(&[("lead", Some(lead.clone()))], "New lead".into(), None);
        s.open_export(Export::Library);
        s.export_to(Export::Library, &FileTarget::Whole, &dir);
        let path = dir.join(LIBRARY_FILE_NAME);
        assert_eq!(fs::read_to_string(&path).unwrap(), s.library_text(), "{}", s.message);
        assert!(s.library_text().contains(r#""lead": {"#));

        // The demo in its place, after a yes; Undo brings mine back.
        s.run(Command::StarterLibrary);
        assert!(s.notice_confirm_open());
        // ENTER alone keeps: nothing ran, the library is mine.
        s.overlay_key(OverlayKey::Enter);
        assert!(!s.overlay_open());
        assert_eq!(first_pattern(&s), Some("mine"));
        // Asked again, the action is chosen with ← → and runs with ENTER.
        s.run(Command::StarterLibrary);
        assert!(s.notice_confirm_open());
        s.overlay_key(OverlayKey::Move(1));
        s.overlay_key(OverlayKey::Enter);
        assert!(s.message.starts_with("starter library loaded"), "{}", s.message);
        assert_ne!(first_pattern(&s), Some("mine"));
        assert_eq!(s.editor.history().next_undo(), Some("Load the starter library"));
        s.run(Command::Undo);
        assert_eq!(first_pattern(&s), Some("mine"));

        // The demo again, then the file exported: mine.
        s.load_starter_library_now();
        s.put_synths(&[("lead", Some(ordrumbox_core::json::parse("{}").unwrap()))], "Other lead".into(), None);
        s.picked(Purpose::ImportLibrary, &FileTarget::Whole, path.clone());
        assert!(s.notice_confirm_open());
        s.overlay_key(OverlayKey::Move(1));
        s.overlay_key(OverlayKey::Enter);
        assert_eq!(first_pattern(&s), Some("mine"), "{}", s.message);
        assert_eq!(s.editor.history().next_undo(), Some("Import library"));
        // Its preset comes back with it, in the place of the one of that name.
        assert!(s.message.ends_with(", 1 synth preset"), "{}", s.message);
        assert_eq!(s.synths.presets().get("lead"), Some(&lead));
        // Undone with the library.
        s.undo();
        assert_eq!(s.synths.presets().get("lead").map(ordrumbox_core::json::Value::to_json).as_deref(), Some("{}"));
        s.redo();

        // What had to be repaired is said with its place.
        fs::write(&path, r#"{"patterns":[{"name":"mine","beatCount":"x"}]}"#).unwrap();
        s.import_library_now(&path);
        assert!(s.message.contains(": 1 value repaired, first: patterns[0].beatCount: "), "{}", s.message);

        // A file that is not a library: said, the library kept.
        fs::write(&path, "{").unwrap();
        s.import_library_now(&path);
        assert!(s.message.starts_with("not imported: "), "{}", s.message);
        assert_eq!(first_pattern(&s), Some("mine"));
        // Another JSON file (a kit list, settings): not an empty library.
        for other in ["[]", r#"{"theme":"dark"}"#] {
            fs::write(&path, other).unwrap();
            s.import_library_now(&path);
            assert!(s.message.ends_with("not a library file"), "{}", s.message);
            assert_eq!(first_pattern(&s), Some("mine"));
        }
    }

    #[test]
    fn a_folder_without_user_files_is_not_offered_for_a_restore() {
        let dir = scratch_dir("session-data-restore-empty");
        let mut s = session();
        s.picked(Purpose::RestoreUserData, &FileTarget::Whole, dir.to_path_buf());
        assert!(!s.notice_confirm_open());
        assert!(s.message.starts_with("not restored: no orDrumbox user files"), "{}", s.message);
        fs::write(dir.join("kits.json"), "[]").unwrap();
        s.picked(Purpose::RestoreUserData, &FileTarget::Whole, dir.to_path_buf());
        assert!(s.notice_confirm_open());
    }

    #[test]
    fn the_folder_asked_for_says_whether_its_files_are_used() {
        let dir = scratch_dir("session-data-ask");
        assert!(Session::user_folder_text(&dir).starts_with("The user files are copied to"));
        fs::write(dir.join("library.json"), MINE).unwrap();
        assert!(Session::user_folder_text(&dir).starts_with("The user files already in"));
    }
}
