//! The two switches of a track or of a song's row: mute and solo.

use crate::Track;
use crate::automation::AutomationTarget;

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
