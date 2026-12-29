//! The keys of the commands: one table, read by the menus, the tooltips and
//! the list of keys, and shown as the platform writes them.
// audit: allow(function size): the table of keys, one line a command.

use crate::command::Command;
use crate::ui_input::MACOS;
use ordrumbox_core::{Stutter, Trigger};
use std::borrow::Cow;

/// The F key Shift holds for the first stutter (Shift+F1 to Shift+F4).
pub const STUTTER_F: u8 = 1;
/// The F key Shift holds for the first keyed trigger (Shift+F5 to Shift+F9).
pub const TRIGGER_F: u8 = 5;

/// The command key as the sources write it.
const WRITTEN_KEY: &str = "Ctrl";

/// The keys of `command`, as the table writes them (Ctrl for the command
/// key), empty for none.
#[must_use]
pub fn written(command: Command) -> Cow<'static, str> {
    use Command as C;
    Cow::Borrowed(match command {
        C::Save => "Ctrl+S",
        C::LoadProject => "Ctrl+O",
        C::ExportPatternJson => "Ctrl+Shift+S",
        // Cmd+M is the Mac's "minimize the window": the export takes Shift there.
        C::ExportMidi if MACOS => "Ctrl+Shift+M",
        C::ExportMidi => "Ctrl+M",
        C::ExportWav => "Ctrl+E",
        C::ExportSongWav => "Ctrl+Shift+E",
        C::Quit => "Ctrl+Q, Ctrl+W",
        C::Undo => "Ctrl+Z",
        C::Redo if MACOS => "Ctrl+Shift+Z",
        C::Redo => "Ctrl+Y",
        C::CopyStep => "Ctrl+C",
        C::Cut => "Ctrl+X",
        C::CopyTrack => "Ctrl+Shift+C",
        C::Paste => "Ctrl+V",
        C::PasteTrack => "Ctrl+Shift+V",
        C::ClearStep => "Delete",
        C::ToggleAccent => "L",
        C::SelectAll => "Ctrl+A",
        C::Deselect => "Esc",
        C::Preferences => "Ctrl+,",
        C::TrackEditor => "F2, Ctrl+9",
        C::SongView => "F3, Ctrl+8",
        C::PianoRoll => "F4, Ctrl+3",
        C::Grid => "F5, Ctrl+1",
        C::SynthEditor => "F6, Ctrl+4",
        C::NoteEditor => "F7, Ctrl+Shift+N",
        C::Mixer => "F12, Ctrl+5",
        C::Orbit => "Ctrl+2",
        C::Stage => "Ctrl+6",
        C::Jam => "Ctrl+J",
        C::KitEditor => "Ctrl+K, Ctrl+7",
        C::ToggleToasts => "Ctrl+Shift+T",
        C::NextColorScheme => "Shift+C",
        C::ZoomIn => "Ctrl+=",
        C::ZoomOut => "Ctrl+-",
        C::ZoomReset => "Ctrl+0",
        C::Fullscreen => "F11",
        C::NewPattern => "Ctrl+N",
        C::DuplicatePattern => "Ctrl+D",
        C::PreviousPattern => "[",
        C::NextPattern => "]",
        C::SelectRandomPattern => "F",
        C::TempoDown => "-",
        C::TempoUp => "=",
        C::AddTrack => "Ctrl+T",
        C::RemoveTrack => "Ctrl+Backspace",
        C::NextGrid => "Ctrl+G",
        C::GeneratePattern => "Shift+B",
        C::NewGeneratedPattern => "Ctrl+Shift+B",
        C::GenerateDrums => "Shift+D",
        C::GenerateBass => "Shift+S",
        C::RandomTrack => "Shift+X",
        C::Perform(trigger) => return trigger_written(trigger),
        C::Stutter(stutter) => return stutter_written(stutter),
        C::PlayPattern => "Space",
        C::PlaySong => "Shift+Space",
        C::Rewind => "Home",
        C::ToggleLoop => "Ctrl+L",
        C::Record => "Ctrl+R",
        C::Metronome => "F9",
        C::TapTempo => "F8",
        C::Mute => "M, 1-9",
        C::Solo => "S, Shift+1-9",
        C::PreviewTrack => "Q-P",
        C::PreviousSong => "Shift+[",
        C::NextSong => "Shift+]",
        C::SearchMenus => "Ctrl+F",
        C::Shortcuts => "F1",
        C::PreviousKit => ",",
        C::NextKit => ".",
        C::SelectRandomKit => "Shift+G",
        C::ConvertToSynth => "Shift+H",
        C::AutoAssignAll => "Shift+J",
        C::RandomSamples => "Shift+K",
        _ => "",
    })
}

/// Shift and the F key of the `index`-th of a row of F keys from `first`.
fn shift_f(first: u8, index: Option<usize>) -> Cow<'static, str> {
    index.map_or(Cow::Borrowed(""), |i| format!("Shift+F{}", usize::from(first) + i).into())
}

/// The key of a trigger, as the table writes it: those of [`Trigger::KEYED`]
/// have one.
fn trigger_written(trigger: Trigger) -> Cow<'static, str> {
    shift_f(TRIGGER_F, Trigger::KEYED.iter().position(|&t| t == trigger))
}

/// The key of a stutter, as the table writes it.
#[must_use]
pub fn stutter_written(stutter: Stutter) -> Cow<'static, str> {
    shift_f(STUTTER_F, Stutter::ALL.iter().position(|&s| s == stutter))
}

/// The keys of `command` as the platform shows them (Cmd for Ctrl on
/// macOS), empty for none.
#[must_use]
pub fn shortcut(command: Command) -> Cow<'static, str> {
    shown(written(command))
}

/// `keys` (or a help text that names some), written as the table writes them, as the platform shows them:
/// Cmd in place of Ctrl on macOS.
#[must_use]
pub fn shown<'a>(keys: impl Into<Cow<'a, str>>) -> Cow<'a, str> {
    let keys = keys.into();
    if MACOS && keys.contains(WRITTEN_KEY) { keys.replace(WRITTEN_KEY, command_label()).into() } else { keys }
}

/// The keys of a context menu's lines (as the table writes them, empty for
/// none) as the window shows them: Cmd for Ctrl on macOS.
#[must_use]
pub fn shown_shortcuts(keys: &[&'static str]) -> Vec<String> {
    keys.iter().map(|&key| shown(key).into_owned()).collect()
}

/// What the panels say the Ctrl/Cmd key is: Cmd on macOS.
#[must_use]
pub const fn command_label() -> &'static str {
    if MACOS { "Cmd" } else { "Ctrl" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyed_triggers_and_the_stutters_take_their_f_keys_in_order() {
        assert_eq!(written(Command::Perform(Trigger::Fill)), "Shift+F5");
        assert_eq!(written(Command::Perform(Trigger::Swap)), "Shift+F9");
        assert_eq!(written(Command::Perform(Trigger::Octave)), "");
        assert_eq!(stutter_written(Stutter::Beat), "Shift+F1");
        assert_eq!(stutter_written(Stutter::Eighth), "Shift+F4");
    }

    #[test]
    fn every_ctrl_of_a_line_is_shown_as_the_platform_writes_it() {
        let shown = shown("Ctrl+Q, Ctrl+W");
        if MACOS {
            assert_eq!(shown, "Cmd+Q, Cmd+W");
        } else {
            assert_eq!(shown, "Ctrl+Q, Ctrl+W");
        }
    }
}
