//! The menu bar: what each menu shows (checked, greyed out) and what each
//! command runs.
// audit: allow(function size): `run` is a flat `match`, a line a command, which the compiler checks is complete.

use super::CopyScope;
use super::Session;
use super::session_chrome::EditorPane;
use super::session_confirm::Pending;
use super::session_loop_export::LoopExport;
use super::session_note_tool::Tool;
use super::session_overlay::Overlay;
use super::session_selection::Clipboard;
use super::session_zoom::ZoomStep;
use crate::command::Command;
use crate::file_request::{Export, Purpose};
use crate::menu::{Copied, EditedTrack, MenuState};
use crate::panel::Id;
use crate::song_button::SongButton;
use crate::view::NoticeButton;
use crate::{menu, store};
use ordrumbox_core::Switch;
use ordrumbox_logic::generate::MelodicKind;

impl Session {
    /// Run `action` on the track M and S act on, or say that none is selected.
    fn on_edited_track(&mut self, action: impl FnOnce(&mut Self, usize)) {
        match self.edited_track() {
            Some(t) => action(self, t),
            None => self.message = "no track selected: click a track's name first".into(),
        }
    }

    /// What the menus show now.
    pub(super) fn menu_state(&self) -> MenuState {
        let history = self.editor.history();
        let pattern = self.pattern();
        let edited = self.edited_track().and_then(|t| self.track(t)).map(|t| EditedTrack {
            auto_mode: t.auto_mode && !t.compose_lock,
            mute: t.mute,
            solo: t.solo,
            is_locked: t.compose_lock,
        });
        MenuState {
            can_save: self.saving.library_path.is_some(),
            can_render: self.render.is_some(),
            has_pattern: pattern.is_some(),
            can_remove_pattern: self.editor.library().patterns.len() > 1,
            undo: history.next_undo().map(str::to_owned),
            redo: history.next_redo().map(str::to_owned),
            has_cursor: self.selection.cursor.is_some(),
            clip_count: self.song().map_or(0, |song| song.clips.len()),
            selected_clip_count: self.selected_clips().len(),
            has_clip_clipboard: !self.song_panel.clipboard().is_empty(),
            edited_track: edited,
            can_remove_track: edited.is_some() && self.editor.can_remove_track(self.pattern_index).is_ok(),
            copied: self.selection.clipboard.as_ref().map(|clipboard| match clipboard {
                Clipboard::Track(_) => Copied::Track,
                Clipboard::Step(_) | Clipboard::Block(_) | Clipboard::Roll(_) => Copied::Notes,
            }),
            has_zone: self.selection.zone.is_some() || self.roll_zone().is_some(),
            has_selection: self.selection.selected.is_some(),
            is_playing: self.is_playing(),
            is_pattern_playing: self.can_perform(),
            is_perform_auto: self.is_perform_auto(),
            is_metronome_on: self.transport.is_metronome_on,
            is_binaural: self.output_panel.is_binaural(),
            is_low_cpu: self.output_panel.is_low_cpu(),
            is_loop_on: self.is_loop_playing(self.mode_loop()),
            is_recording_automation: self.is_recording_automation(),
            has_overridden: !self.overridden_lanes().is_empty(),
            is_recording: self.transport.is_recording,
            keeps_record_timing: self.transport.keeps_record_timing,
            is_fullscreen: self.program.fullscreen,
            has_songs: !self.editor.library().songs.is_empty(),
            is_auto_all: self.is_pattern_auto(),
            kit_count: self.kits.kits().len(),
            is_kit_editor_open: self.kit_editor.is_open(),
            is_track_editor_shown: self.is_track_editor_shown(),
            edits_notes: self.edits_notes(),
            is_note_editor_shown: self.chrome.panes.is_shown(EditorPane::Note),
            is_grid_shown: self.is_grid_shown(),
            shows_toasts: !self.flash.is_hidden,
            is_song_view_open: self.is_song_view_open(),
            is_piano_roll_open: self.piano_roll_open(),
            is_synth_open: self.synth_open(),
            is_mixer_open: self.mixer_open(),
            is_orbit_open: self.is_orbit_open(),
            is_stage_open: self.is_stage_open(),
            is_pedals_open: self.is_pedals_open(),
            can_save_project: self.saving.projects_dir.is_some(),
            has_saved_projects: self.saving.has_saved_projects,
            has_kit_sample: self.kit_list().is_some_and(|(s, n)| s < n),
            is_checking_updates: self.updates.is_checking(),
            newer_release: self.updates.newer_release().map(|r| r.version.clone()),
            has_starter: self.has_starter(),
            has_demos: !self.demo_styles.is_empty(),
            has_user_folder: self.user_folder().is_some(),
        }
    }

    /// The menu bar's menus, as the session is now.
    #[must_use]
    pub fn menus(&self) -> Vec<menu::Menu> {
        menu::menus(&self.menu_state())
    }

    /// The open menu, if any.
    pub fn open_menu(&self) -> Option<menu::Open> {
        self.chrome.menu
    }

    /// Open menu `open`, or close the one open (`None`).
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
            self.saving.has_saved_projects = false;
            return;
        };
        self.saving.has_saved_projects = match store::list_projects(dir) {
            Ok(projects) => !projects.is_empty(),
            Err(e) => {
                self.message = store::failed("projects folder not read", dir, e);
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
        // In the song panel, the Edit menu's selection and clipboard are the clips'.
        if self.is_song_view_open() && self.run_clip_command(command) {
            return;
        }
        if self.run_sound_command(command) {
            return;
        }
        match command {
            C::Save => self.save(),
            C::ImportMidi => self.open_picker(Purpose::ImportMidi),
            C::ExportWav => self.open_loop_export(LoopExport::Wav),
            C::ExportSongWav => self.open_export(Export::SongWav),
            C::ExportSongMidi => self.open_export(Export::SongMidi),
            C::ExportStems => self.open_export(Export::PatternStems),
            C::ExportSongStems => self.open_export(Export::SongStems),
            C::ExportMidi => self.open_loop_export(LoopExport::Midi),
            C::Quit => self.program.quit = true,
            C::Undo => self.undo(),
            C::Redo => self.redo(),
            C::CopyStep => self.copy(CopyScope::Step),
            C::CopyTrack => self.copy(CopyScope::Track),
            C::Cut => self.cut(),
            C::Paste => self.paste(CopyScope::Step),
            C::PasteTrack => self.paste(CopyScope::Track),
            C::ClearStep => self.delete_step(),
            C::ToggleAccent => self.toggle_accent(),
            C::SelectAll => self.select_all(),
            C::Deselect => self.deselect(),
            C::NewPattern => self.new_pattern(),
            C::DuplicatePattern => self.duplicate_pattern(),
            C::RemovePattern => self.remove_pattern(),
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
            C::GenerateDrums => self.generate_part(None),
            C::GenerateBass => self.generate_part(Some(MelodicKind::Bass)),
            C::GenerateChords => self.generate_part(Some(MelodicKind::Chords)),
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
            C::Binaural => self.toggle_binaural(),
            C::LowCpu => self.toggle_low_cpu(),
            C::Panic => self.panic(),
            C::Perform(trigger) => self.trigger_perform(trigger),
            C::Stutter(stutter) => self.tap_stutter(stutter),
            C::PerformAuto => self.toggle_perform_auto(),
            C::ClearLoop => self.clear_loop(self.mode_loop()),
            C::ToggleLoop => self.toggle_loop(self.mode_loop()),
            C::RecordAutomation => self.toggle_automation_recording(),
            C::ResumeAutomation => self.resume_automation(),
            C::PreviousSong => self.step_song(-1),
            C::NextSong => self.step_song(1),
            C::Mute => self.on_edited_track(|s, t| s.switch_track(t, Switch::Mute)),
            C::Solo => self.on_edited_track(|s, t| s.switch_track(t, Switch::Solo)),
            C::NewGeneratedPattern => self.generate_pattern(),
            C::AutoAll => self.toggle_pattern_auto(),
            C::LockTrack => self.toggle_lock(),
            C::Kit(i) => self.use_kit(i),
            C::PreviousKit => self.step_kit(-1),
            C::NextKit => self.step_kit(1),
            C::KitEditor => self.toggle_kit_editor(),
            C::TryOtherSounds => self.show_sound_map(),
            C::TrackEditor => self.toggle_track_editor(),
            C::NoteEditor => self.toggle_note_editor(),
            C::SimpleView => self.chrome.toggle_simple_view(),
            C::SongView => self.toggle_song_view(),
            C::PianoRoll => self.toggle_piano_roll(),
            C::Grid => self.show_grid(),
            C::SynthEditor => self.toggle_synth(),
            C::Mixer => self.toggle_mixer(),
            C::Orbit => self.toggle_orbit(),
            C::Stage => self.toggle_stage(),
            C::Pedals => self.toggle_pedals(),
            C::NewSong => self.song_button(SongButton::New),
            C::RemoveSong => self.song_button(SongButton::Delete),
            C::DuplicateSong => self.song_button(SongButton::Duplicate),
            C::RenameSong => self.song_button(SongButton::Rename),
            C::SongDescription => self.text_entry(Id::SongDescription),
            C::SwapParts => self.swap_song_parts(),
            C::SurpriseBreak => self.add_song_break(),
            C::BiggerFinish => self.build_song_finish(),
            C::RenameProject => self.text_entry(Id::ProjectName),
            C::ProjectDescription => self.text_entry(Id::ProjectDescription),
            C::SaveProject => self.save_project(),
            C::SaveProjectAs => self.open_export(Export::Project),
            C::LoadProject => self.load_project_menu(),
            C::ExportSong => self.open_export(Export::Song),
            C::ImportProject => self.open_picker(Purpose::ImportProject),
            C::ImportSong => self.open_picker(Purpose::ImportSong),
            C::NormalizeKit => self.kit_normalize(),
            C::ExportMapping => self.open_export(Export::KitMapping),
            C::ExportKitFolder => self.open_export(Export::KitFolder),
            C::LoadMapping => self.open_picker(Purpose::LoadMapping),
            C::AddSample => self.open_picker(Purpose::AddSample),
            C::ReplaceSample => self.open_picker(Purpose::ReplaceSample),
            C::ImportFolder => self.open_picker(Purpose::ImportFolder),
            C::SelectRandomPattern => self.select_random_pattern(),
            C::SelectRandomKit => self.select_random_kit(),
            C::ToggleToasts => self.toggle_toasts(),
            C::NextColorScheme => self.next_color_scheme(),
            C::ZoomIn => self.zoom(ZoomStep::In),
            C::ZoomOut => self.zoom(ZoomStep::Out),
            C::ZoomReset => self.zoom(ZoomStep::Reset),
            C::ZoomToFit => self.zoom_to_fit(),
            C::ExportPatternJson => self.open_export(Export::PatternJson),
            // Taken above.
            C::ConvertToSynth | C::AutoAssignAll | C::RandomSamples => {}
            C::PreviewTrack => self.on_edited_track(Self::audition_row),
            C::SearchMenus => self.open_menu_search(),
            C::Shortcuts => self.chrome.overlay = Some(Overlay::Shortcuts { scroll: 0, filter: String::new() }),
            C::About => self.chrome.overlay = Some(Overlay::About(self.about())),
            C::Manual => self.open_manual(),
            C::FactoryReset => self.chrome.overlay = Some(Overlay::FactoryReset { focus: NoticeButton::Keep }),
            C::ExportLibrary => self.open_export(Export::Library),
            C::ImportLibrary => self.open_picker(Purpose::ImportLibrary),
            C::StarterLibrary => self.ask(Pending::StarterLibrary),
            C::Demos => self.open_demos(),
            C::BackUpUserData => self.open_export(Export::UserData),
            C::RestoreUserData => self.open_restore(),
            C::ChangeUserFolder => self.open_user_folder_picker(),
            C::DefaultUserFolder => self.use_default_user_folder(),
            C::OpenUserFolder => self.open_user_folder(),
            C::CheckUpdates => self.check_updates(crate::update::CheckOrigin::Help),
            C::DownloadPage => self.open_download_page(),
        }
    }
}
