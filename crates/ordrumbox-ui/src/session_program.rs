//! What the session asks of the program that runs it: quit, open the MIDI
//! input chosen, change the window's mode, show a file dialog. And what the
//! program gave it for as long as it runs: the user data folder's lock, and
//! the crash log. All of it outlives a reload of the session.

use std::fs::File;

use super::Session;
use crate::file_request::FileRequest;
use ordrumbox_system::crash_log::CrashLog;
use ordrumbox_system::process::Opening;
use ordrumbox_system::single_instance::Entry;

/// What the session asks of the program that runs it, which has the window
/// and the MIDI input.
#[derive(Debug, Default)]
pub(super) struct Program {
    /// File > Quit was chosen.
    pub(super) quit: bool,
    /// The MIDI ports chosen may have changed and the program has not opened them yet.
    pub(super) midi_changed: bool,
    /// The window is full screen.
    pub(super) fullscreen: bool,
    /// A change of the window's mode the program has not applied yet.
    pub(super) fullscreen_request: Option<bool>,
    /// The program shows the system's file dialogs: no picker is drawn.
    pub(super) native_files: bool,
    /// A file dialog the program has not shown yet.
    pub(super) file_request: Option<FileRequest>,
    /// What the system is opening, a failure not told yet.
    pub(super) openings: Vec<Opening>,
    /// The lock of the user data folder in use, held until the session ends;
    /// `None`: another window has it, or it could not be taken.
    instance: Option<File>,
    /// Where a crash is reported (`None`: tests and tools, which install none).
    crash_log: Option<CrashLog>,
}

impl Program {
    /// Hold the lock of `entry`, the user data folder's, in the place of the one held.
    pub(super) fn hold_instance(&mut self, entry: Entry) {
        self.instance = entry.lock;
    }

    /// The user data folder may be another one: crashes are reported there.
    pub(super) fn follow_user_folder(&self) {
        if let Some(crash_log) = &self.crash_log {
            crash_log.follow_user_folder();
        }
    }
}

impl Session {
    /// Hold the lock the program took at start for as long as the user data
    /// folder is this one, and say what `entry` could not check.
    pub fn hold_instance(&mut self, entry: Entry) {
        if let Some(notice) = &entry.notice {
            self.say(notice);
        }
        self.program.hold_instance(entry);
    }

    /// Keep `crash_log` writing to the user data folder in use when it changes.
    pub fn keep_crash_log(&mut self, crash_log: CrashLog) {
        self.program.crash_log = Some(crash_log);
    }
}
