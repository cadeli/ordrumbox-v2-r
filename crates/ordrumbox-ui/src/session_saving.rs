//! Where the session's files go and when they are written: the library (and
//! the synth presets saved with it) a moment after each edit, kit knobs and
//! the output panel (master, returns) once the edits have settled.

use ordrumbox_system::store;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::menu::LibraryState;
use ordrumbox_core::json;

/// The library is saved this long after the last edit.
const LIBRARY_DELAY: Duration = Duration::from_secs(1);
/// Kit knob edits reach the player and the disk this long after the last one.
const KITS_DELAY: Duration = Duration::from_millis(200);
/// Master changes reach `settings.json` this long after the last one.
const OUTPUT_DELAY: Duration = Duration::from_millis(500);
/// A write that failed is tried again this long after: a full disk or a
/// locked file is not asked at every frame.
const RETRY_DELAY: Duration = Duration::from_secs(10);

/// Changes written once they have settled: `delay` after the last one.
#[derive(Debug, Clone, Copy)]
pub(super) struct Settle {
    delay: Duration,
    /// When what waits is to be written; `None`: nothing waits.
    due_at: Option<Instant>,
}

impl Settle {
    const fn new(delay: Duration) -> Self {
        Self { delay, due_at: None }
    }

    /// A change now: the write waits `delay` more.
    pub(super) fn touch(&mut self) {
        self.due_at = Some(Instant::now() + self.delay);
    }

    /// The write failed: it waits to be tried again.
    pub(super) fn retry_later(&mut self) {
        self.due_at = Some(Instant::now() + RETRY_DELAY);
    }

    /// A change waits to be written.
    pub(super) fn is_pending(&self) -> bool {
        self.due_at.is_some()
    }

    /// Nothing waits any more (written another way, or given up).
    pub(super) fn clear(&mut self) {
        self.due_at = None;
    }

    /// `Ok` when the write is due, else when it will be (`None`: nothing waits).
    fn due(&self) -> Result<(), Option<Instant>> {
        let due = self.due_at.ok_or(None)?;
        if Instant::now() < due { Err(Some(due)) } else { Ok(()) }
    }

    /// [`Self::due`], and a write due is no longer pending.
    pub(super) fn ready(&mut self) -> Result<(), Option<Instant>> {
        self.due()?;
        self.due_at = None;
        Ok(())
    }

    /// When the write that waits is due, if one does.
    pub(super) fn due_at(&self) -> Option<Instant> {
        self.due_at
    }

    /// As if the delay had passed since the last change.
    pub(super) fn expire(&mut self) {
        self.due_at = self.due_at.map(|_| Instant::now());
    }
}

/// The session's files, and the changes waiting to be written to them.
#[derive(Debug)]
pub(super) struct Saving {
    /// Where the library is saved; `None`: not saved.
    pub(super) library_path: Option<PathBuf>,
    /// Editor revision the library file holds.
    saved_revision: u64,
    /// The library file exists: read at start, or written since.
    pub(super) is_on_disk: bool,
    /// The last library save failed.
    has_failed: bool,
    /// Library edits (synth presets included) since the last save.
    pub(super) library: Settle,
    /// Kit knob edits not yet applied to the bank and saved.
    pub(super) kits: Settle,
    /// Kits whose write to `kits.json` failed, to be tried again.
    pub(super) kits_file: Settle,
    /// Output panel changes (the master bus, the returns) not yet saved.
    pub(super) output: Settle,
    /// The settings file the colour scheme and the zoom are saved to (`None`: not saved).
    pub(super) settings_file: Option<PathBuf>,
    /// The settings file as read once at start, for every section to take
    /// its own; `None`: it could not be read, which the status says.
    pub(super) settings: Option<json::Object>,
    /// The program starts for the first time: there was no settings file
    /// yet (looked for before anything at start writes one).
    pub(super) is_first_start: bool,
    /// Where projects are saved (`songs/`); `None`: no user data folder.
    pub(super) projects_dir: Option<PathBuf>,
    /// The project file the library was opened from or saved to last: Save
    /// writes over it without asking. `None`: a library that came another way.
    pub(super) project_file: Option<PathBuf>,
    /// Where the MCP tools write their exports; `None`: no user data folder.
    pub(super) exports_dir: Option<PathBuf>,
    /// `projects_dir` held projects when last looked into (a menu opened, a
    /// project saved): the menus are drawn every frame, the folder is not read then.
    pub(super) has_saved_projects: bool,
    /// The writes of the library, kits, master and place that failed since
    /// [`Session::write_pending`](super::Session::write_pending) began, each
    /// once: at exit no message is read, and a reload's own takes its place.
    failures: Vec<String>,
    /// The session was loaded from the user data folder; `false` for a
    /// library held in memory, which touches no file of the user's.
    pub(super) has_user_files: bool,
}

impl Default for Saving {
    fn default() -> Self {
        Self {
            library_path: None,
            saved_revision: 0,
            is_on_disk: false,
            has_failed: false,
            library: Settle::new(LIBRARY_DELAY),
            kits: Settle::new(KITS_DELAY),
            kits_file: Settle::new(KITS_DELAY),
            output: Settle::new(OUTPUT_DELAY),
            settings_file: None,
            settings: Some(json::Object::new()),
            is_first_start: false,
            projects_dir: None,
            project_file: None,
            exports_dir: None,
            has_saved_projects: false,
            failures: Vec::new(),
            has_user_files: false,
        }
    }
}

impl Saving {
    /// `value` written under `key` of the settings file, when the session
    /// has one; the message of a failure names the setting, `what`.
    pub(super) fn save_setting(&self, what: &str, key: &str, value: json::Value) -> Result<(), String> {
        let Some(path) = &self.settings_file else { return Ok(()) };
        store::save_setting(path, key, value).map_err(|e| store::failed(&format!("{what} not saved"), path, e))
    }

    /// The library file read at start, `None`: not saved; whether it exists.
    pub(super) fn set_library_file(&mut self, path: Option<PathBuf>, is_on_disk: bool) {
        self.library_path = path;
        self.is_on_disk = is_on_disk;
    }

    /// Where projects and exports are saved, and whether the program starts for the first time.
    pub(super) fn set_start(
        &mut self,
        projects_dir: Option<PathBuf>,
        exports_dir: Option<PathBuf>,
        is_first_start: bool,
    ) {
        self.projects_dir = projects_dir;
        self.exports_dir = exports_dir;
        self.is_first_start = is_first_start;
    }

    /// Setting `key` of the settings file as read at start, if it has one.
    #[must_use]
    pub(super) fn setting(&self, key: &str) -> Option<json::Value> {
        self.settings.as_ref()?.get(key).cloned()
    }

    /// Every write waiting is due now (before the files are moved or copied).
    pub(super) fn expire_all(&mut self) {
        for settle in [&mut self.library, &mut self.kits, &mut self.kits_file, &mut self.output] {
            settle.expire();
        }
    }

    /// The library has a file, and editor revision `revision` is not in it.
    #[must_use]
    pub(super) fn is_library_unsaved(&self, revision: u64) -> bool {
        self.library_path.is_some() && revision != self.saved_revision
    }

    /// The library file now holds editor revision `revision`.
    pub(super) fn library_saved(&mut self, revision: u64) {
        self.saved_revision = revision;
        self.is_on_disk = true;
        self.has_failed = false;
        self.library.clear();
    }

    /// The last write of the library failed: tried again later.
    pub(super) fn library_failed(&mut self) {
        self.has_failed = true;
        self.library.retry_later();
    }

    /// Keep `message`, of a write that failed, once.
    pub(super) fn note_failure(&mut self, message: String) {
        if !self.failures.contains(&message) {
            self.failures.push(message);
        }
    }

    /// The writes that failed, no longer kept.
    pub(super) fn take_failures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.failures)
    }

    /// Edits up to editor revision `revision` that no file will ever hold:
    /// the user's library could not be read, or has no folder.
    #[must_use]
    pub(super) fn has_unsavable_edits(&self, revision: u64) -> bool {
        self.library_path.is_none() && revision != self.saved_revision
    }

    /// Where the library's edits stand at editor revision `revision`.
    #[must_use]
    pub(super) fn library_state(&self, revision: u64) -> LibraryState {
        if self.library_path.is_none() {
            LibraryState::NotSaved
        } else if self.has_failed {
            LibraryState::Failed
        } else if self.is_library_unsaved(revision) {
            LibraryState::Modified
        } else if self.is_on_disk {
            LibraryState::Saved
        } else {
            LibraryState::New
        }
    }

    /// `Ok` when the library, at editor revision `revision`, is due to be
    /// saved; else when it will be (`None`: nothing to save).
    pub(super) fn library_ready(&mut self, revision: u64) -> Result<(), Option<Instant>> {
        if !self.is_library_unsaved(revision) {
            self.library.clear();
            return Err(None);
        }
        // Still pending once due: a save clears it, a failed one puts it off.
        self.library.due()
    }
}
