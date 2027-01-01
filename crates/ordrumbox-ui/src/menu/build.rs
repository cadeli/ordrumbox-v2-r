//! The menus' content: which items each menu holds and how they read the
//! state.

use super::shortcut::shortcut;
use super::{Copied, EditedTrack, Item, Menu, MenuState};
use crate::command::Command;
use ordrumbox_core::{Stutter, Trigger};

/// A line that runs `command`, with its key from the table of shortcuts.
fn command(label: impl Into<String>, command: Command, enabled: bool) -> Item {
    Item::Command { label: label.into(), shortcut: shortcut(command), command, enabled, checked: None }
}

/// A line that runs `command`, ticked when `on`.
fn check(label: impl Into<String>, command: Command, enabled: bool, on: bool) -> Item {
    Item::Command { label: label.into(), shortcut: shortcut(command), command, enabled, checked: Some(on) }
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
            command("Save", C::Save, s.can_save),
            Item::Separator,
            command("Open project...", C::LoadProject, s.has_saved_projects),
            command("Save project", C::SaveProject, s.can_save_project),
            command("Save project as...", C::SaveProjectAs, true),
            command("Import project (replaces all)...", C::ImportProject, true),
            command("Rename project...", C::RenameProject, true),
            command("Project description...", C::ProjectDescription, true),
            Item::Separator,
            command("Export selected song...", C::ExportSong, s.has_songs),
            command("Import song into project...", C::ImportSong, true),
            Item::Separator,
            command("Export library...", C::ExportLibrary, true),
            command("Import library...", C::ImportLibrary, true),
            command("Demos...", C::Demos, s.has_demos),
            command("Load the starter library...", C::StarterLibrary, s.has_starter),
            Item::Separator,
            command("Import MIDI file...", C::ImportMidi, true),
            command("Export pattern as JSON...", C::ExportPatternJson, p),
            command("Export pattern as MIDI...", C::ExportMidi, p),
            command("Export pattern as WAV...", C::ExportWav, p && s.can_render),
            command("Export song as WAV...", C::ExportSongWav, s.has_songs && s.can_render),
            command("Export song as MIDI...", C::ExportSongMidi, s.has_songs),
            command("Export pattern stems...", C::ExportStems, p && s.can_render),
            command("Export song stems...", C::ExportSongStems, s.has_songs && s.can_render),
            Item::Separator,
            command("Back up user data...", C::BackUpUserData, s.has_user_folder),
            command("Restore user data...", C::RestoreUserData, s.has_user_folder),
            command("Change user data folder...", C::ChangeUserFolder, s.has_user_folder),
            command("Use the default user data folder...", C::DefaultUserFolder, s.has_user_folder),
            command("Open user data folder", C::OpenUserFolder, s.has_user_folder),
            Item::Separator,
            command("Quit", C::Quit, true),
        ],
    }
}

fn edit_menu(s: &MenuState) -> Menu {
    use Command as C;
    let undo = s.undo.as_ref().map_or_else(|| "Undo".to_owned(), |d| format!("Undo: {d}"));
    let redo = s.redo.as_ref().map_or_else(|| "Redo".to_owned(), |d| format!("Redo: {d}"));
    let mut items =
        vec![command(undo, C::Undo, s.undo.is_some()), command(redo, C::Redo, s.redo.is_some()), Item::Separator];
    items.extend(if s.is_song_view_open { clip_edit_items(s) } else { note_edit_items(s) });
    items.extend([
        Item::Separator,
        command("Preferences...", C::Preferences, true),
        command("MIDI controls...", C::MidiControls, s.has_pattern),
    ]);
    Menu { title: "Edit", items }
}

/// The Edit menu's lines over the pattern: the step or zone, the tracks, the notes.
fn note_edit_items(s: &MenuState) -> Vec<Item> {
    use Command as C;
    let p = s.has_pattern;
    let track = s.edited_track.is_some();
    let zone = s.has_zone;
    vec![
        command(if zone { "Copy zone" } else { "Copy notes" }, C::CopyStep, s.has_cursor || zone),
        command(if zone { "Cut zone" } else { "Cut notes" }, C::Cut, s.has_cursor || zone),
        command("Copy track", C::CopyTrack, track),
        command("Paste", C::Paste, p && s.copied.is_some()),
        command("Paste track", C::PasteTrack, p && s.copied == Some(Copied::Track)),
        Item::Separator,
        command(if zone { "Delete zone" } else { "Delete notes" }, C::ClearStep, s.has_cursor || zone),
        command("Accent on / off", C::ToggleAccent, s.has_cursor),
        command("Quantize...", C::Quantize, p),
        command("Humanize...", C::Humanize, p),
        command("Select all", C::SelectAll, p),
        command("Deselect", C::Deselect, s.has_cursor || s.has_selection || zone),
    ]
}

/// The same lines in the song panel, where they act on its clips; those of
/// the pattern's notes, which the panel does not show, are greyed out.
fn clip_edit_items(s: &MenuState) -> Vec<Item> {
    use Command as C;
    let selected = s.selected_clip_count > 0;
    vec![
        command("Copy clips", C::CopyStep, selected),
        command("Cut clips", C::Cut, selected),
        command("Copy track", C::CopyTrack, false),
        command("Paste clips", C::Paste, s.has_clip_clipboard),
        command("Paste track", C::PasteTrack, false),
        Item::Separator,
        command("Delete clips", C::ClearStep, selected),
        command("Accent on / off", C::ToggleAccent, false),
        command("Quantize...", C::Quantize, false),
        command("Humanize...", C::Humanize, false),
        command("Select all clips", C::SelectAll, s.clip_count > 0),
        command("Deselect", C::Deselect, selected),
    ]
}

fn view_menu(s: &MenuState) -> Menu {
    use Command as C;
    Menu {
        title: "View",
        items: vec![
            check("Track editor", C::TrackEditor, true, s.is_track_editor_shown),
            check("Note editor", C::NoteEditor, s.edits_notes, s.is_note_editor_shown),
            check("Simple view", C::SimpleView, true, !s.is_track_editor_shown && !s.is_note_editor_shown),
            Item::Separator,
            check("Grid", C::Grid, true, s.is_grid_shown),
            check("Orbit", C::Orbit, true, s.is_orbit_open),
            check("Piano roll", C::PianoRoll, true, s.is_piano_roll_open),
            check("Synth", C::SynthEditor, true, s.is_synth_open),
            check("Mixer", C::Mixer, true, s.is_mixer_open),
            check("Stage", C::Stage, true, s.is_stage_open),
            check("Pedals", C::Pedals, true, s.is_pedals_open),
            check("Kit editor", C::KitEditor, true, s.is_kit_editor_open),
            check("Song view", C::SongView, true, s.is_song_view_open),
            Item::Separator,
            check("Toasts", C::ToggleToasts, true, s.shows_toasts),
            command("Next colour scheme", C::NextColorScheme, true),
            Item::Separator,
            command("Zoom in", C::ZoomIn, true),
            command("Zoom out", C::ZoomOut, true),
            command("Actual size", C::ZoomReset, true),
            command("Zoom: fit to window", C::ZoomToFit, true),
            check("Full screen", C::Fullscreen, true, s.is_fullscreen),
        ],
    }
}

fn pattern_menu(s: &MenuState) -> Menu {
    use Command as C;
    let p = s.has_pattern;
    let track = s.edited_track.is_some();
    let EditedTrack { auto_mode: auto, is_locked: locked, .. } = s.edited_track.unwrap_or_default();
    Menu {
        title: "Pattern",
        items: vec![
            command("New pattern", C::NewPattern, true),
            command("Duplicate pattern", C::DuplicatePattern, p),
            command("Rename pattern...", C::RenamePattern, p),
            command("Pattern description...", C::PatternDescription, p),
            command("Pattern tags...", C::PatternTags, p),
            Item::Separator,
            command("Previous pattern", C::PreviousPattern, p),
            command("Next pattern", C::NextPattern, p),
            command("Random pattern", C::SelectRandomPattern, p),
            Item::Separator,
            command("Tempo -1", C::TempoDown, p),
            command("Tempo +1", C::TempoUp, p),
            command("Length -1 beat", C::LengthDown, p),
            command("Length +1 beat", C::LengthUp, p),
            Item::Separator,
            command("Add track...", C::ChooseTrack, p),
            command("Add KICK track", C::AddTrack, p),
            command("Delete track", C::RemoveTrack, s.can_remove_track),
            command("Next grid", C::NextGrid, track),
            command("Loop one step shorter", C::ShortenLoop, track),
            check("Track in Evolve", C::TrackAuto, track, auto),
            check("Lock the track", C::LockTrack, track, locked),
            Item::Separator,
            command("Compact tracks", C::CompactTracks, p),
            command("Clear pattern", C::ClearPattern, p),
            command("Delete pattern", C::RemovePattern, s.can_remove_pattern),
        ],
    }
}

/// What writes notes once, on a click.
fn generate_menu(s: &MenuState) -> Menu {
    use Command as C;
    let p = s.has_pattern;
    let track = s.edited_track.is_some();
    Menu {
        title: "Generate",
        items: vec![
            command("Make the pattern again", C::GeneratePattern, true),
            command("New pattern in the style", C::NewGeneratedPattern, true),
            Item::Separator,
            command("Generate drums", C::GenerateDrums, p),
            command("Generate bass", C::GenerateBass, p),
            command("Generate chords", C::GenerateChords, p),
            Item::Separator,
            command("Random notes on the track", C::RandomTrack, track),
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
            check("Evolve (every track)", C::AutoAll, p, s.is_auto_all),
            check("Perform", C::PerformAuto, p, s.is_perform_auto),
            Item::Separator,
        ],
    };
    menu.items.extend(Trigger::ALL.into_iter().map(|t| command(on_the_beat(t), C::Perform(t), s.is_pattern_playing)));
    menu.items.push(Item::Separator);
    let stutters = Stutter::ALL.into_iter();
    menu.items.extend(stutters.map(|x| command(format!("Stutter {}", x.label()), C::Stutter(x), s.is_pattern_playing)));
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
    let track = s.edited_track.is_some();
    let EditedTrack { mute, solo, .. } = s.edited_track.unwrap_or_default();
    Menu {
        title: "Play",
        items: vec![
            check("Play pattern", C::PlayPattern, p, s.is_playing),
            command("Play song", C::PlaySong, s.has_songs),
            command("Rewind", C::Rewind, true),
            check("Loop", C::ToggleLoop, true, s.is_loop_on),
            command("Clear the loop", C::ClearLoop, true),
            check("Record automation", C::RecordAutomation, s.has_songs, s.is_recording_automation),
            command("Resume automation", C::ResumeAutomation, s.has_overridden),
            Item::Separator,
            check("Record notes", C::Record, p, s.is_recording),
            check("Record off the grid", C::RecordTiming, p, s.keeps_record_timing),
            check("Metronome", C::Metronome, true, s.is_metronome_on),
            check("Binaural (headphones)", C::Binaural, true, s.is_binaural),
            check("Low CPU", C::LowCpu, true, s.is_low_cpu),
            command("Tap tempo", C::TapTempo, true),
            command("Panic", C::Panic, true),
            Item::Separator,
            check("Mute track", C::Mute, track, mute),
            check("Solo track", C::Solo, track, solo),
            command("Hear track", C::PreviewTrack, track),
        ],
    }
}

fn song_menu(s: &MenuState) -> Menu {
    use Command as C;
    Menu {
        title: "Song",
        items: vec![
            check("Song view", C::SongView, true, s.is_song_view_open),
            Item::Separator,
            command("New song...", C::NewSong, true),
            command("Duplicate song", C::DuplicateSong, s.has_songs),
            command("Rename song...", C::RenameSong, s.has_songs),
            command("Song description...", C::SongDescription, s.has_songs),
            command("Delete song", C::RemoveSong, s.has_songs),
            command("Previous song", C::PreviousSong, s.has_songs),
            command("Next song", C::NextSong, s.has_songs),
            Item::Separator,
            command("Swap two parts", C::SwapParts, s.has_songs),
            command("Surprise break", C::SurpriseBreak, s.has_songs),
            command("Build a bigger finish", C::BiggerFinish, s.has_songs),
        ],
    }
}

fn help_menu(s: &MenuState) -> Menu {
    use Command as C;
    Menu {
        title: "Help",
        items: vec![
            command("Search the menus...", C::SearchMenus, true),
            command("Keyboard shortcuts", C::Shortcuts, true),
            command("About orDrumbox", C::About, true),
            command("User manual...", C::Manual, true),
            command("Check for updates", C::CheckUpdates, !s.is_checking_updates),
            match &s.newer_release {
                Some(version) => command(format!("Download orDrumbox {version}..."), C::DownloadPage, true),
                None => command("Download (no newer version found)", C::DownloadPage, false),
            },
            Item::Separator,
            command("Factory reset...", C::FactoryReset, true),
        ],
    }
}

fn kit_menu(s: &MenuState) -> Menu {
    use Command as C;
    let p = s.has_pattern;
    Menu {
        title: "Kit",
        items: vec![
            command("Previous kit", C::PreviousKit, s.kit_count > 1),
            command("Next kit", C::NextKit, s.kit_count > 1),
            command("Random kit", C::SelectRandomKit, s.kit_count > 1),
            Item::Separator,
            command("Synths on every track", C::ConvertToSynth, p),
            command("Auto samples on every track", C::AutoAssignAll, p),
            command("Random samples on every track", C::RandomSamples, p && s.kit_count > 0),
            Item::Separator,
            check("Kit editor", C::KitEditor, true, s.is_kit_editor_open),
            command("Try other sounds on the track", C::TryOtherSounds, p && s.kit_count > 0),
            command("Normalize kit", C::NormalizeKit, s.kit_count > 0),
            Item::Separator,
            command("Add sample...", C::AddSample, s.kit_count > 0),
            command("Replace sample...", C::ReplaceSample, s.has_kit_sample),
            command("Load kit mapping...", C::LoadMapping, true),
            command("Export kit mapping...", C::ExportMapping, s.kit_count > 0),
            command("Export kit with its samples...", C::ExportKitFolder, s.kit_count > 0),
            Item::Separator,
            command("Import folder as kit...", C::ImportFolder, true),
        ],
    }
}
