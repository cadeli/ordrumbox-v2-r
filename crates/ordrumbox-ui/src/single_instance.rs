//! One window per user data folder: a lock file held while the app runs, and
//! the question asked (in the program's dialog) when another orDrumbox
//! already holds it. Two windows would write the same library, and the
//! second would take over the MCP link. The session holds the lock, and takes
//! the new folder's when the user changes it. `ordrumbox --mcp` never comes here.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

use crate::store;

/// The lock file, in the user data folder.
const FILE_NAME: &str = "ordrumbox.lock";

/// What a second start asks, in a dialog of the system.
const QUESTION: &str = "Another orDrumbox is already running.\n\n\
    Two windows editing the same library can overwrite each other's work.\n\n\
    Continue anyway?";

/// What the app does after the check.
#[derive(Debug)]
pub struct Entry {
    /// The held lock: dropping it (the app quitting, or crashing) frees it.
    /// None when the app goes on without one.
    pub lock: Option<File>,
    /// What could not be checked or asked, for the status line.
    pub notice: Option<String>,
}

/// Take the lock, or ask the user what to do when another window holds it:
/// `ask` puts a yes/no question in a dialog of the system (the program's),
/// true to go on. None: the user chose to quit.
#[must_use]
pub fn enter(ask: impl FnOnce(&str) -> Result<bool, String>) -> Option<Entry> {
    let Some(dir) = store::user_dir() else {
        return Some(Entry {
            lock: None,
            notice: Some("No user data folder: not checked for another orDrumbox".into()),
        });
    };
    match claim(&dir.join(FILE_NAME)) {
        Ok(Some(lock)) => Some(Entry { lock: Some(lock), notice: None }),
        Ok(None) => match ask(QUESTION) {
            Ok(true) => Some(Entry { lock: None, notice: Some("Another orDrumbox is running too".into()) }),
            Ok(false) => None,
            Err(e) => Some(Entry { lock: None, notice: Some(format!("Another orDrumbox is running; not asked: {e}")) }),
        },
        Err(e) => Some(Entry { lock: None, notice: Some(format!("Not checked for another orDrumbox: {e}")) }),
    }
}

/// Take the lock of user data folder `dir`, which the user chose in the app.
/// Another window holding it is an error: nothing is asked, that window's
/// work is there. A lock that cannot be taken at all is a notice, as at start.
pub fn claim_folder(dir: &Path) -> Result<Entry, String> {
    match claim(&dir.join(FILE_NAME)) {
        Ok(Some(lock)) => Ok(Entry { lock: Some(lock), notice: None }),
        Ok(None) => Err(format!("another orDrumbox uses {}", dir.display())),
        Err(e) => Ok(Entry { lock: None, notice: Some(format!("not checked for another orDrumbox: {e}")) }),
    }
}

/// Lock `path`, creating it and its folder: None when another holder has it.
fn claim(path: &Path) -> io::Result<Option<File>> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let file = OpenOptions::new().create(true).truncate(false).write(true).open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_claim_waits_for_the_first_to_end() {
        let dir = ordrumbox_test_support::scratch_dir("lock");
        let path = dir.join(FILE_NAME);
        let first = claim(&path).unwrap();
        assert!(first.is_some());
        assert!(claim(&path).unwrap().is_none(), "held: the second finds it taken");
        drop(first);
        assert!(claim(&path).unwrap().is_some(), "freed by the drop");
    }
}
