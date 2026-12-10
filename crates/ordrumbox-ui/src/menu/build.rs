//! The menus' content: which items each menu holds and how they read the
//! state.

use super::{Command, FocusTrack, Item, Menu, MenuState};
use crate::ui_input::MACOS;
use ordrumbox_core::Trigger;
use std::borrow::Cow;

fn command(label: impl Into<String>, shortcut: &'static str, command: Command, enabled: bool) -> Item {
    Item::Command { label: label.into(), shortcut: shown(shortcut), command, enabled, checked: None }
}

fn check(label: impl Into<String>, shortcut: &'static str, command: Command, enabled: bool, on: bool) -> Item {
    Item::Command { label: label.into(), shortcut: shown(shortcut), command, enabled, checked: Some(on) }
}

/// The prefix of the shortcuts as the sources write them.
const WRITTEN_PREFIX: &str = "Ctrl+";

/// The shortcut as the platform shows it: Cmd in place of Ctrl on macOS.
fn shown(shortcut: &'static str) -> Cow<'static, str> {
    if MACOS && let Some(rest) = shortcut.strip_prefix(WRITTEN_PREFIX) {
        return format!("Cmd+{rest}").into();
    }
    shortcut.into()
}

/// The keys of a context menu's lines (as the sources write them, empty for
/// none) as the window shows them: Cmd for Ctrl on macOS.
#[must_use]
pub fn shown_shortcuts(keys: &[&'static str]) -> Vec<String> {
    keys.iter().map(|&key| shown(key).into_owned()).collect()
}

/// What the panels say the Ctrl/Cmd key is: Cmd on macOS.
#[must_use]
pub fn command_label() -> &'static str {
    if MACOS { "Cmd" } else { "Ctrl" }
}

/// `text` (a list of shortcuts) as the platform shows it: Cmd in place of
/// Ctrl on macOS.
#[must_use]
pub fn platform_shortcuts(text: &str) -> Cow<'_, str> {
    if MACOS { text.replace(WRITTEN_PREFIX, "Cmd+").into() } else { text.into() }
}

/// The menus, as they stand.
pub fn menus(s: &MenuState) -> Vec<Menu> {
    vec![
        file_menu(s),
        edit_menu(s),
        view_menu(s),
        pattern_menu(s),
        generate_menu(s),
        live_menu(s),
        play_menu(s),
        song_menu(s),
        kit_menu(s),
        help_menu(s),
    ]
}

fn file_menu(s: &MenuState) -> Menu {
    use Command as C;
    let p = s.has_pattern;
    Menu {
        title: "File",
        items: vec![
            command("Save", "Ctrl+S", C::Save, s.can_save),
            Item::Separator,
            command("Open project...", "Ctrl+O", C::LoadProject, s.saved_projects),
            command("Save project", "", C::SaveProject, s.can_save_project),
            command("Save project as...", "", C::SaveProjectAs, true),
            command("Import project (replaces all)...", "", C::ImportProject, true),
            command("Rename project...", "", C::RenameProject, true),
            command("Project description...", "", C::ProjectDescription, true),
            Item::Separator,
            command("Export selected song...", "", C::ExportSong, s.has_songs),
            command("Import song into project...", "", C::ImportSong, true),
            Item::Separator,
            command("Export library...", "", C::ExportLibrary, true),
            command("Import library...", "", C::ImportLibrary, true),
            command("Demos...", "", C::Demos, s.has_demos),
            command("Load the starter library...", "", C::StarterLibrary, s.has_starter),
            Item::Separator,
            command("Import MIDI file...", "", C::ImportMidi, true),
            command("Export pattern as JSON...", "Ctrl+Shift+S", C::ExportPatternJson, p),
            command("Export pattern as MIDI...", if MACOS { "Cmd+Shift+M" } else { "Ctrl+M" }, C::ExportMidi, p),
            command("Export pattern as WAV...", "Ctrl+E", C::ExportWav, p && s.can_render),
            command("Export song as WAV...", "Ctrl+Shift+E", C::ExportSongWav, s.has_songs && s.can_render),
            command("Export pattern stems...", "", C::ExportStems, p && s.can_render),
            command("Export song stems...", "", C::ExportSongStems, s.has_songs && s.can_render),
            Item::Separator,
            command("Back up user data...", "", C::BackUpUserData, s.user_folder),
            command("Restore user data...", "", C::RestoreUserData, s.user_folder),
            command("Change user data folder...", "", C::ChangeUserFolder, s.user_folder),
            command("Use the default user data folder...", "", C::DefaultUserFolder, s.user_folder),
            command("Open user data folder", "", C::OpenUserFolder, s.user_folder),
            Item::Separator,
            command("Quit", "Ctrl+Q, Ctrl+W", C::Quit, true),
        ],
    }
}

fn edit_menu(s: &MenuState) -> Menu {
    use Command as C;
    let undo = s.undo.as_ref().map_or_else(|| "Undo".to_owned(), |d| format!("Undo: {d}"));
    let redo = s.redo.as_ref().map_or_else(|| "Redo".to_owned(), |d| format!("Redo: {d}"));
    let mut items = vec![
        command(undo, "Ctrl+Z", C::Undo, s.undo.is_some()),
        command(redo, if MACOS { "Cmd+Shift+Z" } else { "Ctrl+Y" }, C::Redo, s.redo.is_some()),
        Item::Separator,
    ];
    items.extend(if s.song_view { clip_edit_items(s) } else { note_edit_items(s) });
    items.extend([
        Item::Separator,
        command("Preferences...", "Ctrl+,", C::Preferences, true),
        command("MIDI controls...", "", C::MidiControls, s.has_pattern),
    ]);
    Menu { title: "Edit", items }
}

/// The Edit menu's lines over the pattern: the step or zone, the tracks, the notes.
fn note_edit_items(s: &MenuState) -> Vec<Item> {
    use Command as C;
    let p = s.has_pattern;
    let track = s.focus_track.is_some();
    let zone = s.has_zone;
    vec![
        command(if zone { "Copy zone" } else { "Copy step" }, "Ctrl+C", C::CopyStep, s.has_cursor || zone),
        command(if zone { "Cut zone" } else { "Cut step" }, "Ctrl+X", C::Cut, s.has_cursor || zone),
        command("Copy track", "Ctrl+Shift+C", C::CopyTrack, track),
        command("Paste", "Ctrl+V", C::Paste, p && (s.clipboard_step || s.clipboard_track || s.clipboard_block)),
        command("Paste track", "Ctrl+Shift+V", C::PasteTrack, p && s.clipboard_track),
        Item::Separator,
        command(if zone { "Clear zone" } else { "Clear step" }, "Delete", C::ClearStep, s.has_cursor || zone),
        command("Accent on / off", "L", C::ToggleAccent, s.has_cursor),
        command("Quantize...", "", C::Quantize, p),
        command("Humanize...", "", C::Humanize, p),
        command("Select all", "Ctrl+A", C::SelectAll, p),
        command("Deselect", "Esc", C::Deselect, s.has_cursor || s.has_selection || zone),
    ]
}

/// The same lines in the song panel, where they act on its clips; those of
/// the pattern's notes, which the panel does not show, are greyed out.
fn clip_edit_items(s: &MenuState) -> Vec<Item> {
    use Command as C;
    let selected = s.selected_clip_count > 0;
    vec![
        command("Copy clips", "Ctrl+C", C::CopyStep, selected),
        command("Cut clips", "Ctrl+X", C::Cut, selected),
        command("Copy track", "Ctrl+Shift+C", C::CopyTrack, false),
        command("Paste clips", "Ctrl+V", C::Paste, s.has_clip_clipboard),
        command("Paste track", "Ctrl+Shift+V", C::PasteTrack, false),
        Item::Separator,
        command("Delete clips", "Delete", C::ClearStep, selected),
        command("Accent on / off", "L", C::ToggleAccent, false),
        command("Quantize...", "", C::Quantize, false),
        command("Humanize...", "", C::Humanize, false),
        command("Select all clips", "Ctrl+A", C::SelectAll, s.clip_count > 0),
        command("Deselect", "Esc", C::Deselect, selected),
    ]
}

fn view_menu(s: &MenuState) -> Menu {
    use Command as C;
    Menu {
        title: "View",
        items: vec![
            check("Track editor", "F2, Ctrl+2", C::TrackEditor, true, s.track_editor),
            check("Note editor", "F7, Ctrl+7", C::NoteEditor, true, s.note_editor),
            check("Simple view", "", C::SimpleView, true, !s.track_editor && !s.note_editor),
            Item::Separator,
            check("Grid", "F5, Ctrl+5", C::Grid, true, s.grid),
            check("Piano roll", "F4, Ctrl+4", C::PianoRoll, true, s.piano_roll),
            check("Song", "F3, Ctrl+3", C::SongView, true, s.song_view),
            check("Synth", "F6, Ctrl+6", C::SynthEditor, true, s.synth),
            check("Mixer", "F12", C::Mixer, true, s.mixer),
            check("Kit editor", "Ctrl+K", C::KitEditor, true, s.kit_editor),
            Item::Separator,
            check("Toasts", "Ctrl+Shift+T", C::ToggleToasts, true, s.show_toasts),
            command("Next colour scheme", "Shift+C", C::NextColorScheme, true),
            Item::Separator,
            command("Zoom in", "Ctrl+=", C::ZoomIn, true),
            command("Zoom out", "Ctrl+-", C::ZoomOut, true),
            command("Actual size", "Ctrl+0", C::ZoomReset, true),
            command("Zoom: fit to window", "", C::ZoomToFit, true),
            check("Full screen", "F11", C::Fullscreen, true, s.is_fullscreen),
        ],
    }
}

fn pattern_menu(s: &MenuState) -> Menu {
    use Command as C;
    let p = s.has_pattern;
    let track = s.focus_track.is_some();
    let auto = s.focus_track.unwrap_or_default().auto_mode;
    Menu {
        title: "Pattern",
        items: vec![
            command("New pattern", "Ctrl+N", C::NewPattern, true),
            command("Duplicate pattern", "Ctrl+D", C::DuplicatePattern, p),
            command("Rename pattern...", "", C::RenamePattern, p),
            command("Pattern description...", "", C::PatternDescription, p),
            command("Pattern tags...", "", C::PatternTags, p),
            Item::Separator,
            command("Previous pattern", "[", C::PreviousPattern, p),
            command("Next pattern", "]", C::NextPattern, p),
            command("Random pattern", "F", C::SelectRandomPattern, p),
            Item::Separator,
            command("Tempo -1", "-", C::TempoDown, p),
            command("Tempo +1", "=", C::TempoUp, p),
            command("Length -1 beat", "", C::LengthDown, p),
            command("Length +1 beat", "", C::LengthUp, p),
            Item::Separator,
            command("Add track...", "", C::ChooseTrack, p),
            command("Add KICK track", "Ctrl+T", C::AddTrack, p),
            command("Remove track", "Ctrl+Backspace", C::RemoveTrack, s.can_remove_track),
            command("Next grid", "Ctrl+G", C::NextGrid, track),
            command("Loop one step shorter", "", C::ShortenLoop, track),
            check("Track in Evolve", "", C::TrackAuto, track, auto),
            check("Lock the track", "", C::LockTrack, track, s.locked),
            Item::Separator,
            command("Compact tracks", "", C::CompactTracks, p),
            command("Clear pattern", "", C::ClearPattern, p),
        ],
    }
}

/// What writes notes once, on a click.
fn generate_menu(s: &MenuState) -> Menu {
    use Command as C;
    let p = s.has_pattern;
    let track = s.focus_track.is_some();
    Menu {
        title: "Generate",
        items: vec![
            command("Generate the pattern again", "Shift+B", C::GeneratePattern, true),
            command("New pattern in the style", "Ctrl+Shift+B", C::NewGeneratedPattern, true),
            Item::Separator,
            command("Generate drums", "Shift+D", C::GenerateDrums, p),
            command("Generate bass", "Shift+S", C::GenerateBass, p),
            command("Generate chords", "", C::GenerateChords, p),
            Item::Separator,
            command("Random notes on the track", "Shift+X", C::RandomTrack, track),
        ],
    }
}

/// What changes the pattern loop after loop as it plays: Evolve, Perform
/// and its triggers.
fn live_menu(s: &MenuState) -> Menu {
    use Command as C;
    let p = s.has_pattern;
    let mut menu = Menu {
        title: "Live",
        items: vec![
            check("Evolve (every track)", "", C::AutoAll, p, s.auto_all),
            check("Perform auto", "", C::PerformAuto, p, s.perform_auto),
            Item::Separator,
            command("Fill on the beat", "Shift+F5", C::Perform(Trigger::Fill), s.plays_pattern),
            command("Drop on the beat", "Shift+F6", C::Perform(Trigger::Drop), s.plays_pattern),
            command("Sweep on the beat", "Shift+F7", C::Perform(Trigger::Sweep), s.plays_pattern),
            command("Echo on the beat", "Shift+F8", C::Perform(Trigger::Echo), s.plays_pattern),
            command("Swap on the beat", "Shift+F9", C::Perform(Trigger::Swap), s.plays_pattern),
        ],
    };
    // The triggers without a key.
    let unkeyed = Trigger::ALL.into_iter().filter(|t| !Trigger::KEYED.contains(t));
    menu.items.extend(unkeyed.map(|t| command(on_the_beat(t), "", C::Perform(t), s.plays_pattern)));
    menu
}

/// The menu's text for `trigger`: "Octave on the beat".
fn on_the_beat(trigger: Trigger) -> String {
    let label = trigger.label();
    let (first, rest) = label.split_at(label.len().min(1));
    format!("{first}{} on the beat", rest.to_lowercase())
}

fn play_menu(s: &MenuState) -> Menu {
    use Command as C;
    let p = s.has_pattern;
    let track = s.focus_track.is_some();
    let FocusTrack { mute, solo, .. } = s.focus_track.unwrap_or_default();
    Menu {
        title: "Play",
        items: vec![
            check("Play pattern", "Space", C::PlayPattern, p, s.is_playing),
            command("Play song", "Shift+Space", C::PlaySong, s.has_songs),
            command("Rewind", "Home", C::Rewind, true),
            check("Loop", "Ctrl+L", C::ToggleLoop, true, s.is_loop_on),
            command("Clear the loop", "", C::ClearLoop, true),
            check("Record automation", "", C::RecordAutomation, s.has_songs, s.is_recording_automation),
            command("Resume automation", "", C::ResumeAutomation, s.has_overridden),
            Item::Separator,
            check("Record notes", "Ctrl+R", C::Record, p, s.is_recording),
            check("Record off the grid", "", C::RecordTiming, p, s.record_timing),
            check("Metronome", "F9", C::Metronome, true, s.is_metronome_on),
            command("Tap tempo", "F8", C::TapTempo, true),
            command("Panic", "", C::Panic, true),
            Item::Separator,
            check("Mute track", "M, 1-9", C::Mute, track, mute),
            check("Solo track", "S, Shift+1-9", C::Solo, track, solo),
            command("Hear track", "Q-P", C::PreviewTrack, track),
        ],
    }
}

fn song_menu(s: &MenuState) -> Menu {
    use Command as C;
    Menu {
        title: "Song",
        items: vec![
            check("Song view", "F3, Ctrl+3", C::SongView, true, s.song_view),
            Item::Separator,
            command("New song...", "", C::NewSong, true),
            command("Duplicate song", "", C::DuplicateSong, s.has_songs),
            command("Song description...", "", C::SongDescription, s.has_songs),
            command("Remove song", "", C::RemoveSong, s.has_songs),
            command("Previous song", "Shift+[", C::PreviousSong, s.has_songs),
            command("Next song", "Shift+]", C::NextSong, s.has_songs),
        ],
    }
}

fn help_menu(s: &MenuState) -> Menu {
    use Command as C;
    Menu {
        title: "Help",
        items: vec![
            command("Keyboard shortcuts", "F1", C::Shortcuts, true),
            command("About orDrumbox", "", C::About, true),
            command("User manual...", "", C::Manual, true),
            command("Check for updates", "", C::CheckUpdates, !s.checking_updates),
            match &s.newer_release {
                Some(version) => command(format!("Download orDrumbox {version}..."), "", C::DownloadPage, true),
                None => command("Download page...", "", C::DownloadPage, false),
            },
            Item::Separator,
            command("Factory reset...", "", C::FactoryReset, true),
        ],
    }
}

fn kit_menu(s: &MenuState) -> Menu {
    use Command as C;
    let p = s.has_pattern;
    Menu {
        title: "Kit",
        items: vec![
            command("Previous kit", ",", C::PreviousKit, s.kits.len() > 1),
            command("Next kit", ".", C::NextKit, s.kits.len() > 1),
            command("Random kit", "Shift+G", C::SelectRandomDrumkit, s.kits.len() > 1),
            Item::Separator,
            command("Auto sample on every track", "Shift+J", C::AutoAssignAll, p),
            command("Use synth kit", "Shift+H", C::ConvertToSynth, p),
            command("Random samples on all tracks", "Shift+K", C::RandomSamples, p && !s.kits.is_empty()),
            Item::Separator,
            check("Kit editor", "Ctrl+K", C::KitEditor, true, s.kit_editor),
            command("Normalize kit", "", C::NormalizeKit, !s.kits.is_empty()),
            Item::Separator,
            command("Add sample...", "", C::AddSample, !s.kits.is_empty()),
            command("Replace sample...", "", C::ReplaceSample, s.kit_sample),
            command("Load kit mapping...", "", C::LoadMapping, true),
            command("Export kit mapping...", "", C::ExportMapping, !s.kits.is_empty()),
            command("Export kit with its samples...", "", C::ExportKitFolder, !s.kits.is_empty()),
            Item::Separator,
            command("Import folder as kit...", "", C::ImportFolder, true),
        ],
    }
}
