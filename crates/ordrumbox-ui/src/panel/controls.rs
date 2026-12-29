//! The controls of the views that are not panels of settings (the family of a
//! preset, Orbit, the map of sounds, the synth editor's head), as an
//! [`Id`](super::Id) names them.

use super::Step;

/// A control of the LFO popup, but for those of its LFO.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LfoControl {
    /// Its ground, which keeps the clicks from what is under it.
    Ground,
    Close,
    /// The setting's value, typed.
    Value,
    /// The value back to its default, copied, or pasted.
    Default,
    Copy,
    Paste,
}

/// A control of the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BreedControl {
    /// The preset itself: heard.
    Parent,
    /// A child, by its place: heard under the mouse, the parent once clicked.
    Child(u8),
    /// How far the children go from their parent.
    Strangeness,
    /// The other parent.
    Other,
    /// No other parent.
    NoOther,
    /// Eight other children.
    Again,
    /// The preset kept under a name of its own.
    Save,
}

/// A control of Orbit that is no setting of a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrbitControl {
    /// The DJ in the middle: plays or stops.
    Play,
    /// The beats before, or after, those of the turn shown.
    Turn(Step),
}

/// What the stage shows of the tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StageFace {
    /// Where each one stands, over the pads.
    #[default]
    Tracks,
    /// The effects of the one edited.
    Pedals,
}

impl StageFace {
    pub const ALL: [Self; 2] = [Self::Tracks, Self::Pedals];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tracks => "STAGE",
            Self::Pedals => "PEDALS",
        }
    }
}

/// A control of the stage or of JAM that is none of the header's or the live bar's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JamControl {
    /// A tab of the switch between the stage and the pedals.
    Face(StageFace),
    /// The name of a track on the stage: muted, or heard again.
    Track(usize),
    /// The MIDI button: a control clicked is bound to a controller.
    Learn,
    /// The value of the surface's filter, and that of its echo.
    Filter,
    Echo,
}

/// A control of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapControl {
    /// The map in the place of the kit's table, or back.
    Toggle,
    PreviousTrack,
    NextTrack,
    /// The sounds after those shown.
    More,
    /// A sound, by its place on the page: heard under the mouse, the track's once clicked.
    Sound(u8),
}

/// A button of the synth editor's head: those of the preset bar, and the
/// one that gives the preset to the track edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SynthButton {
    Delete,
    New,
    Duplicate,
    Revert,
    Tags,
    Export,
    Import,
    /// Opens the list of the cards, to fold or unfold one.
    Cards,
    /// Shows the preset's children in the place of the cards, to breed a sound.
    Breed,
    /// Puts the track editor's track on the preset shown.
    Use,
}
