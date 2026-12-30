//! What MIDI keys play live: the key map of the pattern shown, built and
//! posted when it changes.

use std::sync::Arc;

use ordrumbox_core::{Library, Pattern};

use super::link::lock;
use super::{Controller, Mode};
use crate::assign::TrackSound;
use crate::pass::{KeyMap, build_keymap};

/// What a keymap is built from, but for the bank and the synth presets:
/// another of these forgets it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct KeymapSource {
    pattern: Pattern,
    sounds: Vec<TrackSound>,
    bpm: f64,
}

impl Controller {
    /// The pattern MIDI keys play in pattern mode: the one playing, else
    /// the one selected; `None` in song mode.
    pub(super) fn shown_pattern(&self) -> Option<usize> {
        let Mode::Pattern(selected) = self.mode else { return None };
        Some(self.playing_pattern().unwrap_or(selected))
    }

    /// A MIDI input is open (or not): the notes it plays reach the tracks
    /// of the pattern ([`super::AudioSide::trigger`]).
    pub fn set_live_midi(&mut self, on: bool) {
        self.live_midi = on;
    }

    /// The track of the pattern shown (the one playing, else the selected
    /// one) that MIDI key `key` of channel `channel` plays, and the pitch the
    /// note then has: what a note played live is recorded as. Read from the
    /// key map the engine plays, so that the note goes to the track heard; a
    /// track without a sound has no key.
    pub fn midi_track(&mut self, library: &Library, channel: u8, key: u8) -> Option<(usize, f64)> {
        library.patterns.get(self.shown_pattern()?)?;
        self.post_keymap(library);
        self.keymaps.back()?.track(channel, key)
    }

    /// Post what MIDI keys play now (the pattern playing, else the one
    /// selected), when it is not what the engine has already: an edit, a
    /// new kit or tempo, another pattern. Nothing in song mode.
    pub(super) fn post_keymap(&mut self, library: &Library) {
        if let Some(keymap) = self.new_keymap(library) {
            lock(&self.link.inbox).keymap = Some(keymap);
        }
    }

    /// What MIDI keys play now, to post when it is not what was posted last.
    pub(super) fn new_keymap(&mut self, library: &Library) -> Option<Arc<KeyMap>> {
        let p = self.shown_pattern()?;
        let pattern = library.patterns.get(p)?;
        let sounds = self.sounds(library, p);
        let bpm = self.bpm_of(library, self.mode);
        let is_built = |source: &KeymapSource| (&source.pattern, &source.sounds, source.bpm) == (pattern, &sounds, bpm);
        if self.keymap_source.as_ref().is_some_and(is_built) {
            return None;
        }
        let keymap = build_keymap(pattern, self.sources.context(&sounds, 0), bpm);
        self.keymap_source = Some(KeymapSource { pattern: pattern.clone(), sounds, bpm });
        if self.keymaps.back().is_some_and(|posted| **posted == keymap) {
            return None;
        }
        let keymap = Arc::new(keymap);
        self.keymaps.push_back(keymap.clone());
        Some(keymap)
    }
}
