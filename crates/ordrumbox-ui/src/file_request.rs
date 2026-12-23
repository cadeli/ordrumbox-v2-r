//! A file or folder asked of the program's own dialog (the system's), in
//! place of the file picker drawn in the window.

use std::path::{Path, PathBuf};

use ordrumbox_logic::midi;

/// What the picked file is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    ImportMidi,
    AddSample,
    ReplaceSample,
    /// The track editor's load button: the track's sample replaced.
    ReplaceTrackSample,
    LoadMapping,
    /// A folder, not a file.
    ImportFolder,
    /// A project file (`.odbox`, `.json`), the song panel's Import.
    ImportProject,
    /// A song file (`.odbox`, File > Export song): its song added to the project.
    ImportSong,
    /// Synth presets (`.json`), the synth editor's Import.
    ImportSynth,
    /// A library file (`.json`), File > Import library.
    ImportLibrary,
    /// A backup's folder, File > Restore user data.
    RestoreUserData,
    /// The folder to use as the user data folder.
    UserFolder,
    /// A folder to write a file to.
    Export(Export),
}

/// What is written to the folder picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Export {
    PatternWav,
    SongWav,
    /// Each track of the pattern as a WAV, in a folder of its own made in the folder picked.
    PatternStems,
    /// Each track of the song as a WAV, in a folder of its own made in the folder picked.
    SongStems,
    PatternMidi,
    SongMidi,
    PatternJson,
    /// The selected song alone, with its patterns and the synth presets they play.
    Song,
    /// The project (Save project as).
    Project,
    Synths,
    KitMapping,
    /// The kit with its samples, in a folder of its own made in the folder picked.
    KitFolder,
    Library,
    /// The user's files, in a folder of their own made in the folder picked.
    UserData,
}

impl Export {
    /// What is written is one file, not a folder made in the folder picked.
    pub(crate) fn writes_file(self) -> bool {
        !matches!(self, Self::PatternStems | Self::SongStems | Self::KitFolder | Self::UserData)
    }
}

impl Purpose {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::ImportMidi => "Import MIDI file",
            Self::AddSample => "Add sample to the kit",
            Self::ReplaceSample => "Replace the selected sample",
            Self::ReplaceTrackSample => "Replace the track's sample",
            Self::LoadMapping => "Load kit mapping",
            Self::ImportFolder => "Import folder as kit",
            Self::ImportProject => "Import project (replaces all)",
            Self::ImportSong => "Import song into the project",
            Self::ImportSynth => "Import synth presets",
            Self::ImportLibrary => "Import library",
            Self::RestoreUserData => "Restore user data from a backup folder",
            Self::UserFolder => "Use as the user data folder",
            Self::Export(Export::PatternWav) => "Export pattern as WAV to folder",
            Self::Export(Export::SongWav) => "Export song as WAV to folder",
            Self::Export(Export::PatternStems) => "Export pattern stems to folder",
            Self::Export(Export::SongStems) => "Export song stems to folder",
            Self::Export(Export::PatternMidi) => "Export pattern as MIDI to folder",
            Self::Export(Export::SongMidi) => "Export song as MIDI to folder",
            Self::Export(Export::PatternJson) => "Export pattern as JSON to folder",
            Self::Export(Export::Song) => "Export the selected song to folder",
            Self::Export(Export::Project) => "Save project to folder",
            Self::Export(Export::Synths) => "Export synth presets to folder",
            Self::Export(Export::KitMapping) => "Export kit mapping to folder",
            Self::Export(Export::KitFolder) => "Export kit with its samples to folder",
            Self::Export(Export::Library) => "Export library to folder",
            Self::Export(Export::UserData) => "Back up user data to folder",
        }
    }

    /// The pick is a folder, not a file.
    pub(crate) fn picks_folder(self) -> bool {
        matches!(self, Self::ImportFolder | Self::RestoreUserData | Self::UserFolder | Self::Export(_))
    }

    /// File extensions shown (lowercase); none for a folder.
    pub(crate) fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::ImportMidi => &midi::EXTENSIONS,
            Self::AddSample | Self::ReplaceSample | Self::ReplaceTrackSample => &["wav"],
            Self::LoadMapping => &["json"],
            Self::ImportFolder | Self::RestoreUserData | Self::UserFolder | Self::Export(_) => &[],
            Self::ImportProject | Self::ImportSong => &["odbox", "json"],
            Self::ImportSynth | Self::ImportLibrary => &["json"],
        }
    }
}

/// What the dialog asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileKind {
    /// An existing file, one of these extensions (lowercase).
    Open(&'static [&'static str]),
    /// An existing folder.
    Folder,
    /// A file to write, offered under this name.
    Save(String),
}

/// What the answer of a dialog applies to: what was selected when it opened,
/// by name, whatever is selected or moved before the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FileTarget {
    /// Nothing selected matters: the whole library, presets, something new.
    Whole,
    /// The pattern of this id.
    Pattern(String),
    /// The song of this id.
    Song(String),
    /// The kit of this name.
    Kit(String),
    /// A sample of the kit of this name: its place, and its file.
    Sample { kit: String, sample: usize, path: String },
}

/// A dialog the program is asked to show: [`Session::take_file_request`]
/// gives it, [`Session::file_chosen`] takes the answer.
///
/// [`Session::take_file_request`]: crate::Session::take_file_request
/// [`Session::file_chosen`]: crate::Session::file_chosen
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRequest {
    purpose: Purpose,
    /// Boxed: a request is moved about, its names are read once.
    target: Box<FileTarget>,
    start: Option<PathBuf>,
    kind: FileKind,
}

impl FileRequest {
    /// A request for `purpose` on `target`, the dialog opening in `start`; `file_name` is
    /// what an export of a single file is called.
    pub(crate) fn new(purpose: Purpose, target: FileTarget, start: Option<&Path>, file_name: Option<String>) -> Self {
        let kind = match (purpose, file_name) {
            (Purpose::Export(export), Some(name)) if export.writes_file() => FileKind::Save(name),
            _ if purpose.picks_folder() => FileKind::Folder,
            _ => FileKind::Open(purpose.extensions()),
        };
        Self { purpose, target: Box::new(target), start: start.filter(|d| d.is_dir()).map(Path::to_path_buf), kind }
    }

    pub(crate) fn purpose(&self) -> Purpose {
        self.purpose
    }

    /// What the answer applies to.
    pub(crate) fn target(&self) -> &FileTarget {
        &self.target
    }

    pub fn title(&self) -> &'static str {
        self.purpose.title()
    }

    /// The folder to open in.
    pub fn start(&self) -> Option<&Path> {
        self.start.as_deref()
    }

    pub fn kind(&self) -> &FileKind {
        &self.kind
    }

    /// The export this writes to the file picked, as it is named in full.
    pub(crate) fn export_to_file(&self) -> Option<Export> {
        match (self.purpose, &self.kind) {
            (Purpose::Export(export), FileKind::Save(_)) => Some(export),
            _ => None,
        }
    }
}
