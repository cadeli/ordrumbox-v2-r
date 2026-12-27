//! The keys: shortcuts, shift hints and the view commands.

use crate::command::Command;
use crate::jam_view::{PAD_COLUMNS, PADS};
use crate::menu::{STUTTER_F, TRIGGER_F, written};
use crate::panel::ViewButton;
use crate::session::PerformControl;
use crate::ui_input::{Key, MACOS, Modifiers};
use ordrumbox_core::{Stutter, Trigger};

/// The commands of a letter that run only with Shift (their key in the
/// table of shortcuts), and what they say pressed alone. What changes every
/// track wants Shift: a slip off the play keys (Q-P, 1-9) does nothing. No
/// letter that some layout puts on the play keys (A and Z on AZERTY).
const SHIFT_LETTERS: [(Command, &str); 8] = [
    (Command::GeneratePattern, "the pattern again in its style"),
    (Command::NextColorScheme, "the next colour scheme"),
    (Command::GenerateDrums, "new drum lines in the style"),
    (Command::SelectRandomKit, "a random kit"),
    (Command::ConvertToSynth, "every track on a synth sound"),
    (Command::AutoAssignAll, "every track back on Auto sample"),
    (Command::RandomSamples, "a random sample on every track"),
    (Command::RandomTrack, "random notes on the track"),
];

/// The entry of [`SHIFT_LETTERS`] of `code`, when it is one of them.
fn shift_letter(code: Key) -> Option<&'static (Command, &'static str)> {
    let letter = code.letter()?;
    let mut keys = [0; 4];
    let letter = letter.encode_utf8(&mut keys);
    SHIFT_LETTERS.iter().find(|(command, _)| written(*command).strip_prefix("Shift+") == Some(letter))
}

/// What a letter that runs its command only with Shift says when pressed without it.
pub(super) fn shift_hint(code: Key) -> Option<String> {
    shift_letter(code).map(|&(command, hint)| format!("{}: {hint}", written(command)))
}

/// The command a key runs with `modifiers` held, when the menus list it
/// (`view::HELP`); Ctrl and Cmd alike. Alt with a key that opens no menu runs nothing.
pub(super) fn shortcut(code: Key, modifiers: Modifiers) -> Option<Command> {
    if modifiers.command() {
        control_shortcut(code, modifiers.shift)
    } else if modifiers.alt {
        None
    } else {
        plain_shortcut(code, modifiers.shift)
    }
}

/// Whether `command` goes one step along something (the undo steps, the
/// zoom, the patterns, the songs, the kits): its key held goes on. Any other
/// runs once: a switch would end at random, a pattern be added at each repeat.
pub(super) const fn is_step(command: Command) -> bool {
    use Command as C;
    matches!(
        command,
        C::Undo
            | C::Redo
            | C::ZoomIn
            | C::ZoomOut
            | C::PreviousPattern
            | C::NextPattern
            | C::PreviousSong
            | C::NextSong
            | C::PreviousKit
            | C::NextKit
    )
}

/// The command Ctrl (Cmd on macOS) plus a key runs.
fn control_shortcut(code: Key, shift: bool) -> Option<Command> {
    use Command as C;
    Some(match code {
        Key::Letter('Z') if shift => C::Redo,
        Key::Letter('Z') => C::Undo,
        Key::Letter('Y') => C::Redo,
        Key::Letter('C') if shift => C::CopyTrack,
        Key::Letter('C') => C::CopyStep,
        Key::Letter('X') => C::Cut,
        Key::Letter('R') => C::Record,
        Key::Comma => C::Preferences,
        Key::Letter('A') => C::SelectAll,
        Key::Letter('V') if shift => C::PasteTrack,
        Key::Letter('V') => C::Paste,
        Key::Letter('S') if shift => C::ExportPatternJson,
        Key::Letter('S') => C::Save,
        Key::Letter('O') => C::LoadProject,
        Key::Letter('E') if shift => C::ExportSongWav,
        Key::Letter('E') => C::ExportWav,
        // Cmd+M is the Mac's "minimize the window": the export takes Shift there.
        Key::Letter('M') if shift || !MACOS => C::ExportMidi,
        Key::Letter('K') => C::KitEditor,
        Key::Letter('L') => C::ToggleLoop,
        Key::Letter('N') if shift => C::NoteEditor,
        Key::Letter('N') => C::NewPattern,
        Key::Letter('D') => C::DuplicatePattern,
        Key::Letter('T') if shift => C::ToggleToasts,
        Key::Letter('T') => C::AddTrack,
        Key::Backspace | Key::Delete => C::RemoveTrack,
        Key::Letter('G') => C::NextGrid,
        Key::Letter('F') => C::SearchMenus,
        // The zoom of everywhere else, the keypad's keys included; the
        // pattern length has no key (the menus and the header).
        Key::Minus | Key::NumpadSubtract => C::ZoomOut,
        Key::Equal | Key::NumpadAdd => C::ZoomIn,
        Key::Digit(0) => C::ZoomReset,
        // The views in the order of the header's buttons, then the track editor.
        Key::Digit(n @ 1..=8) => ViewButton::ALL[usize::from(n) - 1].command(),
        Key::Digit(9) => C::TrackEditor,
        Key::Letter('J') => C::Jam,
        Key::Letter('B') if shift => C::NewGeneratedPattern,
        Key::Letter('Q') | Key::Letter('W') => C::Quit,
        _ => return None,
    })
}

/// The Perform control a function key holds with Shift: from
/// [`STUTTER_F`] the stutters, from [`TRIGGER_F`] the triggers with a key
/// (`session_perform_hold.rs`).
pub(super) fn perform_key(code: Key) -> Option<PerformControl> {
    let Key::F(n) = code else { return None };
    let index = |first: u8| n.checked_sub(first).map(usize::from);
    let stutter = index(STUTTER_F).and_then(|i| Stutter::ALL.get(i)).copied().map(PerformControl::Stutter);
    stutter.or_else(|| index(TRIGGER_F).and_then(|i| Trigger::KEYED.get(i)).copied().map(PerformControl::Trigger))
}

/// The pad of JAM a key holds: 1 to 7 and Q to Y the triggers', U to P the
/// stutters', by their place on the keyboard as the pads are on the screen.
pub(super) fn jam_pad_key(code: Key) -> Option<PerformControl> {
    const SECOND_ROW: &str = "QWERTYUIOP";
    let place = match code {
        Key::Digit(n) if (1..=PAD_COLUMNS).contains(&usize::from(n)) => usize::from(n) - 1,
        Key::Letter(c) => PAD_COLUMNS + SECOND_ROW.find(c)?,
        _ => return None,
    };
    let trigger = PADS.get(place).copied().map(PerformControl::Trigger);
    trigger.or_else(|| Stutter::ALL.get(place - PADS.len()).copied().map(PerformControl::Stutter))
}

/// The command a key alone (or with Shift) runs.
fn plain_shortcut(code: Key, shift: bool) -> Option<Command> {
    use Command as C;
    // With Shift, the F keys of Perform are held, read before (`perform_key`).
    if shift && perform_key(code).is_some() {
        return None;
    }
    if shift && let Some(&(command, _)) = shift_letter(code) {
        return Some(command);
    }
    Some(match code {
        Key::F(n @ 1..=7) => view_command(n),
        Key::F(8) => C::TapTempo,
        Key::F(11) => C::Fullscreen,
        Key::F(12) => C::Mixer,
        Key::F(9) => C::Metronome,
        Key::BracketLeft if shift => C::PreviousSong,
        Key::BracketRight if shift => C::NextSong,
        Key::BracketLeft | Key::PageUp => C::PreviousPattern,
        Key::BracketRight | Key::PageDown => C::NextPattern,
        Key::Comma => C::PreviousKit,
        Key::Period => C::NextKit,
        Key::Letter('F') => C::SelectRandomPattern,
        Key::Letter('S') if shift => C::GenerateBass,
        // Solo and mute of the track under the cursor, as every DAW spells them.
        Key::Letter('S') => C::Solo,
        Key::Letter('M') => C::Mute,
        Key::Letter('L') => C::ToggleAccent,
        _ => return None,
    })
}

/// Whether `title` is the menu `c` opens with Alt: its first letter, or
/// Play (whose P is the Pattern's) by its Y.
pub(super) fn menu_letter(title: &str, c: char) -> bool {
    let lower = c.to_ascii_lowercase();
    title.to_lowercase().starts_with(lower) || (lower == 'y' && title == "Play")
}

/// The command F(n) runs, for the views and panels on F1 to F7.
pub(super) fn view_command(n: u8) -> Command {
    match n {
        2 => Command::TrackEditor,
        3 => Command::SongView,
        4 => Command::PianoRoll,
        5 => Command::Grid,
        6 => Command::SynthEditor,
        7 => Command::NoteEditor,
        _ => Command::Shortcuts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alt_runs_no_plain_shortcut_and_shift_f5_is_only_held() {
        let alt = Modifiers::ALT;
        assert_eq!(shortcut(Key::Letter('M'), Modifiers::default()), Some(Command::Mute));
        assert_eq!(shortcut(Key::Letter('M'), alt), None);
        let shift = Modifiers::SHIFT;
        assert_eq!(shortcut(Key::F(5), shift), None);
        assert_eq!(shortcut(Key::F(5), Modifiers { shift: true, ..alt }), None);
        assert_eq!(perform_key(Key::F(5)), Some(PerformControl::Trigger(Trigger::Fill)));
        assert_eq!(perform_key(Key::F(4)), Some(PerformControl::Stutter(Stutter::Eighth)));
        assert_eq!(perform_key(Key::F(10)), None);
    }

    #[test]
    fn a_shift_letter_says_the_key_of_the_menus() {
        assert_eq!(shift_hint(Key::Letter('B')).as_deref(), Some("Shift+B: the pattern again in its style"));
        assert_eq!(shift_hint(Key::Letter('Q')), None);
    }
}
