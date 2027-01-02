//! What a panic leaves behind it: `crash.txt`, in the user data folder,
//! written as the program goes down, since the Windows release build has no
//! console to tell it on. The next start tells of it, once
//! ([`take`]). It stays on this computer: nothing sends it.

use std::backtrace::Backtrace;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::{fs, io, thread};

use crate::{store, user_data};

/// The reports of the run that panicked, not told yet.
const FILE_NAME: &str = "crash.txt";
/// The reports told last, kept for the user to read or send.
const TOLD_FILE_NAME: &str = "last-crash.txt";
/// The reports a run keeps: the first ones say what went wrong, and a
/// thread that panics again and again must not fill the disk.
const MAX_REPORTS: usize = 8;

/// The reports of this run, in the order they came.
#[derive(Debug, Default)]
struct Reports {
    text: String,
    count: usize,
}

impl Reports {
    /// Add `report`: the text to write, or `None` when the run has enough of them.
    fn add(&mut self, report: &str) -> Option<&str> {
        if self.count == MAX_REPORTS {
            return None;
        }
        self.count += 1;
        self.text.push_str(report);
        Some(&self.text)
    }
}

/// Where the panics of this run are written, found ahead of them: a program
/// going down looks nothing up.
#[derive(Debug, Clone)]
pub struct CrashLog(Arc<Mutex<Option<PathBuf>>>);

impl CrashLog {
    /// Write to the user data folder as it is now: the next start looks there.
    pub fn follow_user_folder(&self) {
        let path = file();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = path;
    }

    fn path(&self) -> Option<PathBuf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// From now on, write each panic of any thread to `crash.txt`, after what
/// the standard library says of it on stderr. The hook allocates and writes
/// a file even on the audio thread, whose sound is lost by then. The session
/// keeps what this returns, to follow a change of folder. `build` names the
/// program in the reports.
pub fn install(build: &'static str) -> CrashLog {
    let crash_log = CrashLog(Arc::new(Mutex::new(file())));
    let hook_log = crash_log.clone();
    let reports = Mutex::new(Reports::default());
    let on_stderr = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        on_stderr(panic);
        let mut reports = reports.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(text) = reports.add(&report(build, panic)) {
            tell_unwritten(write(hook_log.path().as_deref(), text));
        }
    }));
    crash_log
}

/// `crash.txt` in the user data folder; in the default one when the folder
/// chosen in the app is not there.
fn file() -> Option<PathBuf> {
    Some(store::user_dir().or_else(store::default_dir)?.join(FILE_NAME))
}

fn write(path: Option<&Path>, text: &str) -> Result<(), String> {
    let path = path.ok_or("no user data folder")?;
    store::write_atomic(path, text).map_err(|e| store::failed_at(path, e))
}

#[expect(clippy::print_stderr, reason = "the program is going down: there is nowhere else left to tell it")]
fn tell_unwritten(written: Result<(), String>) {
    if let Err(e) = written {
        eprintln!("crash report not written: {e}");
    }
}

/// What a report says of `panic`: the build, the system, when, where and why.
fn report(build: &str, panic: &PanicHookInfo<'_>) -> String {
    let place = panic.location().map_or_else(|| "an unknown place".to_owned(), ToString::to_string);
    format!(
        "orDrumbox {build} on {} {}, {} UTC\nthread '{}' panicked at {place}:\n{}\n\n{}\n\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        user_data::now_stamp(),
        thread::current().name().unwrap_or("unnamed"),
        panic.payload_as_str().unwrap_or("(no message)"),
        Backtrace::force_capture(),
    )
}

/// The reports an earlier run left, now set aside as told: the file they are
/// in, or `None` when there are none.
pub fn take() -> Result<Option<PathBuf>, String> {
    file().map_or(Ok(None), |path| set_aside(&path))
}

fn set_aside(path: &Path) -> Result<Option<PathBuf>, String> {
    let told = path.with_file_name(TOLD_FILE_NAME);
    match fs::rename(path, &told) {
        Ok(()) => Ok(Some(told)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(store::failed_at(path, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_keeps_its_first_reports_only() {
        let mut reports = Reports::default();
        for i in 0..MAX_REPORTS {
            assert!(reports.add(&format!("report {i}\n")).is_some());
        }
        assert!(reports.add("one too many").is_none());
        assert!(reports.text.starts_with("report 0\n") && !reports.text.contains("too many"));
    }
}
