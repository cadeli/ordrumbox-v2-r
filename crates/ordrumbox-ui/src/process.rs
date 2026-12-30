//! The other programs orDrumbox runs (`curl`, the system's dialogs and
//! file opener), started without a console window.

use std::ffi::{OsStr, OsString};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::Waker;
use crate::background::run_in_background;

/// `program` with `args`, without a console window flashing up on Windows
/// (the release build has none of its own).
pub(crate) fn command(program: &str, args: &[impl AsRef<OsStr>]) -> Command {
    let mut command = Command::new(program);
    command.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Something being opened by another program, on a thread of its own: some
/// systems' opener returns only when the program it started is left.
#[derive(Debug)]
pub(crate) struct Opening(Receiver<Result<(), String>>);

impl Opening {
    /// Open `target` ([`open_with_system`]); `waker` is called once it is known how that went.
    /// Why it cannot, when there is no thread for it.
    pub(crate) fn start(target: OsString, waker: Option<Waker>) -> Result<Self, String> {
        let (sender, receiver) = mpsc::channel();
        run_in_background("opener", move || {
            // Unsent means the session is gone: no one left to tell.
            if sender.send(open_with_system(target)).is_ok()
                && let Some(waker) = waker
            {
                waker.wake();
            }
        })?;
        Ok(Self(receiver))
    }

    /// How it went, once known.
    pub(crate) fn poll(&self) -> Option<Result<(), String>> {
        match self.0.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the system's opener stopped".to_owned())),
        }
    }
}

/// Open `target` with the system: a web page in the default browser, a
/// folder in the Finder or the Explorer. Waits for the system's opener.
fn open_with_system(target: impl AsRef<OsStr>) -> Result<(), String> {
    let target = target.as_ref();
    let mut command = if cfg!(windows) {
        let mut command = command("rundll32", &["url.dll,FileProtocolHandler"]);
        command.arg(target);
        command
    } else if cfg!(target_os = "macos") {
        command("open", &[target])
    } else {
        command("xdg-open", &[target])
    };
    let shown = target.display();
    let status = command.status().map_err(|e| format!("cannot open {shown}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("cannot open {shown}: {status}")) }
}
