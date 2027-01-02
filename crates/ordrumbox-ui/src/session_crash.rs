//! The start after a crash: where its report is (`crash_log.rs`).

use super::Session;
use ordrumbox_system::crash_log;

impl Session {
    /// At start of the program: tell, once, of the crash report an earlier run left.
    pub fn note_crash(&mut self) {
        let line = match crash_log::take() {
            Ok(None) => return,
            Ok(Some(path)) => format!("orDrumbox crashed last time: the report is in {}", path.display()),
            Err(e) => format!("orDrumbox crashed last time; its report could not be set aside: {e}"),
        };
        self.status.push(line);
        // Short, for the toast: the status line has the whole path.
        self.say_also("orDrumbox crashed last time: see the line below");
    }
}
