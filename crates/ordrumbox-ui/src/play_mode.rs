//! What the program plays and edits: a pattern or a song.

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

    /// Its label on the mode switch: what the window edits and plays. It is
    /// also the badge at the right end of the PLAY card's band, for what is
    /// heard, else for the mode chosen: what PLAY, Space, BPM and REC act on.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pattern => "PATT",
            Self::Song => "SONG",
        }
    }
}
