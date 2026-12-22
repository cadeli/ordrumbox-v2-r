//! The tabs and view buttons an [`Id`](super::Id) names: which page of an
//! editor, or which view, a click shows.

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
    /// The song panel, shown without choosing the song mode (`toggle_song_view`).
    Song,
    Synth,
    Mixer,
    Stage,
    Kit,
}

impl ViewButton {
    /// The buttons, left to right, as `view::HeaderControls::views` places them.
    pub const ALL: [Self; 8] =
        [Self::Grid, Self::Orbit, Self::PianoRoll, Self::Song, Self::Synth, Self::Mixer, Self::Stage, Self::Kit];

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
}
