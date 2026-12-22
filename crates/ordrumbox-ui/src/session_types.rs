//! The small types the session's modules share: what the window shows, and the keys it reads.

use crate::edge::Edge;
use crate::panel::Step;
use crate::view::{ModalHit, Press};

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
    /// Orbit (Ctrl+8): the pattern on a record, a ring a track.
    Orbit,
    /// The stage (Ctrl+9): the tracks placed by their pan and volume.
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

/// What the mode switch chose, and Space plays: the selected pattern, in a
/// loop, or the selected song. Only the mode buttons change it; the views
/// leave it as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayMode {
    Pattern,
    Song,
}

impl PlayMode {
    /// Both modes, in the order of the switch.
    pub const ALL: [Self; 2] = [Self::Pattern, Self::Song];

    /// Its label on the mode switch: what the window edits and plays. The
    /// mode chosen is also the badge at the right end of the PLAY card's band:
    /// what PLAY, Space, BPM and REC act on, whatever the view.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pattern => "PATT",
            Self::Song => "SONG",
        }
    }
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

/// Keys a panel over the window reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKey {
    Escape,
    Enter,
    /// Backspace: the parent folder.
    Back,
    Move(isize),
    /// ← / →: the value of a setting, the one before or after.
    Side(Step),
    /// Home / End.
    Edge(Edge),
    /// A character typed.
    Letter(char),
}

/// What a key or a click does in a modal of `settings` rows of controls,
/// then two buttons: Cancel, and the one that runs the modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RowKey {
    Close,
    /// The row to focus.
    Row(usize),
    /// The focused setting moved.
    Change(Press),
    Run,
    Ignored,
}

impl RowKey {
    /// What pressing control `index` does.
    const fn pressed(index: usize, press: Press, settings: usize) -> Self {
        if index < settings {
            Self::Change(press)
        } else if index == settings {
            Self::Close
        } else {
            Self::Run
        }
    }

    /// What a click that lands as `hit` does: the control it is on, which
    /// takes the focus, and what it does.
    pub(super) const fn from_hit(hit: ModalHit, settings: usize) -> (Option<usize>, Self) {
        match hit {
            ModalHit::Outside => (None, Self::Close),
            ModalHit::Inside => (None, Self::Ignored),
            ModalHit::Control { index, press } => (Some(index), Self::pressed(index, press, settings)),
        }
    }

    /// The key or click on `draft`, whose focus `row` gives, `focus` focused
    /// first: the focus moved, or a setting moved by `change`. What is left
    /// for the session to do: [`Self::Close`], [`Self::Run`] or nothing.
    pub(super) fn apply<D>(
        self,
        focus: Option<usize>,
        draft: &mut D,
        row: fn(&mut D) -> &mut usize,
        change: fn(&mut D, Press),
    ) -> Self {
        if let Some(focus) = focus {
            *row(draft) = focus;
        }
        match self {
            Self::Row(to) => *row(draft) = to,
            Self::Change(press) => change(draft, press),
            Self::Close | Self::Run => return self,
            Self::Ignored => {}
        }
        Self::Ignored
    }
}

impl OverlayKey {
    /// What the key does in a modal of `settings` rows then its two buttons,
    /// `row` focused: ← → move a setting, or go from one button to the other.
    pub(super) fn row_key(self, row: usize, settings: usize) -> RowKey {
        let last = settings + 1;
        match self {
            Self::Escape => RowKey::Close,
            Self::Move(delta) => RowKey::Row(row.saturating_add_signed(delta).min(last)),
            Self::Edge(edge) => RowKey::Row(edge.index_in(last + 1)),
            Self::Side(step) if row < settings => RowKey::Change(Press::Step(step)),
            Self::Side(Step::Previous) => RowKey::Row(settings),
            Self::Side(Step::Next) => RowKey::Row(last),
            Self::Enter => RowKey::pressed(row, Press::Activate, settings),
            Self::Back | Self::Letter(_) => RowKey::Ignored,
        }
    }
}
