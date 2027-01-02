//! The map of sounds open in the place of the kit editor's table: its page,
//! the sound under the mouse and the one heard last.

use std::time::Instant;

use crate::face_record::jump_height;

/// The map open.
#[derive(Debug, Default)]
pub(crate) struct OpenMap {
    /// The page shown and the track it was turned for; another track's map
    /// opens on the page of the sound it plays.
    page: Option<(String, usize)>,
    /// The place of the sound under the mouse.
    hovered: Option<usize>,
    /// The sample heard last, by its index in the bank, and when.
    heard: Option<(usize, Instant)>,
}

impl OpenMap {
    /// The page turned to for `track`, if it is the track it was turned for.
    pub(crate) fn page(&self, track: &str) -> Option<usize> {
        self.page.as_ref().filter(|(name, _)| name == track).map(|(_, page)| *page)
    }

    /// The map of `track` turned to `page`.
    pub(crate) fn turn_to(&mut self, track: String, page: usize) {
        self.page = Some((track, page));
    }

    /// The place of the sound under the mouse.
    pub(crate) fn hovered(&self) -> Option<usize> {
        self.hovered
    }

    /// The mouse now on the sound at `place`; whether that changed.
    pub(crate) fn hover(&mut self, place: Option<usize>) -> bool {
        let changed = self.hovered != place;
        self.hovered = place;
        changed
    }

    /// Sample `sample` of the bank heard from `now`.
    pub(crate) fn hear(&mut self, sample: usize, now: Instant) {
        self.heard = Some((sample, now));
    }

    /// The sample whose face jumps `now`, and how high (0 to 1).
    pub(crate) fn jump(&self, now: Instant) -> Option<(usize, f64)> {
        let (sample, since) = self.heard?;
        Some((sample, jump_height(since, now)?))
    }
}
