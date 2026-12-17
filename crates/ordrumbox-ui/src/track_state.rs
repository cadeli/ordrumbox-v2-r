//! What may change a track's notes as the pattern plays: nothing but the
//! user (manual), Evolve too (auto), or nothing at all (locked). The two
//! flags of the files, `autoMode` and `composeLock`, seen as one state.

use ordrumbox_core::Track;

/// The files' keys of the two flags.
const AUTO_KEY: &str = "autoMode";
const LOCK_KEY: &str = "composeLock";

/// A track's state, as its Auto and Lock switches show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackState {
    /// Generation and Perform may change it; Evolve leaves it.
    Manual,
    /// Evolve writes it a new line every loop.
    Auto,
    /// Nothing changes it: no generation, no Evolve, no Perform.
    Locked,
}

impl TrackState {
    /// The state of `track`: a lock wins over auto mode, as the generators read them.
    #[must_use]
    pub fn of(track: &Track) -> Self {
        if track.compose_lock {
            Self::Locked
        } else if track.auto_mode {
            Self::Auto
        } else {
            Self::Manual
        }
    }

    /// Its name in the undo history and messages.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Auto => "Evolve",
            Self::Locked => "Lock",
        }
    }

    /// The flags that put a track in this state.
    #[must_use]
    pub const fn flags(self) -> [(&'static str, bool); 2] {
        [(AUTO_KEY, matches!(self, Self::Auto)), (LOCK_KEY, matches!(self, Self::Locked))]
    }

    /// The state whose switch is the flag `key`, if it is one of the two.
    #[must_use]
    pub fn of_switch(key: &str) -> Option<Self> {
        match key {
            AUTO_KEY => Some(Self::Auto),
            LOCK_KEY => Some(Self::Locked),
            _ => None,
        }
    }

    /// The state a click on the switch of `self` leaves `current` in: `self`,
    /// or manual when it is in it already.
    #[must_use]
    pub fn toggled_from(self, current: Self) -> Self {
        if current == self { Self::Manual } else { self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_and_lock_exclude_each_other() {
        let mut track = Track::new("KICK", 4, 4);
        assert_eq!(TrackState::of(&track), TrackState::Manual);
        track.auto_mode = true;
        track.compose_lock = true;
        assert_eq!(TrackState::of(&track), TrackState::Locked, "a lock wins");
        assert_eq!(TrackState::Auto.toggled_from(TrackState::Locked), TrackState::Auto);
        assert_eq!(TrackState::Auto.toggled_from(TrackState::Auto), TrackState::Manual);
        assert_eq!(TrackState::Locked.flags(), [("autoMode", false), ("composeLock", true)]);
    }
}
