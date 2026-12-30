//! The two switches of a track or of a song's row: mute and solo.

use crate::Track;
use crate::automation::AutomationTarget;

/// Whether what is muted (or not) and soloed (or not) is silent, one of its
/// kind soloed or none: while there is a solo only the soloed play, muted or
/// not; else all but the muted. The rule of tracks and of rows, for what
/// plays, what is exported and what the views show.
#[must_use]
pub const fn is_silenced(is_muted: bool, is_soloed: bool, is_any_soloed: bool) -> bool {
    if is_any_soloed { !is_soloed } else { is_muted }
}

/// A switch of a track (that an automation lane can set) or of a song's row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Switch {
    Mute,
    Solo,
}

impl Switch {
    /// The automation lane's control it is.
    #[must_use]
    pub const fn target(self) -> AutomationTarget {
        match self {
            Self::Mute => AutomationTarget::Mute,
            Self::Solo => AutomationTarget::Solo,
        }
    }

    /// Whether this switch of `track` is on.
    #[must_use]
    pub const fn is_on(self, track: &Track) -> bool {
        match self {
            Self::Mute => track.mute,
            Self::Solo => track.solo,
        }
    }
}
