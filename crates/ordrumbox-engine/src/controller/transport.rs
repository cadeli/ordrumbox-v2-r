//! The transport: play from a pass, jump, follow an edit while playing, stop.

use ordrumbox_core::Library;

use super::link::{Command, lock};
use super::{Controller, Mode};
use crate::engine::Position;

impl Controller {
    /// Start `mode` from its beginning; sounds are assigned afresh.
    pub fn play(&mut self, library: &Library, mode: Mode) {
        self.play_from(library, mode, 0);
    }

    /// Start `mode` from pass `first` (a song: from measure `first`, as from
    /// the song cursor); sounds are assigned afresh.
    pub fn play_from(&mut self, library: &Library, mode: Mode, first: u64) {
        self.mode = mode;
        self.assigned.clear();
        self.jump(library, first);
    }

    /// Go on from pass `first` at once (the measure clicked while
    /// playing sounds right away), with the sounds already assigned.
    pub fn jump(&mut self, library: &Library, first: u64) {
        self.pattern_seek = None;
        self.start_pass(library, first);
    }

    /// Post pass `first` to play at once.
    pub(super) fn start_pass(&mut self, library: &Library, first: u64) {
        self.forget_built_passes();
        let Some(pass) = self.build(library, first) else { return };
        let mut inbox = lock(&self.link.inbox);
        inbox.command = Some(Command::Play(pass));
        inbox.next = None;
        inbox.cue = None;
        drop(inbox);
        self.playing = true;
        self.cue = None;
    }

    /// The library was edited: rebuild the pass playing now (it goes on from
    /// the same place), or the one a Play the engine has not taken yet
    /// starts, and the next ones follow the edit.
    pub fn refresh(&mut self, library: &Library) {
        // A cue posted is built again from the edit.
        self.cue = None;
        if !self.playing {
            return;
        }
        if let Some(first) = self.waiting_play() {
            self.rebuild_waiting_play(library, first);
            return;
        }
        let Some(Position { pass: number, .. }) = self.position() else { return };
        self.song_notes.clear();
        // The pass playing keeps its pattern: a pattern selected meanwhile waits for the next.
        let mode = match self.mode {
            Mode::Pattern(p) => Mode::Pattern(self.pattern_of(number).unwrap_or(p)),
            song => song,
        };
        let Some(pass) = self.build_of(library, number, mode) else { return };
        let mut inbox = lock(&self.link.inbox);
        inbox.command = Some(Command::Replace(pass));
        inbox.next = None;
    }

    /// The pass a Play posted and not yet taken by the engine starts with.
    pub(super) fn waiting_play(&self) -> Option<u64> {
        match &lock(&self.link.inbox).command {
            Some(Command::Play(pass)) => Some(pass.number),
            _ => None,
        }
    }

    /// Build pass `first` of a waiting Play again from the edit. Should the
    /// engine take the Play meanwhile, the rebuild replaces the pass it
    /// plays (only this thread posts, so no other Play appears).
    pub(super) fn rebuild_waiting_play(&mut self, library: &Library, first: u64) {
        self.forget_built_passes();
        let Some(pass) = self.build(library, first) else { return };
        let mut inbox = lock(&self.link.inbox);
        let still_waiting = matches!(inbox.command, Some(Command::Play(_)));
        inbox.command = Some(if still_waiting { Command::Play(pass) } else { Command::Replace(pass) });
        inbox.next = None;
    }

    pub fn stop(&mut self) {
        lock(&self.link.inbox).command = Some(Command::Stop);
        self.playing = false;
        self.variations.clear();
        self.varied_next = None;
    }

    /// Forget what the passes built so far drew (the song's pattern
    /// repetitions, the pattern of each pass) and where a loop moved the
    /// song to: the next pass is built afresh.
    pub(super) fn forget_built_passes(&mut self) {
        self.song_notes.clear();
        self.pass_patterns.clear();
        self.song_shift = 0;
    }
}
