//! The other programs orDrumbox runs (`curl`, the system's dialogs and
//! file opener), started without a console window.

use std::process::Command;

/// `program` with `args`, without a console window flashing up on Windows
/// (the release build has none of its own).
pub(crate) fn command(program: &str, args: &[&str]) -> Command {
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
