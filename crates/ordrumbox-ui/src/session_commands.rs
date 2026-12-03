//! The menu bar: what each menu shows (checked, greyed out) and what each
//! command runs.
// audit: allow(function size): `run` is a flat `match`, a line a command, which the compiler checks is complete.

use super::session_confirm::Pending;
use super::session_note_tool::Tool;
use super::session_overlay::Overlay;
use super::session_selection::Clipboard;
use super::session_types::Workspace;
use super::{Session, Switch};
use crate::file_request::FileRequest;
use crate::menu::{Command, FocusTrack, MenuState};
use crate::panel::Id;
use crate::picker::{Export, Purpose};
use crate::{menu, store};
use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_logic::generate;
use ordrumbox_logic::generate::MelodicKind;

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

impl Session {
    /// Generation on (tracks in auto mode): drums, bass, chords.
    pub(super) fn generation(&self) -> [bool; 3] {
        let generating = |kind: fn(InstrumentFamily) -> bool| {
            self.pattern()
                .is_some_and(|p| p.tracks.iter().any(|t| generate::is_auto_on(t) && kind(instrument_family(&t.name))))
        };
        [
            generating(InstrumentFamily::is_drum),
            generating(|k| k == MelodicKind::Bass.track_type()),
            generating(|k| k == MelodicKind::Chords.track_type()),
        ]
    }

    /// What the menus show now.
    pub(super) fn menu_state(&self) -> MenuState {
        let history = self.editor.history();
        let pattern = self.pattern();
        let focus = (self.focus_track().and_then(|t| self.track(t))).map(|t| FocusTrack {
            auto_mode: t.auto_mode,
            mute: t.mute,
            solo: t.solo,
        });
        MenuState {
            can_save: self.saving.library_path.is_some(),
            can_render: self.render.is_some(),
            has_pattern: pattern.is_some(),
            undo: history.next_undo().map(str::to_owned),
            redo: history.next_redo().map(str::to_owned),
            has_cursor: self.selection.cursor.is_some(),
            focus_track: focus,
            can_remove_track: focus.is_some() && pattern.is_some_and(|p| p.tracks.len() > 1),
            clipboard_step: matches!(self.selection.clipboard, Some(Clipboard::Step(_))),
            clipboard_track: matches!(self.selection.clipboard, Some(Clipboard::Track(_))),
            clipboard_block: matches!(self.selection.clipboard, Some(Clipboard::Block(_) | Clipboard::Roll(_))),
            has_zone: self.selection.zone.is_some() || self.roll_zone().is_some(),
            has_selection: self.selection.selected.is_some(),
            playing: self.playing(),
            plays_pattern: self.playing() && !self.is_song_mode(),
            perform_auto: self.perform_auto(),
            metronome: self.transport.metronome,
            is_loop_on: self.song_loop_region().is_some(),
            is_recording_automation: self.is_recording_automation(),
            has_overridden: !self.overridden_lanes().is_empty(),
            recording: self.transport.recording,
            record_timing: self.transport.record_timing,
            fullscreen: self.program.fullscreen,
            has_songs: !self.editor.library().songs.is_empty(),
            generation: self.generation(),
            auto_all: self.pattern_auto(),
            locked: self.focus_track().and_then(|t| self.track(t)).is_some_and(|t| t.compose_lock),
            kits: self.kits.kits().iter().map(|k| k.name.clone()).collect(),
            kit_index: self.kit_index,
            kit_editor: self.kit_editor.is_open(),
            track_editor: self.chrome.panes.track_editor(),
            note_editor: self.chrome.panes.note_editor(),
            grid: self.workspace == Workspace::Grid && !self.kit_editor.is_open(),
            show_vus: self.chrome.panes.vus(),
            show_toasts: !self.flash.hidden,
            song_view: self.song_view_open(),
            piano_roll: self.piano_roll_open(),
            synth: self.synth_open(),
            mixer: self.mixer_open(),
            can_save_project: self.saving.projects_dir.is_some(),
            saved_projects: self.saving.saved_projects,
            kit_sample: self.kit_list().is_some_and(|(s, n)| s < n),
            checking_updates: self.updates.checking(),
            newer_release: self.updates.newer_release().map(|r| r.version.clone()),
            has_starter: self.has_starter(),
            has_demos: !self.demo_styles.is_empty(),
            user_folder: self.user_folder().is_some(),
        }
    }

    pub fn menus(&self) -> Vec<menu::Menu> {
        menu::menus(&self.menu_state())
    }

    /// The open menu, if any.
    pub fn open_menu(&self) -> Option<menu::Open> {
        self.chrome.menu
    }

    pub fn set_menu(&mut self, open: Option<menu::Open>) {
        if self.chrome.menu.is_none() && open.is_some() {
            self.look_for_projects();
        }
        self.chrome.menu = open;
    }

    /// Whether the projects folder holds projects, kept for the menus; a
    /// folder that cannot be read is said, and holds none.
    pub(super) fn look_for_projects(&mut self) {
        let Some(dir) = &self.saving.projects_dir else {
            self.saving.saved_projects = false;
            return;
        };
        self.saving.saved_projects = match store::list_projects(dir) {
            Ok(projects) => !projects.is_empty(),
            Err(e) => {
                self.message = format!("projects folder not read: {}: {e}", dir.display());
                false
            }
        };
    }

    /// A change of the window's mode (F11) asked for since the last call:
    /// full screen when `Some(true)`, the window as it was when `Some(false)`.
    pub fn take_fullscreen_request(&mut self) -> Option<bool> {
        self.program.fullscreen_request.take()
    }

    /// F11: the window full screen, or back.
    pub fn toggle_fullscreen(&mut self) {
        self.program.fullscreen = !self.program.fullscreen;
        self.program.fullscreen_request = Some(self.program.fullscreen);
    }

    /// The window left full screen by other means (the system's own key).
    pub fn set_fullscreen(&mut self, on: bool) {
        self.program.fullscreen = on;
    }

    /// File > Quit was chosen.
    pub fn quit_requested(&self) -> bool {
        self.program.quit
    }

    /// Run a menu command (or its shortcut).
    ///
    /// One flat `match`, a line per command and no logic: it stays whole (past
    /// the usual function size) so that the compiler flags a command added
    /// without a handler, which groups with a `_` arm would hide.
    pub fn run(&mut self, command: Command) {
        use Command as C;
        self.chrome.menu = None;
        match command {
            C::Save => self.save(),
            C::ImportMidi => self.open_picker(Purpose::ImportMidi),
            C::ExportWav => self.open_loop_export(Export::PatternWav),
            C::ExportSongWav => self.open_export(Export::SongWav),
            C::ExportStems => self.open_export(Export::PatternStems),
            C::ExportSongStems => self.open_export(Export::SongStems),
            C::ExportMidi => self.open_loop_export(Export::PatternMidi),
            C::Quit => self.program.quit = true,
            C::Undo => self.undo(),
            C::Redo => self.redo(),
            C::CopyStep => self.copy(false),
            C::CopyTrack => self.copy(true),
            C::Cut => self.cut(),
            C::Paste => self.paste(false),
            C::PasteTrack => self.paste(true),
            C::ClearStep => self.delete_step(),
            C::ToggleAccent => self.toggle_accent(),
            C::SelectAll => self.select_all(),
            C::Deselect => self.deselect(),
            C::NewPattern => self.new_pattern(),
            C::DuplicatePattern => self.duplicate_pattern(),
            C::RenamePattern => self.text_entry(Id::SongPattern(self.pattern_index)),
            C::PatternDescription => self.text_entry(Id::PatternDescription),
            C::PatternTags => self.pattern_tags_entry(),
            C::PatternInfo => self.pattern_info_entry(),
            C::PreviousPattern => self.step_pattern(-1),
            C::NextPattern => self.step_pattern(1),
            C::TempoDown => self.step_tempo(-1.0),
            C::TempoUp => self.step_tempo(1.0),
            C::LengthDown => self.change_length(-1),
            C::LengthUp => self.change_length(1),
            C::AddTrack => self.add_track(),
            C::ChooseTrack => self.add_track_menu_at_button(),
            C::RemoveTrack => self.remove_track(),
            C::NextGrid => self.next_grid(),
            C::ShortenLoop => self.shorten_loop(),
            C::CompactTracks => self.compact_tracks(),
            C::ClearPattern => self.clear_pattern(),
            C::GeneratePattern => self.regenerate_pattern(),
            C::GenerateDrums => self.toggle_generation(None),
            C::GenerateBass => self.toggle_generation(Some(MelodicKind::Bass)),
            C::GenerateChords => self.toggle_generation(Some(MelodicKind::Chords)),
            C::TrackAuto => self.toggle_auto(),
            C::RandomTrack => self.randomize_track(),
            C::PlayPattern => self.toggle_play(),
            C::PlaySong => self.toggle_play_song(),
            C::Rewind => self.rewind(),
            C::Record => self.toggle_record(),
            C::RecordTiming => self.toggle_record_timing(),
            C::Preferences => self.open_preferences(),
            C::MidiControls => self.open_controls(),
            C::Quantize => self.open_note_tool(Tool::Quantize),
            C::Humanize => self.open_note_tool(Tool::Humanize),
            C::Fullscreen => self.toggle_fullscreen(),
            C::TapTempo => self.tap_tempo(),
            C::Metronome => self.toggle_metronome(),
            C::Perform(trigger) => self.trigger_perform(trigger),
            C::PerformAuto => self.toggle_perform_auto(),
            C::ClearLoop => self.clear_loop(),
            C::ToggleLoop => self.toggle_loop(),
            C::RecordAutomation => self.toggle_automation_recording(),
            C::ReenableAutomation => self.reenable_automation(),
            C::PreviousSong => self.step_song(-1),
            C::NextSong => self.step_song(1),
            C::Mute | C::Solo => {
                if let Some(t) = self.focus_track() {
                    self.switch_track(t, if command == C::Mute { Switch::Mute } else { Switch::Solo });
                }
            }
            C::NewGeneratedPattern => self.generate_pattern(),
            C::AutoAll => self.toggle_pattern_auto(),
            C::LockTrack => self.toggle_lock(),
            C::Kit(i) => self.use_kit(i),
            C::PreviousKit => self.step_kit(-1),
            C::NextKit => self.step_kit(1),
            C::KitEditor => self.toggle_kit_editor(),
            C::TrackEditor => self.toggle_track_editor(),
            C::NoteEditor => self.toggle_note_editor(),
            C::SimpleView => self.chrome.toggle_simple_view(),
            C::SongView => self.toggle_song_view(),
            C::PianoRoll => self.toggle_piano_roll(),
            C::Grid => self.show_grid(),
            C::SynthEditor => self.toggle_synth(),
            C::Mixer => self.toggle_mixer(),
            C::NewSong => self.song_button("new"),
            C::RemoveSong => self.song_button("delete"),
            C::RenameProject => self.text_entry(Id::ProjectName),
            C::ProjectDescription => self.text_entry(Id::ProjectDescription),
            C::SaveProject => self.song_button("save"),
            C::SaveProjectAs => self.song_button("saveas"),
            C::LoadProject => self.song_button("load"),
            C::ExportProject => self.song_button("export"),
            C::ImportProject => self.song_button("import"),
            C::NormalizeKit => self.kit_normalize(),
            C::ExportMapping => self.open_export(Export::KitMapping),
            C::ExportKitFolder => self.open_export(Export::KitFolder),
            C::LoadMapping => self.open_picker(Purpose::LoadMapping),
            C::AddSample => self.open_picker(Purpose::AddSample),
            C::ReplaceSample => self.open_picker(Purpose::ReplaceSample),
            C::ImportFolder => self.open_picker(Purpose::ImportFolder),
            C::SelectRandomPattern => self.select_random_pattern(),
            C::SelectRandomDrumkit => self.select_random_drumkit(),
            C::ToggleVus => self.toggle_vus(),
            C::ToggleToasts => self.toggle_toasts(),
            C::NextColorScheme => self.next_color_scheme(),
            C::ZoomIn => self.zoom(1),
            C::ZoomOut => self.zoom(-1),
            C::ZoomReset => self.zoom(0),
            C::ZoomToFit => self.zoom_to_fit(),
            C::ExportPatternJson => self.open_export(Export::PatternJson),
            C::ConvertToSynth => self.convert_to_generated_sounds(self.pattern_index),
            C::AutoAssignAll => self.auto_assign_all_tracks(self.pattern_index),
            C::RandomSamples => self.assign_random_samples(self.pattern_index),
            C::PreviewTrack => {
                if let Some(t) = self.focus_track() {
                    self.audition_row(t);
                }
            }
            C::Shortcuts => self.chrome.overlay = Some(Overlay::Shortcuts { scroll: 0 }),
            C::About => self.chrome.overlay = Some(Overlay::About),
            C::Manual => self.open_manual(),
            C::FactoryReset => self.chrome.overlay = Some(Overlay::FactoryReset { yes: false }),
            C::ExportLibrary => self.open_export(Export::Library),
            C::ImportLibrary => self.open_picker(Purpose::ImportLibrary),
            C::StarterLibrary => self.ask(Pending::StarterLibrary),
            C::Demos => self.open_demos(),
            C::BackUpUserData => self.open_export(Export::UserData),
            C::RestoreUserData => self.open_restore(),
            C::ChangeUserFolder => self.open_user_folder_picker(),
            C::DefaultUserFolder => self.use_default_user_folder(),
            C::OpenUserFolder => self.open_user_folder(),
            C::CheckUpdates => self.check_updates(true),
            C::DownloadPage => self.open_download_page(),
        }
    }
}
