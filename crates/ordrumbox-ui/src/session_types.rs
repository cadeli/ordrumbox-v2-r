//! The small types the session's modules share: what the window shows, and the keys it reads.

/// What the main editor (top-left) shows under the header. The kit editor
/// opens over any of them; the track editor (right) stays beside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Workspace {
    Grid,
    /// The piano roll (F4): the track editor's track.
    PianoRoll,
    /// The song panel (F3): the song, what plays in song mode.
    Song,
    /// The synth editor (F6): the track editor's track's preset.
    Synth,
    /// The mixer (F12): every track's level, pan and sends, the shared
    /// returns and the master bus.
    Mixer,
    /// Orbit (Ctrl+2): the pattern on a record, a ring a track.
    Orbit,
    /// The stage (Ctrl+6): the tracks placed by their pan and volume, over
    /// JAM (Ctrl+J), its drawer of pads, when it is open.
    Stage,
}

/// The editor in the main place (top-left): the kit editor when open, over
/// the workspace, else the workspace's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainEditor {
    Kit,
    Grid,
    PianoRoll,
    Song,
    Synth,
    Mixer,
    Orbit,
    Stage,
}

impl MainEditor {
    /// The editor shown in `workspace`, the kit editor open or not.
    #[must_use]
    pub const fn of(workspace: Workspace, is_kit_editor_open: bool) -> Self {
        if is_kit_editor_open {
            return Self::Kit;
        }
        match workspace {
            Workspace::Grid => Self::Grid,
            Workspace::PianoRoll => Self::PianoRoll,
            Workspace::Song => Self::Song,
            Workspace::Synth => Self::Synth,
            Workspace::Mixer => Self::Mixer,
            Workspace::Orbit => Self::Orbit,
            Workspace::Stage => Self::Stage,
        }
    }
}

impl Workspace {
    /// Every view, in the order of the header's view buttons.
    pub const ALL: [Self; 7] =
        [Self::Grid, Self::Orbit, Self::PianoRoll, Self::Song, Self::Synth, Self::Mixer, Self::Stage];
}

/// A direction (arrow key).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
}

/// What the wheel does over the grid or the piano roll, from the keys held:
/// Ctrl zooms the beats around the pointer, Shift scrolls them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelMode {
    /// The view's own scroll (the piano roll's keyboard; none for the grid).
    Plain,
    Zoom,
    Scroll,
}
