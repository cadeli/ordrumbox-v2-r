//! The switches of a track: the four boxes left of its name in the grid, and
//! its mute and solo as the views show them.

use crate::font;

/// A track's mute and solo switches, as shown or as taken back from their lanes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MuteSolo {
    pub mute: bool,
    pub solo: bool,
}

/// The four switch boxes left of a track's name: mute and solo, and under
/// them auto and lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackBox {
    Mute,
    Solo,
    Auto,
    Lock,
}

impl TrackBox {
    pub const ALL: [Self; 4] = [Self::Mute, Self::Solo, Self::Auto, Self::Lock];

    /// Its column (0 left) and line (0 top) in the block of four.
    #[must_use]
    pub const fn place(self) -> (i32, i32) {
        match self {
            Self::Mute => (0, 0),
            Self::Solo => (1, 0),
            Self::Auto => (0, 1),
            Self::Lock => (1, 1),
        }
    }

    /// What it shows: a letter only where that letter is the key of the box
    /// (M, S), a symbol where the box has no key.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mute => "M",
            Self::Solo => "S",
            Self::Auto => font::AUTO_MODE,
            Self::Lock => font::LOCKED,
        }
    }
}
