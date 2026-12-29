//! Help > Keyboard shortcuts: every key, by panel. A line that names
//! commands of the menus takes their keys from the table of shortcuts; the
//! others write keys the views read themselves, spelled as the menus spell
//! them (Esc, Enter, Up/Down, Left/Right).
// audit: allow(function size): the list of keys, one line a key.

use crate::command::Command;
use crate::menu;
use std::borrow::Cow;

/// The width of the keys' column.
const KEYS_WIDTH: usize = 26;

/// The keys of a line.
#[derive(Debug, Clone, Copy)]
enum Keys {
    /// Keys written here: those the views read, mouse gestures, ranges.
    Written(&'static str),
    /// The keys of these commands, from the table of shortcuts.
    Of(&'static [Command]),
}

/// A line of the list.
#[derive(Debug, Clone, Copy)]
enum Line {
    /// A panel's heading, followed by the keys of the command that opens it, if any.
    Heading(&'static str, Option<Command>),
    /// Keys, then what they do.
    Keys(Keys, &'static str),
}

use Command as C;
use Keys::{Of, Written};
use Line::{Heading, Keys as K};

/// Every key, for Help > Keyboard shortcuts.
const LINES: &[Line] = &[
    Heading("MENUS", None),
    K(Written("Alt"), "open the menus: Arrows move, Enter runs, Esc closes"),
    K(Of(&[C::SearchMenus]), "search the menus: type a few letters of a command, Enter runs it"),
    K(Written("F1"), "this list"),
    K(Written("Ctrl+1-8"), "the views, as the header's buttons: grid, Orbit, roll, synth, mixer, stage, kit, song"),
    K(Written("F5 F4 F6 F12 F3"), "grid, piano roll, synth, mixer, song        Ctrl+K  the kit editor"),
    K(Of(&[C::TrackEditor]), "the track editor, shown or folded"),
    K(Of(&[C::NoteEditor]), "the note editor, shown or folded"),
    Heading("GRID", Some(C::Grid)),
    K(Written("Arrows"), "move the cursor"),
    K(Written("click / double-click"), "add or select a note / delete it       Enter  the same at the cursor"),
    K(Written("drag"), "from a note: move it; from an empty step: a zone (Ctrl+C, Ctrl+X, Delete)"),
    K(Written("zone corner / edges"), "drag the move icon: its notes; an edge: resize the selection"),
    K(Written("Shift+click"), "select the step's note for the note editor, adding none"),
    K(Written("Shift+Arrows"), "grow a zone from the cursor     Ctrl+click  take a step into it"),
    K(Of(&[C::SelectAll]), "select the whole pattern as a zone"),
    K(Written("Alt+Arrows"), "pitch (Up/Down) of the selected note, one step in time (Left/Right)"),
    K(Written("Delete"), "delete the zone, the selected note or the step   Esc  deselect"),
    K(Written("wheel"), "scroll the tracks, when they do not all fit"),
    K(Of(&[C::ToggleAccent]), "accent the cursor step's notes, or take the accent off"),
    K(Written("right-click"), "a track's name: track menu   a step: notes menu"),
    K(Written("double-click a name"), "the piano roll on that track (in Orbit, the mixer and the stage's list too)"),
    K(
        Written("bar under the tracks"),
        "drag: scroll the beats; its ends zoom   Ctrl+wheel: zoom   Shift+wheel: scroll",
    ),
    K(Of(&[C::SelectRandomPattern, C::SelectRandomKit]), "random pattern, random kit"),
    K(Of(&[C::NextColorScheme]), "next colour scheme"),
    K(
        Of(&[C::ConvertToSynth, C::AutoAssignAll, C::RandomSamples]),
        "every track: synth sounds, Auto sample, random samples",
    ),
    Heading("PLAY", None),
    K(Written("M, S"), "mute / solo the cursor's track, else the one the track editor shows"),
    K(Written("1-9 / Shift+1-9"), "mute / solo track 1-9        Q-P  hear track 1-10"),
    K(
        Written(""),
        "(by their place on the keyboard; in the kit and synth editors they play, in JAM they are the pads)",
    ),
    K(
        Of(&[C::PlayPattern, C::PlaySong]),
        "play or stop the pattern / the song (a song stops where it is: Space goes on)",
    ),
    K(Written("Home, keypad Enter"), "back to the first beat / measure (the loop's first measure)"),
    K(Written("drag (song ruler)"), "the song's loop, on the zoom's lines; drag its ends to move them"),
    K(
        Of(&[C::ToggleLoop]),
        "the loop on / off, the song's in song mode, else the pattern's (its ends kept; right-click the ruler to clear it)",
    ),
    K(Written("Shift+click (ruler)"), "loop the song from the cursor's measure to that one"),
    K(Of(&[C::Panic]), "panic: every sound cut at once, the echoes and reverbs too, from anywhere"),
    K(Of(&[C::Metronome, C::TapTempo]), "metronome on/off, tap the tempo (a tap a beat)"),
    K(Written("Shift+F5-F9"), "fill, drop, sweep, echo, swap (held past a beat: they stop when let go)"),
    K(Written("Shift+F1-F4"), "stutter 1, 1/2, 1/4, 1/8 beat: held, the last one heard again and again;"),
    K(Written(""), "a click: to the start of the loop"),
    K(Of(&[C::Record]), "record: while the pattern plays, Q-P (or a MIDI keyboard) put notes on the step"),
    K(Written(""), "(Play > Record off the grid: they keep how early or late they were played)"),
    K(Written("[ ] / Shift+[ ]"), "previous / next pattern / song (also PageUp/PageDown)"),
    K(Written("- = (Shift: x10)"), "tempo (every pattern's; the song's in song mode or while it plays), in any view"),
    K(Written(", ."), "previous / next kit"),
    Heading("FILE AND EDIT", None),
    K(Of(&[C::Save]), "save the library now (it is also saved on its own)"),
    K(Of(&[C::ExportPatternJson]), "export the pattern as JSON"),
    K(Of(&[C::LoadProject]), "open a project"),
    K(Of(&[C::Quit]), "quit"),
    K(Of(&[C::Fullscreen]), "full screen"),
    K(Of(&[C::ExportWav, C::ExportSongWav]), "export the pattern, the song as WAV"),
    K(Of(&[C::ExportMidi]), "export the pattern as MIDI"),
    K(Of(&[C::Undo, C::Redo]), "undo, redo"),
    K(Written("(Edit menu)"), "Quantize: the zone, track or pattern onto a grid, fully or by a strength"),
    K(Written("(Edit menu)"), "Humanize: the zone, track or pattern a little early or late, softer or louder"),
    K(Of(&[C::Preferences]), "preferences: sound output, MIDI ports and clock, colours, text size, toasts"),
    K(Of(&[C::ToggleToasts]), "the toasts on / off (the messages also go on the status line)"),
    K(Written("(Edit menu)"), "MIDI controls: bind the knobs and pads of a MIDI controller to the mix, the moves..."),
    K(Of(&[C::CopyStep, C::Cut, C::Paste]), "copy, cut, paste the zone or the step"),
    K(Of(&[C::CopyTrack, C::PasteTrack]), "copy, paste the track"),
    K(Of(&[C::NewPattern, C::DuplicatePattern]), "new pattern, duplicate pattern"),
    K(Of(&[C::AddTrack, C::RemoveTrack]), "add a KICK track, delete a track"),
    K(Of(&[C::NextGrid]), "next grid (loop one step shorter: the Pattern menu)"),
    K(Of(&[C::ZoomOut, C::ZoomIn, C::ZoomReset]), "zoom out, in, back to the display's size (also the keypad's - +)"),
    Heading("GENERATE", None),
    K(Of(&[C::GeneratePattern, C::NewGeneratedPattern]), "the pattern again in its style, a new pattern in the style"),
    K(Of(&[C::GenerateDrums, C::GenerateBass]), "new drum lines, a new bass line, in the style"),
    K(Of(&[C::RandomTrack]), "random notes on the track"),
    Heading("KNOBS, SLIDERS, LISTS (track editor, note editor, kit editor, volumes)", None),
    K(Written("Tab / Shift+Tab"), "focus the next / previous control      Esc  back to the grid"),
    K(Written("Arrows, - =, wheel"), "change (Shift or Alt: finely, Ctrl: x10); a list: next option"),
    K(Written("drag"), "a knob up / down, a slider along (Shift: finely)"),
    K(Written("double-click"), "default value     right-click or Enter: type a value"),
    K(Written("Enter"), "open a list, press a button (Space plays, wherever the focus is)"),
    Heading("PIANO ROLL", Some(C::PianoRoll)),
    K(Written("click / double-click"), "add or select, delete the note (drag: move it; right-click: menu)"),
    K(Written("drag a right edge"), "the note's length, by quarters of a step"),
    K(Written("Arrows, Alt+Arrows"), "the cursor; the note's pitch (Up/Down), time (Left/Right)   Enter, Delete"),
    K(Written("Shift+drag, +Arrows"), "a zone of steps and keys: Ctrl+C, Ctrl+X, Delete; Ctrl+V at the cursor"),
    K(Written("zone corner / edges"), "drag the move icon: its notes; an edge: resize the selection"),
    K(Written("a key"), "hear it; right-click: clear, chord progression   wheel (Shift: beats, Ctrl: zoom)"),
    Heading("ORBIT", Some(C::Orbit)),
    K(Written("click / double-click"), "an empty step: a note; a note: hear it, delete it      right-click  menu"),
    K(Written("drag a note"), "to another step, or another track's ring (Up/Down: from ring to ring)"),
    K(Written("the DJ"), "a click plays or stops   wheel (Ctrl): other beats (more or fewer a turn)"),
    Heading("SYNTH EDITOR", Some(C::SynthEditor)),
    K(Written("the cards"), "the track's preset: knobs, waves, lists, power buttons (saved)"),
    K(Written("keyboard, Left/Right"), "play the preset, the keyboard's octave"),
    Heading("MIXER", Some(C::Mixer)),
    K(Written("Left/Right"), "the track before / after (the track editor's)"),
    K(Written("drag, wheel"), "sends, pan, faders; the wheel on a strip scrolls the strips"),
    K(
        Written("M, S, a name"),
        "mute, solo; the track editor edits it      right-click a name  menu      Esc  the grid",
    ),
    Heading("STAGE", Some(C::Stage)),
    K(Written("drag a track"), "its pan (left, right) and its volume (quiet at the back, loud at the front)"),
    K(Written("its two grips"), "drag: the reverb (the halo), the echo (the ghosts)   double-click: none"),
    K(
        Written("click / double-click"),
        "edit and hear the track, mute it      its name  mute it      right-click  menu      the musician  play, stop",
    ),
    K(Written("Arrows, Alt+Arrows"), "the track before / after; move the track      Esc  the grid"),
    Heading("THE PADS OF THE STAGE", None),
    K(Written("1-7, Q-Y"), "the pads: held or tapped, from the next beat   U I O P: the stutters"),
    K(Written("8, 9"), "Perform, Evolve"),
    K(Written("the surface"), "drag: the filter of the whole mix (across), its echo (up); let go: back to normal"),
    K(Written("LEARN"), "click a control, then hit a pad or turn a knob      Esc  the grid"),
    Heading("SONG VIEW", Some(C::SongView)),
    K(Written("click / right-click"), "the ruler: aim the cursor; a pattern, row, clip, the grid: menu"),
    K(Written("double-click"), "an empty cell: add the row's pattern there; a clip: open its pattern (pattern mode)"),
    K(Written("drag a clip"), "move it (with the others selected); its right edge: repeat it longer"),
    K(Written("drag a hill"), "up: its clip plays louder and busier; down: softer and calmer"),
    K(Written("Ctrl+click, Ctrl+A"), "select more clips, all of them     Esc  select none, then leave"),
    K(Written("Delete, Ctrl+D"), "delete, repeat the clips selected"),
    K(
        Of(&[C::CopyStep, C::Cut, C::Paste]),
        "copy, cut, paste them (at the measure under the pointer, else the cursor)",
    ),
    K(Written("Left/Right, Up/Down"), "the cursor a measure back / on, the rows up / down"),
    K(
        Written("Shift+Space, wheel"),
        "play the song from the cursor (Space too, in song mode); scroll the rows (Shift: the measures)",
    ),
    Heading("KIT EDITOR", Some(C::KitEditor)),
    K(Written("Up/Down"), "sample      Enter  hear      Delete  remove"),
    K(Written("keyboard, Left/Right"), "play the sample, the keyboard's octave"),
    K(Written("TRY OTHERS"), "Up/Down  track      Esc  back to the kit"),
    K(Written("Shift+N, Shift+E"), "normalize the kit, export its mapping"),
    K(Written("drop files"), "a .wav joins the kit (Shift: replaces the sample), a folder"),
    K(Written(""), "becomes a kit, a .json mapping loads, a .mid imports"),
];

impl Keys {
    /// The keys as the table writes them (Ctrl for the command key).
    fn written(self) -> Cow<'static, str> {
        match self {
            Written(keys) => keys.into(),
            Of(commands) => {
                let keys: Vec<_> = commands.iter().map(|&c| menu::written(c)).filter(|k| !k.is_empty()).collect();
                keys.join(", ").into()
            }
        }
    }
}

impl Line {
    /// The line as the platform shows it (Cmd for Ctrl on macOS): the keys
    /// first, so that the column fits what is read.
    fn shown(self) -> String {
        match self {
            Heading(title, None) => title.to_owned(),
            Heading(title, Some(command)) => format!("{title} ({})", menu::shown(menu::written(command))),
            K(keys, text) => format!("  {:<KEYS_WIDTH$} {}", menu::shown(keys.written()), menu::shown(text)),
        }
    }
}

/// The lines of the list as the platform shows them.
pub fn lines() -> Vec<String> {
    LINES.iter().map(|line| line.shown()).collect()
}

/// The lines that hold every word of `filter`, in any case, under their
/// panels' headings, or those of a panel whose heading does. As wide as the
/// whole list, and as many as it shows in a window of `row_count` rows: the
/// panel stays put as one types.
pub fn found(filter: &str, row_count: usize) -> Vec<String> {
    let all = lines();
    let words: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return all;
    }
    let holds = |line: &str| words.iter().all(|word| line.to_lowercase().contains(word.as_str()));
    let mut found = Vec::new();
    let mut heading = None;
    let mut is_heading_found = false;
    for (line, shown) in LINES.iter().zip(&all) {
        if let Heading(..) = line {
            is_heading_found = holds(shown);
            heading = Some(shown);
        } else if is_heading_found || holds(shown) {
            found.extend(heading.take().cloned());
            found.push(shown.clone());
        }
    }
    if found.is_empty() {
        found.push("no key has these words".to_owned());
    }
    let width = all.iter().map(|line| line.chars().count()).max().unwrap_or(0);
    found[0] = format!("{:<width$}", found[0]);
    let kept_rows = row_count.min(all.len());
    if found.len() < kept_rows {
        found.resize(kept_rows, String::new());
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_keeps_the_lines_with_its_words_and_the_size_of_the_list() {
        let found = found("tempo tap", 20);
        assert_eq!(found.len(), 20);
        assert!(found[1].contains("F8") && found[2].is_empty(), "{found:?}");
        let widest = |lines: &[String]| lines.iter().map(|line| line.chars().count()).max();
        assert_eq!(widest(&found), widest(&lines()));
        assert_eq!(super::found("", 20), lines());
    }
    use crate::menu::{Item, MenuState, menus};

    /// Every command of the menus that has a key is in the list, by its key.
    #[test]
    fn every_command_with_a_key_is_listed_with_it() {
        let state = MenuState { has_pattern: true, ..MenuState::default() };
        let listed: Vec<Command> = LINES
            .iter()
            .flat_map(|line| match line {
                K(Of(commands), _) => commands.to_vec(),
                Heading(_, command) => command.iter().copied().collect(),
                K(Written(_), _) => Vec::new(),
            })
            .collect();
        // Those a written line gives: ranges of keys, and the keys of the views.
        let written = [
            C::ClearStep,
            C::Deselect,
            C::Mute,
            C::Solo,
            C::PreviewTrack,
            C::PreviousPattern,
            C::NextPattern,
            C::PreviousSong,
            C::NextSong,
            C::TempoDown,
            C::TempoUp,
            C::PreviousKit,
            C::NextKit,
            C::Rewind,
            C::TrackEditor,
            C::NoteEditor,
            C::Shortcuts,
        ];
        for menu in menus(&state) {
            for item in menu.items {
                let Item::Command { command, label, .. } = item else { continue };
                let is_keyed = !menu::written(command).is_empty() && !matches!(command, C::Perform(_) | C::Stutter(_));
                if is_keyed && !written.contains(&command) {
                    assert!(listed.contains(&command), "{} > {label}", menu.title);
                }
            }
        }
    }

    #[test]
    fn a_line_of_commands_writes_their_keys_in_the_keys_column() {
        let command = menu::command_label();
        let keys = format!("{command}+N, {command}+D");
        let line = K(Of(&[C::NewPattern, C::DuplicatePattern]), "new pattern, duplicate pattern").shown();
        assert_eq!(line, format!("  {keys:<KEYS_WIDTH$} new pattern, duplicate pattern"), "aligned as it is read");
        let heading = Heading("KIT EDITOR", Some(C::KitEditor)).shown();
        assert_eq!(heading, format!("KIT EDITOR ({command}+K, {command}+7)"));
    }

    /// The keys are spelled as the menus spell them.
    #[test]
    fn no_line_spells_a_key_another_way() {
        for line in lines() {
            for other in ["ESC", "ENTER", "Up Down", "Left Right", "UP DOWN", "LEFT RIGHT", "DEL "] {
                assert!(!line.contains(other), "{line}");
            }
        }
    }
}
