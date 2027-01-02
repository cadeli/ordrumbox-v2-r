//! The tabs and view buttons an [`Id`](super::Id) names: which page of an
//! editor, or which view, a click shows.

use crate::command::Command;

/// A main tab of the track editor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum EditorTab {
    #[default]
    Fx,
    Sound,
    Lfo,
    Loop,
    Chords,
    Generate,
}

impl EditorTab {
    /// The tabs, left to right.
    pub const ALL: [Self; 6] = [Self::Fx, Self::Sound, Self::Lfo, Self::Loop, Self::Chords, Self::Generate];

    /// The tab's label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fx => "FX",
            Self::Sound => "Sound",
            Self::Lfo => "LFO",
            Self::Loop => "Loop",
            Self::Chords => "Chords",
            Self::Generate => "Generate",
        }
    }
}

/// A sub-tab of the Generate tab's Advanced settings. Out of auto mode,
/// Groovy's slot is labelled Manual and Engine has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum GenerationTab {
    #[default]
    Groovy,
    Engine,
    /// A drum track's compose settings (only shown for one).
    Compose,
}

impl GenerationTab {
    /// The sub-tabs, left to right.
    pub const ALL: [Self; 3] = [Self::Groovy, Self::Engine, Self::Compose];
}

/// A view button of the header: a view of the main editor, or the kit
/// editor, which it toggles over the main editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewButton {
    Grid,
    Orbit,
    PianoRoll,
    Synth,
    Mixer,
    Stage,
    Kit,
    /// The song panel, shown without choosing the song mode (`toggle_song_view`).
    Song,
}

impl ViewButton {
    /// The buttons, row by row, as `view::HeaderControls::views` places them,
    /// the View menu lists them and Ctrl+1 to Ctrl+8 show them.
    pub const ALL: [Self; 8] =
        [Self::Grid, Self::Orbit, Self::PianoRoll, Self::Synth, Self::Mixer, Self::Stage, Self::Kit, Self::Song];

    /// The command that shows it, as its key and its menu line do.
    #[must_use]
    pub const fn command(self) -> Command {
        match self {
            Self::Grid => Command::Grid,
            Self::Orbit => Command::Orbit,
            Self::PianoRoll => Command::PianoRoll,
            Self::Synth => Command::SynthEditor,
            Self::Mixer => Command::Mixer,
            Self::Stage => Command::Stage,
            Self::Kit => Command::KitEditor,
            Self::Song => Command::SongView,
        }
    }

    /// The button's label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Grid => "GRID",
            Self::Orbit => "ORBIT",
            Self::PianoRoll => "ROLL",
            Self::Song => "SONG",
            Self::Synth => "SYNTH",
            Self::Mixer => "MIX",
            Self::Stage => "STAGE",
            Self::Kit => "KIT",
        }
    }

    /// The name of the view in `settings.json`.
    #[must_use]
    pub const fn setting(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Orbit => "orbit",
            Self::PianoRoll => "pianoRoll",
            Self::Synth => "synth",
            Self::Mixer => "mixer",
            Self::Stage => "stage",
            Self::Kit => "kit",
            Self::Song => "song",
        }
    }

    /// The view named `name` in `settings.json`.
    #[must_use]
    pub fn from_setting(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|view| view.setting() == name)
    }
}
