//! The UI's wake-up call, handed to the threads that send it something
//! (the update check, the MCP link, the file dialogs, MIDI).

use std::sync::Arc;

/// Called from another thread (the update check, the MCP link, a file
/// dialog, MIDI) once it has sent something, to wake the UI.
#[derive(Clone)]
pub struct Waker(Arc<dyn Fn() + Send + Sync>);

impl Waker {
    /// A waker that runs `wake`, the window's way to be woken.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }

    /// Wakes the UI, from any thread.
    pub fn wake(&self) {
        (self.0)();
    }
}

impl std::fmt::Debug for Waker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Waker")
    }
}
