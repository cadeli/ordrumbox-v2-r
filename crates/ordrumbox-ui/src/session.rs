//! Everything the window drives: the library being edited, the playback,
//! the generators, MIDI files, the grid cursor and selection, the clipboard,
//! saving. Edits go through the [`Editor`] (each one an undo step); the
//! playing pass is rebuilt after each.
//!
//! This file holds the session's state and what most parts read (`update`,
//! `pattern`, `say`, the offers); its loading is `session_open.rs`, undo
//! and saving `session_history.rs`, its drawing `session_draw.rs`, its
//! toasts `session_toast.rs`; the rest is in `session_*.rs`, one `impl
//! Session` each: `session_transport.rs` (play, the pattern, kit and
//! tempo), `session_workspace.rs` (the view shown), `session_edit.rs` (the
//! grid's edits), `session_generate.rs`, `session_commands.rs` (the menus),
//! `session_overlay.rs`, `session_kit.rs`, `session_files.rs` (exports,
//! imports, dropped files), and `session_panel*.rs` (the editors' widgets).
//! The modules are files of `src/` named by `#[path]`, in one list.
//!
//! The state is held in groups, each declared with the code that owns it:
//! `Chrome`, `Selection`, `Saving`, `Playback`, `Transport`
//! (`session_transport.rs`), `Generators` (`session_generators.rs`),
//! `Followed` (`session_clock.rs`), `Program`
//! (`session_program.rs`) and `Flash` (`session_toast.rs`).
//!
//! The song panel (F3) and the piano roll (F4) take the grid's place:
//! `session_song*.rs`, `session_roll*.rs`. The roll's state and its gestures
//! (`roll_state.rs`), the synth editor's state (`synth_editor.rs`), the synth
//! presets (`synths.rs`) and the kit editor's state (`kit_editor.rs`) are no part
//! of the session, which applies what they say.
//!
//! A click on the grid is `session_grid_cell.rs`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use ordrumbox_core::automation::step_tick;
use ordrumbox_core::{Pattern, Scales, Track};
use ordrumbox_engine::analysis::Analysis;
use ordrumbox_engine::kit::Kit;
use ordrumbox_engine::offline::RenderSetup;
use ordrumbox_engine::{ControlMap, SongLoop, SynthPresets};
use ordrumbox_logic::Editor;
use ordrumbox_logic::demo_catalog::DemoStyle;

use crate::action_log::ActionLog;
use crate::editors::EditorState;
use crate::image::{FaceCache, ScaledCache};
use crate::kit_editor::KitEditor;
use crate::kits::KitSet;
use crate::play_mode::PlayMode;
use crate::roll_state::RollState;
use crate::song_view::GroundCache;
use crate::spectrum_bars::SpectrumBars;
use crate::synth_editor::SynthEditor;
use crate::synths::Synths;
use crate::{mcp_link, menu};
use session_automation_live::LiveAutomation;
use session_chrome::Chrome;
use session_clock::Followed;
use session_generators::Generators;
use session_mixer::Mixer;
use session_output::OutputPanel;
use session_playback::Playback;
use session_program::Program;
use session_saving::Saving;
pub use session_selection::CopyScope;
use session_selection::Selection;
use session_song_panel::SongPanel;
use session_toast::Flash;
use session_transport::Transport;
use session_update::Updates;

#[path = "session_automation_live.rs"]
mod session_automation_live;
#[path = "session_breed.rs"]
mod session_breed;
#[path = "session_cartridge.rs"]
mod session_cartridge;
#[path = "session_chord_menu.rs"]
mod session_chord_menu;
#[path = "session_chords.rs"]
mod session_chords;
#[path = "session_chrome.rs"]
mod session_chrome;
#[path = "session_clock.rs"]
mod session_clock;
#[path = "session_color.rs"]
mod session_color;
#[path = "session_commands.rs"]
mod session_commands;
#[path = "session_confirm.rs"]
mod session_confirm;
#[path = "session_control_action.rs"]
mod session_control_action;
#[path = "session_controls.rs"]
mod session_controls;
#[path = "session_crash.rs"]
mod session_crash;
#[path = "session_demo_browser.rs"]
mod session_demo_browser;
#[path = "session_drag_preview.rs"]
mod session_drag_preview;
#[path = "session_draw.rs"]
mod session_draw;
#[path = "session_edit.rs"]
mod session_edit;
#[path = "session_file_target.rs"]
mod session_file_target;
#[path = "session_files.rs"]
mod session_files;
#[path = "session_form.rs"]
mod session_form;
#[path = "session_front_panel.rs"]
mod session_front_panel;
#[path = "session_generate.rs"]
mod session_generate;
#[path = "session_generate_card.rs"]
mod session_generate_card;
#[path = "session_generators.rs"]
mod session_generators;
#[path = "session_grid.rs"]
mod session_grid;
#[path = "session_grid_bar.rs"]
mod session_grid_bar;
#[path = "session_grid_cell.rs"]
mod session_grid_cell;
#[path = "session_grid_loop.rs"]
mod session_grid_loop;
#[path = "session_grid_rows.rs"]
mod session_grid_rows;
#[path = "session_groove.rs"]
mod session_groove;
#[path = "session_header.rs"]
mod session_header;
#[path = "session_held.rs"]
mod session_held;
#[path = "session_hints.rs"]
mod session_hints;
#[path = "session_history.rs"]
mod session_history;
#[path = "session_instrument_menu.rs"]
mod session_instrument_menu;
#[path = "session_jam.rs"]
mod session_jam;
#[path = "session_jam_learn.rs"]
mod session_jam_learn;
#[path = "session_kit.rs"]
mod session_kit;
#[path = "session_kit_list.rs"]
mod session_kit_list;
#[path = "session_labels.rs"]
mod session_labels;
#[path = "session_lane.rs"]
mod session_lane;
#[path = "session_lfo_popup.rs"]
mod session_lfo_popup;
#[cfg(test)]
#[path = "session_library_file_tests.rs"]
mod session_library_file_tests;
#[path = "session_live_bar.rs"]
mod session_live_bar;
#[path = "session_loop_export.rs"]
mod session_loop_export;
#[path = "session_mcp.rs"]
mod session_mcp;
#[path = "session_mcp_tools.rs"]
mod session_mcp_tools;
#[path = "session_menu_pick.rs"]
mod session_menu_pick;
#[path = "session_menu_search.rs"]
mod session_menu_search;
#[path = "session_mixer.rs"]
mod session_mixer;
#[path = "session_new_demos.rs"]
mod session_new_demos;
#[path = "session_note_tool.rs"]
mod session_note_tool;
#[path = "session_offers.rs"]
mod session_offers;
#[path = "session_open.rs"]
mod session_open;
#[path = "session_opening.rs"]
mod session_opening;
#[path = "session_orbit.rs"]
mod session_orbit;
#[path = "session_output.rs"]
mod session_output;
#[path = "session_overlay.rs"]
mod session_overlay;
#[path = "session_panel.rs"]
mod session_panel;
#[path = "session_panel_dispatch.rs"]
mod session_panel_dispatch;
#[path = "session_panel_edit.rs"]
mod session_panel_edit;
#[path = "session_panel_input.rs"]
mod session_panel_input;
#[path = "session_panel_keys.rs"]
mod session_panel_keys;
#[path = "session_panel_views.rs"]
mod session_panel_views;
#[path = "session_pattern_info.rs"]
mod session_pattern_info;
#[path = "session_pattern_loop.rs"]
mod session_pattern_loop;
#[path = "session_pattern_tags.rs"]
mod session_pattern_tags;
#[path = "session_pedals.rs"]
mod session_pedals;
#[path = "session_perform.rs"]
mod session_perform;
#[path = "session_perform_hold.rs"]
mod session_perform_hold;
#[path = "session_piano.rs"]
mod session_piano;
#[path = "session_playback.rs"]
mod session_playback;
#[path = "session_pointer.rs"]
mod session_pointer;
#[path = "session_prefs.rs"]
mod session_prefs;
#[path = "session_program.rs"]
mod session_program;
#[path = "session_project_files.rs"]
mod session_project_files;
#[path = "session_record.rs"]
mod session_record;
#[path = "session_resume.rs"]
mod session_resume;
#[path = "session_roll.rs"]
mod session_roll;
#[path = "session_roll_bar.rs"]
mod session_roll_bar;
#[path = "session_roll_lane.rs"]
mod session_roll_lane;
#[path = "session_roll_length.rs"]
mod session_roll_length;
#[path = "session_roll_menu.rs"]
mod session_roll_menu;
#[path = "session_roll_move.rs"]
mod session_roll_move;
#[path = "session_roll_zone.rs"]
mod session_roll_zone;
#[path = "session_roll_zone_move.rs"]
mod session_roll_zone_move;
#[path = "session_saving.rs"]
mod session_saving;
#[cfg(test)]
#[path = "session_scenarios.rs"]
mod session_scenarios;
#[path = "session_selection.rs"]
mod session_selection;
#[path = "session_song.rs"]
mod session_song;
#[path = "session_song_arrange.rs"]
mod session_song_arrange;
#[path = "session_song_automation.rs"]
mod session_song_automation;
#[path = "session_song_cards.rs"]
mod session_song_cards;
#[path = "session_song_clip.rs"]
mod session_song_clip;
#[path = "session_song_drag.rs"]
mod session_song_drag;
#[path = "session_song_hills.rs"]
mod session_song_hills;
#[path = "session_song_lasso.rs"]
mod session_song_lasso;
#[path = "session_song_loop.rs"]
mod session_song_loop;
#[path = "session_song_menu.rs"]
mod session_song_menu;
#[path = "session_song_mouse.rs"]
mod session_song_mouse;
#[path = "session_song_panel.rs"]
mod session_song_panel;
#[path = "session_song_shake.rs"]
mod session_song_shake;
#[path = "session_song_value.rs"]
mod session_song_value;
#[cfg(test)]
#[path = "session_song_view_tests.rs"]
mod session_song_view_tests;
#[path = "session_song_zoom.rs"]
mod session_song_zoom;
#[path = "session_sound_assign.rs"]
mod session_sound_assign;
#[path = "session_sound_map.rs"]
mod session_sound_map;
#[path = "session_spin.rs"]
mod session_spin;
#[path = "session_stage.rs"]
mod session_stage;
#[path = "session_start_view.rs"]
mod session_start_view;
#[path = "session_stems.rs"]
mod session_stems;
#[path = "session_stutter.rs"]
mod session_stutter;
#[path = "session_synth.rs"]
mod session_synth;
#[path = "session_synth_fold.rs"]
mod session_synth_fold;
#[path = "session_synth_matrix.rs"]
mod session_synth_matrix;
#[path = "session_synth_presets.rs"]
mod session_synth_presets;
#[path = "session_synth_tags.rs"]
mod session_synth_tags;
#[path = "session_tempo.rs"]
mod session_tempo;
#[path = "session_text_entry.rs"]
mod session_text_entry;
#[path = "session_toast.rs"]
mod session_toast;
#[path = "session_tooltip.rs"]
mod session_tooltip;
#[path = "session_track_list.rs"]
mod session_track_list;
#[path = "session_transport.rs"]
mod session_transport;
#[path = "session_tries.rs"]
mod session_tries;
#[path = "session_types.rs"]
mod session_types;
#[path = "session_update.rs"]
mod session_update;
#[path = "session_upgrade.rs"]
mod session_upgrade;
#[path = "session_user_data.rs"]
mod session_user_data;
#[path = "session_wave_drag.rs"]
mod session_wave_drag;
#[path = "session_workspace.rs"]
mod session_workspace;
#[path = "session_zone.rs"]
mod session_zone;
#[path = "session_zoom.rs"]
mod session_zoom;

pub(crate) use session_files::WavDrop;
pub use session_open::LibrarySource;
pub use session_panel::PanelKey;
pub use session_perform_hold::{Holder, PerformControl};
pub(crate) use session_toast::InputBy;
pub use session_types::{MainEditor, Move, WheelMode, Workspace};

/// The whole UI's state without a window: the library being edited and
/// its history, the kits, the playback, the views' state, and what the
/// program is asked for. The program feeds it input and draws it.
pub struct Session {
    /// What the window shows around the library (`session_chrome.rs`).
    chrome: Chrome,
    /// The cursor, the selected note, the clipboard (`session_selection.rs`).
    selection: Selection,
    /// Where the files go and when (`session_saving.rs`).
    saving: Saving,
    /// The library and its undo history: every edit goes through it.
    editor: Editor,
    /// What the generators read and draw from (`session_generators.rs`).
    generators: Generators,
    /// Root note of the loaded samples that have one (key, MIDI note), for MIDI files.
    roots: Vec<(String, f64)>,
    /// The kits found, with their samples.
    kits: KitSet,
    /// The kit used, in `kits`.
    kit_index: usize,
    /// The library revision the kit used last followed (`Session::follow_kit`).
    kit_revision: Option<u64>,
    /// The kit editor's state (`kit_editor.rs`).
    kit_editor: KitEditor,
    /// The octave the keyboard plays in the kit and synth editors (`session_piano.rs`).
    piano_octave: i8,
    /// The synth presets: those played, the assets' (`synths.rs`).
    synths: Synths,
    /// The pattern shown, in the library.
    pattern_index: usize,
    /// The ids of the patterns shown before, the latest last: where the undo
    /// of a new pattern goes back to.
    patterns_before: Vec<String>,
    /// What is shown under the header.
    workspace: Workspace,
    /// What Space plays (`session_workspace.rs`).
    mode: PlayMode,
    /// Where and how the session plays (`session_transport.rs`).
    transport: Transport,
    /// The song panel's scrolls and what the mouse holds in it.
    song_panel: SongPanel,
    /// The piano roll's view and what the mouse holds in it (`roll_state.rs`).
    roll: RollState,
    /// What offline renders (WAV exports) use; `None` without samples.
    render: Option<RenderSetup>,
    /// The engine and the sound output (`session_playback.rs`).
    playback: Playback,
    /// Startup problems, shown until quit.
    status: Vec<String>,
    /// Outcome of the last action.
    message: String,
    /// The message as last shown, and the toasts on screen (`session_toast.rs`).
    flash: Flash,
    /// What was done so far, shown by a click on the status line.
    action_log: ActionLog,
    /// The assets folder in use.
    assets_dir: Option<PathBuf>,
    /// The demos by style, from the assets (`session_demo_browser.rs`).
    demo_styles: Vec<DemoStyle>,
    /// What the session asks of the program that runs it (`session_program.rs`).
    program: Program,
    /// Tabs and selection of the track and note editors.
    editors: EditorState,
    /// The MIDI clock followed and the MIDI controls' mutes (`session_clock.rs`).
    followed: Followed,
    /// The knobs of a MIDI controller and what they move (`session_controls.rs`).
    controls: ControlMap,
    /// The master bus and the shared returns' settings.
    output_panel: OutputPanel,
    /// The mixer's strips scrolled to, its meter and spectrum (`session_mixer.rs`).
    mixer: Mixer,
    /// The master's spectrum, in the header and the mixer (`session_header.rs`).
    spectrum: SpectrumBars,
    /// The song's automation while it plays: taken back, recorded (`session_automation_live.rs`).
    automation_live: LiveAutomation,
    /// The update check (`session_update.rs`).
    updates: Updates,
    /// The MCP link (`mcp_link.rs`): the calls of `ordrumbox --mcp`.
    mcp: Option<mcp_link::Server>,
    /// The faces, at the sizes they are drawn at (Orbit, the family of a preset).
    crew: FaceCache,
    /// The logo and the DJ, at the heights they are drawn at.
    scaled_images: ScaledCache,
    /// The song panel's ground while the song plays (`song_view/ground_cache.rs`).
    song_ground: RefCell<GroundCache>,
    /// The wheel of chords under the mouse (`session_chords.rs`).
    chords: session_chords::WheelState,
    /// The synth editor's state (`synth_editor.rs`).
    synth_editor: SynthEditor,
    /// Sample analyses of the track editor, by sample path.
    track_analysis: RefCell<HashMap<String, Analysis>>,
}

/// The message of an action on the selected pattern when there is none.
const NO_PATTERN: &str = "no pattern selected";

/// The output of a session that had none: none again.
fn no_output(_: Arc<ordrumbox_engine::SampleBank>, _: Scales, _: SynthPresets) -> crate::audio_output::StartedOutput {
    Err("no audio output given".into())
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").field("pattern_index", &self.pattern_index).finish_non_exhaustive()
    }
}

impl Session {
    /// Show an audio output error reported since the last call; whether there was one.
    pub fn check_audio(&mut self) -> bool {
        let Some(error) = self.playback.take_output_error() else { return false };
        self.message = format!("audio output: {error}");
        true
    }

    /// The program lists the sound devices with `devices`, for Edit > Preferences.
    pub fn offer_devices(&mut self, devices: crate::audio_output::NameList) {
        self.playback.offers_mut().set_devices(devices);
    }

    /// The program lists the MIDI inputs with `ports`, for Edit > Preferences.
    pub fn offer_midi_inputs(&mut self, ports: crate::audio_output::NameList) {
        self.playback.offers_mut().set_midi_inputs(ports);
    }

    /// The program lists the MIDI outputs with `ports`, for Edit > Preferences.
    pub fn offer_midi_outputs(&mut self, ports: crate::audio_output::NameList) {
        self.playback.offers_mut().set_midi_outputs(ports);
    }

    /// The program has a MIDI input open (or has not): its notes are
    /// recorded when recording, and play the pattern's tracks.
    pub fn set_midi_open(&mut self, open: bool) {
        // The pads held are let go elsewhere: their release never comes here.
        self.release_perform(Holder::Midi, None, std::time::Instant::now());
        self.playback.offers_mut().set_midi_open(open);
    }

    /// The MIDI ports and the clock were chosen in Edit > Preferences, the same
    /// ones maybe, since the last call: the program opens those not open yet.
    pub fn take_midi_change(&mut self) -> bool {
        std::mem::take(&mut self.program.midi_changed)
    }

    /// The pattern shown, if the library has one.
    #[must_use]
    pub fn pattern(&self) -> Option<&Pattern> {
        self.editor.library().patterns.get(self.pattern_index)
    }

    /// The kit used.
    fn kit(&self) -> Option<&Kit> {
        self.kits.kits().get(self.kit_index)
    }

    /// Track `t` of the pattern shown.
    fn track(&self, t: usize) -> Option<&Track> {
        self.pattern()?.tracks.get(t)
    }

    /// The name of track `t` of the pattern shown; empty when there is none.
    pub(super) fn track_name(&self, t: usize) -> String {
        self.track(t).map_or_else(String::new, |track| track.name.clone())
    }

    /// How many startup problems the status list holds.
    #[must_use]
    pub fn status_count(&self) -> usize {
        self.status.len()
    }

    /// Say `text` as the outcome of the last action (the message, not the
    /// startup `status`).
    pub fn say(&mut self, text: impl Into<String>) {
        self.message = text.into();
    }

    /// Say `text` after what was said, which stays shown.
    pub fn say_also(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if !self.message.is_empty() {
            self.message.push_str("; ");
        }
        self.message.push_str(text);
    }

    /// What the last action said.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Keep the engine fed and the playing pass current; call every frame
    /// while playing. The next pass of a pattern is built with the new lines
    /// of its tracks in auto mode; they replace the library's
    /// when that pass starts.
    pub fn update(&mut self) {
        // What the library's tags teach, learned again after an edit (the header and menus read it).
        self.generators.learn(&self.editor);
        self.refresh_synths();
        self.follow_kit();
        let region = self.song_loop_region().and_then(|(first, end)| SongLoop::new(step_tick(first), step_tick(end)));
        self.playback.set_song_loop(&self.editor, region);
        self.playback.set_pattern_loop(&self.editor, self.pattern_loop_region());
        self.playback.set_metronome(&self.editor, self.transport.is_metronome_on);
        self.update_live_automation();
        let midi_open = self.playback.offers().is_midi_open();
        self.playback.set_live_midi(midi_open);
        self.playback
            .update(&mut self.editor, self.pattern_index, |editor, p, pass| self.generators.auto_loop(editor, p, pass));
        self.follow_song_pattern();
        self.report_clock_tempo();
    }
}
