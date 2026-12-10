//! The keys: shortcuts, shift hints and the view commands.

use crate::menu::Command;
use crate::session::PerformControl;
use crate::ui_input::{Key, MACOS, Modifiers};
use ordrumbox_core::{Stutter, Trigger};

/// The letters that run their command only with Shift, what they run, and
/// what they say pressed alone. What changes every track wants Shift: a slip
/// off the play keys (Q-P, 1-9) does nothing. No letter that some layout puts
/// on the play keys (A and Z on AZERTY).
const SHIFT_LETTERS: [(char, Command, &str); 8] = [
    ('B', Command::GeneratePattern, "Shift+B: the pattern again in its style"),
    ('C', Command::NextColorScheme, "Shift+C: the next colour scheme"),
    ('D', Command::GenerateDrums, "Shift+D: new drum lines in the style"),
    ('G', Command::SelectRandomDrumkit, "Shift+G: a random kit"),
    ('H', Command::ConvertToSynth, "Shift+H: every track on a synth sound"),
    ('J', Command::AutoAssignAll, "Shift+J: every track back on Auto sample"),
    ('K', Command::RandomSamples, "Shift+K: a random sample on every track"),
    ('X', Command::RandomTrack, "Shift+X: random notes on the track"),
];

/// The entry of [`SHIFT_LETTERS`] of `code`, when it is one of them.
fn shift_letter(code: Key) -> Option<&'static (char, Command, &'static str)> {
    let letter = code.letter()?;
    SHIFT_LETTERS.iter().find(|(l, ..)| *l == letter)
}

/// What a letter that runs its command only with Shift says when pressed without it.
pub(super) fn shift_hint(code: Key) -> Option<&'static str> {
    shift_letter(code).map(|&(.., hint)| hint)
}

/// The command a key runs with `modifiers` held, when the menus list it
/// (`view::HELP`); Ctrl and Cmd alike.
pub(super) fn shortcut(code: Key, modifiers: Modifiers) -> Option<Command> {
    if modifiers.command() { control_shortcut(code, modifiers.shift) } else { plain_shortcut(code, modifiers.shift) }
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
        Key::Letter('N') => C::NewPattern,
        Key::Letter('D') => C::DuplicatePattern,
        Key::Letter('T') if shift => C::ToggleToasts,
        Key::Letter('T') => C::AddTrack,
        Key::Backspace | Key::Delete => C::RemoveTrack,
        Key::Letter('G') => C::NextGrid,
        // The zoom of everywhere else, the keypad's keys included; the
        // pattern length has no key (the menus and the header).
        Key::Minus | Key::NumpadSubtract => C::ZoomOut,
        Key::Equal | Key::NumpadAdd => C::ZoomIn,
        Key::Digit(0) => C::ZoomReset,
        // The views F1–F7 switch, on the keyboards whose F keys want Fn.
        Key::Digit(n @ 1..=7) => view_command(n),
        Key::Letter('B') if shift => C::NewGeneratedPattern,
        Key::Letter('Q') | Key::Letter('W') => C::Quit,
        _ => return None,
    })
}

/// The Perform control a function key holds with Shift: F1–F4 the
/// stutters, F5–F9 the triggers with a key (`session_perform_hold.rs`).
pub(super) fn perform_key(code: Key) -> Option<PerformControl> {
    let Key::F(n) = code else { return None };
    match n {
        1..=4 => Stutter::ALL.get(usize::from(n - 1)).copied().map(PerformControl::Stutter),
        5..=9 => Trigger::KEYED.get(usize::from(n - 5)).copied().map(PerformControl::Trigger),
        _ => None,
    }
}

/// The command a key alone (or with Shift) runs.
fn plain_shortcut(code: Key, shift: bool) -> Option<Command> {
    use Command as C;
    if shift && let Some(&(_, command, _)) = shift_letter(code) {
        return Some(command);
    }
    Some(match code {
        // Perform's triggers, as the menus show them; `key_input.rs` takes
        // them first, held (`perform_key`).
        Key::F(n @ 5..=9) if shift => C::Perform(Trigger::KEYED[usize::from(n - 5)]),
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

/// The command F(n) and Ctrl+n run: the panels, in their menu order.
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
