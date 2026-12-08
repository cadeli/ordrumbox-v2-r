//! The UI's wake-up call, handed to the threads that send it something
//! (the update check, the MCP link, the file dialogs, MIDI).

use std::sync::Arc;

/// Called from another thread (the update check, the MCP link) once it has
/// sent something, to wake the UI.
#[derive(Clone)]
pub struct Waker(Arc<dyn Fn() + Send + Sync>);

impl Waker {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }

    pub fn wake(&self) {
        (self.0)();
    }
}

impl std::fmt::Debug for Waker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Waker")
    }
}
