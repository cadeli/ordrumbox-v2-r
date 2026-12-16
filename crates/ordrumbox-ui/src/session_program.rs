//! What the session asks of the program that runs it: quit, open the MIDI
//! input chosen, change the window's mode, show a file dialog.

use crate::file_request::FileRequest;

/// What the session asks of the program that runs it, which has the window
/// and the MIDI input.
#[derive(Debug, Default)]
pub(super) struct Program {
    /// File > Quit was chosen.
    pub(super) quit: bool,
    /// The MIDI input chosen changed and the program has not opened it yet.
    pub(super) midi_changed: bool,
    /// The window is full screen.
    pub(super) fullscreen: bool,
    /// A change of the window's mode the program has not applied yet.
    pub(super) fullscreen_request: Option<bool>,
    /// The program shows the system's file dialogs: no picker is drawn.
    pub(super) native_files: bool,
    /// A file dialog the program has not shown yet.
    pub(super) file_request: Option<FileRequest>,
}
