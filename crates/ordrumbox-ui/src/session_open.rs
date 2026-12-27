//! Opening the session: its library and assets found, its first state built.

use super::session_chords::WheelState;
use super::session_chrome::Chrome;
use super::session_clock::Followed;
use super::session_generators::Generators;
use super::session_kit::KitEditor;
use super::session_playback::Playback;
use super::session_program::Program;
use super::session_resume::is_first_start;
use super::session_saving::Saving;
use super::session_selection::Selection;
use super::session_synth_presets::Synths;
use super::session_toast::Flash;
use super::session_transport::Transport;
use super::session_types::Workspace;
use super::{
    Session, session_mixer, session_output, session_roll, session_song_panel, session_synth, session_synth_presets,
    session_update,
};
use crate::action_log::ActionLog;
use crate::audio_output::{DEVICE_KEY, StartOutput, device_issue};
use crate::editors::EditorState;
use crate::kits::KitSet;
use crate::play_mode::PlayMode;
use crate::{assets, store};
use ordrumbox_core::wording::count_label;
use ordrumbox_core::{Library, Scales, issues_line, json};
use ordrumbox_engine::{SampleBank, SynthPresets};
use ordrumbox_logic::Editor;
use std::path::PathBuf;
use std::sync::Arc;

/// Where a session's library comes from, and where its edits go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibrarySource {
    /// The user's `library.json` (else the starter library), saved a moment after each edit.
    UserFile,
    /// A library given as text (the starter library when it cannot be
    /// parsed), held in memory: never saved to a file, and no file of the
    /// user data folder read or written (settings, kits, samples, synth
    /// presets, projects, exports). For tests and tools,
    /// which read it back with [`Session::library_text`].
    Text(String),
}

/// The files of the user data folder a session reads and writes, and where
/// it saves projects and exports. A library held in memory has none: it
/// touches no file of the user's.
#[derive(Debug, Default)]
struct UserFiles {
    settings: Option<PathBuf>,
    kits: Option<PathBuf>,
    samples: Option<PathBuf>,
    synths: Option<PathBuf>,
    projects: Option<PathBuf>,
    exports: Option<PathBuf>,
}

impl UserFiles {
    /// The files of `source`: those of the user data folder for the user's
    /// library, none for a library held in memory.
    fn of(source: &LibrarySource) -> Self {
        match source {
            LibrarySource::UserFile => Self {
                settings: store::settings_path(),
                kits: store::kits_path(),
                samples: store::samples_dir(),
                synths: store::saved_synths_path(),
                projects: store::projects_dir(),
                exports: store::exports_dir(),
            },
            LibrarySource::Text(_) => Self::default(),
        }
    }
}

/// A library opened at start.
#[derive(Debug)]
pub(super) struct Opened {
    pub(super) library: Library,
    /// The file edits are saved to; `None`: not saved.
    pub(super) file: Option<PathBuf>,
    /// The library was read from that file (else it is written at the first edit).
    pub(super) is_on_disk: bool,
    /// The message to show.
    pub(super) message: String,
    /// The library is the starter library (its repairs are those of the assets' file).
    pub(super) is_starter: bool,
}

impl Opened {
    /// `library`, not saved to any file.
    fn unsaved(library: Library, message: &str) -> Self {
        Self { library, file: None, is_on_disk: false, message: message.to_owned(), is_starter: false }
    }

    /// The starter library, not saved to any file.
    fn starter(library: Library, message: &str) -> Self {
        Self { is_starter: true, ..Self::unsaved(library, message) }
    }
}

/// The root note of each sample of `bank` that has one (key, MIDI note), for MIDI files.
pub(super) fn root_notes(bank: &SampleBank) -> Vec<(String, f64)> {
    bank.samples().iter().filter_map(|s| Some((s.sample.key.clone()?, s.sample.root_midi?))).collect()
}

/// The message of the starter library when no file keeps its edits.
const STARTER_NOT_SAVED: &str = "starter library: edits are not saved";

impl Session {
    /// The session at start: the assets, the kits, and the library from
    /// `source` (the user's file, or a text for the tests).
    pub fn load(start_output: StartOutput, source: LibrarySource) -> Self {
        let Some(dir) = assets::find() else { return Self::without_assets() };
        let user = UserFiles::of(&source);
        let has_user_files = source == LibrarySource::UserFile;
        let assets = match assets::load(&dir, user.kits.clone(), user.samples.clone()) {
            Ok(assets) => assets,
            Err(e) => return Self::new(Library::default(), KitSet::empty(), vec![e]),
        };
        let mut status = loading_status(&assets);

        let Opened { mut library, file: library_path, is_on_disk, message, is_starter } = match source {
            LibrarySource::UserFile => {
                if let Some(problem) = store::location_problem() {
                    status.push(format!("{problem}: File > Change user data folder"));
                }
                Self::open_library(store::path(), assets.library, &mut status)
            }
            LibrarySource::Text(text) => Self::open_text_library(&text, assets.library, &mut status),
        };
        if is_starter {
            status.extend(assets.report.summary(assets::LIBRARY));
        }

        if let Some(e) = &assets.kits_error {
            status.push(format!("kits.json not loaded, kit edits not saved: {e}"));
        }
        let kits_file = if assets.kits_error.is_none() { user.kits } else { None };
        let kits = KitSet::new(assets.kits, &assets.bank, Some(assets.sources.clone()), kits_file, user.samples);
        // A library saved before the synth presets were saved with it takes
        // those of the presets file.
        if library.synths.is_none() {
            library.synths = Self::read_user_synths(user.synths, &assets.synths, &mut status);
        }
        let synths = session_synth_presets::merged_synths(library.synths.as_ref(), &assets.synths);
        let mut session = Self::new(library, kits, status);
        let is_first_start = is_first_start(user.settings.as_deref());
        session.saving.set_start(user.projects, user.exports, is_first_start);
        session.saving.set_library_file(library_path, is_on_disk);
        session.saving.has_user_files = has_user_files;
        session.synths = Synths::new(synths.clone(), assets.synths, session.editor.revision());
        session.generators.set_sources(assets.scales.clone(), assets.styles.clone());
        session.assets_dir = Some(dir);
        session.demo_styles = assets.demos;
        session.roots = root_notes(&assets.bank);
        session.message = message;
        session.attach_sound(assets.bank, assets.scales, synths, start_output);
        session.open_settings(user.settings);
        session.status.extend(session.saving.setting(DEVICE_KEY).as_ref().and_then(device_issue));
        session.load_master();
        session.load_update_settings();
        session.load_color_scheme();
        session.load_controls();
        session.load_zoom();
        session.load_resume();
        session
    }

    /// Read the settings file at `path` once, for each section to take its
    /// own; the settings changed are saved there. A file that cannot be read
    /// is a status line, and its settings are left at their defaults.
    pub(super) fn open_settings(&mut self, path: Option<PathBuf>) {
        self.saving.settings = match path.as_deref().map(store::load_settings) {
            None => Some(json::Object::new()),
            Some(Ok(settings)) => Some(settings),
            Some(Err(e)) => {
                self.status.push(format!("settings.json not loaded: {e}"));
                None
            }
        };
        self.saving.settings_file = path;
    }

    /// The session of a program that found no assets folder: an empty
    /// library, and what was searched.
    fn without_assets() -> Self {
        let (dirs, errors) = assets::candidates();
        let searched: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
        let mut status = vec![
            format!(
                "assets folder not found: copy this repository's assets folder next to the program, or set {}",
                assets::ENV_VAR
            ),
            format!("searched: {}", searched.join(", ")),
        ];
        status.extend(errors.iter().map(|e| format!("not searched: {e}")));
        Self::new(Library::default(), KitSet::empty(), status)
    }

    /// The sound output on `bank`, and the offline renders' setup (none
    /// without a sample); a failure to start is a status line.
    fn attach_sound(&mut self, bank: SampleBank, scales: Scales, synths: SynthPresets, mut start_output: StartOutput) {
        let bank = Arc::new(bank);
        let kit = self.kits.kits().first().map(|k| k.name.clone()).unwrap_or_default();
        self.render = self.render_setup(&bank, kit);
        match start_output(bank, scales, synths) {
            Ok((output, controller)) => self.playback = Playback::new(output, controller),
            Err(e) => self.status.push(format!("no sound: {e}")),
        }
        self.playback.keep_start_output(start_output);
    }

    /// The library to start with: the user's file at `path` when there is
    /// one, else `starter`, written to that file at the first edit (no file: the
    /// reason pushed on `status`).
    pub(super) fn open_library(path: Option<PathBuf>, starter: Library, status: &mut Vec<String>) -> Opened {
        let Some(path) = path else {
            status.push("no user data folder: edits are not saved".into());
            return Opened::starter(starter, STARTER_NOT_SAVED);
        };
        match store::load(&path) {
            Ok(Some((saved, report))) => {
                status.extend(report.summary(&path.display().to_string()));
                Opened {
                    library: saved,
                    file: Some(path),
                    is_on_disk: true,
                    message: "library loaded".into(),
                    is_starter: false,
                }
            }
            Ok(None) => Opened {
                file: Some(path),
                ..Opened::starter(starter, "your library starts as a copy of the starter library: edits are saved")
            },
            Err(e) => {
                status.push(format!("library not loaded, not saved over: {e}"));
                Opened::starter(starter, STARTER_NOT_SAVED)
            }
        }
    }

    /// The library of `text`, else `starter`; no file to save to.
    pub(super) fn open_text_library(text: &str, starter: Library, status: &mut Vec<String>) -> Opened {
        match Library::parse(text) {
            Ok((library, report)) => {
                status.extend(report.summary("library given"));
                Opened::unsaved(library, "library given, not saved")
            }
            Err(e) => {
                status.push(format!("library given not loaded: {e}"));
                Opened::starter(starter, STARTER_NOT_SAVED)
            }
        }
    }

    /// Changes made to the library so far: compare to know whether it changed.
    pub(crate) fn library_revision(&self) -> u64 {
        self.editor.revision()
    }

    /// The library's file text, with the synth presets saved with it.
    pub fn library_text(&self) -> String {
        self.editor.library().to_file_text()
    }

    /// A session of `library` with no kit.
    #[cfg(test)]
    pub(crate) fn for_tests(library: Library) -> Self {
        Self::new(library, KitSet::empty(), Vec::new())
    }

    /// A session of `library` playing `kits`, its start's `status` shown.
    pub(super) fn new(library: Library, kits: KitSet, status: Vec<String>) -> Self {
        Self {
            editor: Editor::new(library),
            generators: Generators::default(),
            roots: Vec::new(),
            kits,
            kit_index: 0,
            kit_revision: None,
            kit_editor: KitEditor::default(),
            piano_octave: 0,
            synths: session_synth_presets::Synths::default(),
            pattern_index: 0,
            patterns_before: Vec::new(),
            workspace: Workspace::Grid,
            mode: PlayMode::Pattern,
            transport: Transport::default(),
            song_panel: session_song_panel::SongPanel::default(),
            roll: session_roll::RollState::default(),
            render: None,
            playback: Playback::default(),
            selection: Selection::default(),
            saving: Saving::default(),
            chrome: Chrome::default(),
            status,
            message: String::new(),
            flash: Flash::default(),
            action_log: ActionLog::default(),
            assets_dir: None,
            demo_styles: Vec::new(),
            program: Program::default(),
            editors: EditorState::default(),
            followed: Followed::default(),
            controls: ordrumbox_engine::ControlMap::new(),
            output_panel: session_output::OutputPanel::default(),
            mixer: session_mixer::Mixer::default(),
            spectrum: crate::spectrum_bars::SpectrumBars::default(),
            automation_live: Default::default(),
            updates: session_update::Updates::default(),
            mcp: None,
            crew: crate::image::FaceCache::default(),
            scaled_images: crate::image::ScaledCache::default(),
            song_ground: std::cell::RefCell::default(),
            chords: WheelState::default(),
            synth_editor: session_synth::SynthEditor::new(),
            track_analysis: std::cell::RefCell::default(),
        }
    }
}

/// What the loaded assets say went wrong, a status line each.
fn loading_status(assets: &assets::Assets) -> Vec<String> {
    let mut status: Vec<String> = assets.errors.iter().map(|e| format!("not loaded: {e}")).collect();
    // A line a file: each line takes a band of the window.
    status.extend(issues_line("synth_presets.json", &assets.synth_issues));
    status.extend(issues_line("scales.json", &assets.scale_issues));
    status.extend(issues_line("styles.json", &assets.style_issues));
    for (source, kit_issues) in &assets.kit_issues {
        if let Some(first) = kit_issues.first() {
            status.push(format!("{source}: {} skipped, first: {}: {}", kit_issues.len(), first.at, first.message));
        }
    }
    if let Some(first) = assets.sample_errors.first() {
        status.push(format!("{} not loaded, first: {first}", count_label(assets.sample_errors.len(), "sample")));
    }
    status
}
