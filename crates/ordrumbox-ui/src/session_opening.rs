//! What the system opens for the session: the manual and the download page in
//! the browser, the user data folder in the Finder or the Explorer. The
//! window never waits for it; only a failure is told.

use std::ffi::OsString;

use super::Session;
use ordrumbox_system::process::Opening;

impl Session {
    /// Have the system open `target`, and say so.
    pub(super) fn open_outside(&mut self, target: impl Into<OsString>) {
        let target = target.into();
        self.message = format!("opening {}", target.display());
        match Opening::start(target, self.updates.waker().cloned()) {
            Ok(opening) => self.program.openings.push(opening),
            Err(e) => self.message = format!("not opened: {e}"),
        }
    }

    /// Tell what the system could not open since the last call; whether there was something.
    pub(crate) fn poll_openings(&mut self) -> bool {
        let mut failures = Vec::new();
        self.program.openings.retain(|opening| match opening.poll() {
            None => true,
            Some(outcome) => {
                failures.extend(outcome.err());
                false
            }
        });
        if !failures.is_empty() {
            self.message = failures.join("; ");
        }
        !failures.is_empty()
    }
}
