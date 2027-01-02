//! Work done on a thread of its own, not to hold the UI thread.

use std::thread;

/// Run `work` on a new thread called `name`; why not, when the system gives none.
pub(crate) fn run_in_background(name: &str, work: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let thread = thread::Builder::new().name(name.to_owned()).spawn(work);
    thread.map(drop).map_err(|e| format!("no thread for {name}: {e}"))
}
