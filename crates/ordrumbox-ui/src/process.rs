//! The other programs orDrumbox runs (`curl`, the system's dialogs and
//! file opener), started without a console window.

use std::ffi::OsStr;
use std::process::Command;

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

/// Open `target` with the system: a web page in the default browser, a
/// folder in the Finder or the Explorer.
pub(crate) fn open_with_system(target: impl AsRef<OsStr>) -> Result<(), String> {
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
