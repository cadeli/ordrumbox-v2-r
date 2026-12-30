//! The transport: play from a pass, jump, follow an edit while playing, stop.

use ordrumbox_core::Library;

use std::sync::Arc;

use super::link::{Command, lock};
use super::{Controller, EditedPass, Mode};
use crate::pass::Pass;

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
        let Some(pass) = self.build_opening(library, first) else { return };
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
        if let Some(pass) = self.rebuild_playing(library) {
            lock(&self.link.inbox).post_rebuilt(pass);
        }
    }

    /// The pass [`Self::refresh`] posts, built; `None` when there is none to build again.
    pub(super) fn rebuild_playing(&mut self, library: &Library) -> Option<Arc<Pass>> {
        if !self.playing {
            return None;
        }
        let first_build = self.build_count + 1;
        if let Some(first) = self.waiting_play() {
            self.last_edit = Some(EditedPass { number: Some(first), first_build });
            return self.build_opening(library, first);
        }
        let number = self.position().map(|at| at.pass);
        self.last_edit = Some(EditedPass { number, first_build });
        let number = number?;
        self.song_notes.clear();
        // The pass playing keeps its pattern: a pattern selected meanwhile waits for the next.
        let mode = match self.mode {
            Mode::Pattern(p) => Mode::Pattern(self.pattern_of(number).unwrap_or(p)),
            song => song,
        };
        self.build_of(library, number, mode)
    }

    /// Whether the last edit came too late for the pass playing: while its
    /// pass was built again, the engine went on to the next one, built before
    /// the edit. Another [`Self::refresh`] is due, or a whole loop plays without it.
    #[must_use]
    pub fn is_edit_missed(&self) -> bool {
        let Some(edit) = self.last_edit.filter(|_| self.playing) else { return false };
        // The command first: once it is taken, the position read is no older than it.
        if lock(&self.link.inbox).command.is_some() {
            return false;
        }
        let snapshot = self.link.published.read();
        let playing = snapshot.position.map(|at| at.pass);
        playing.is_some() && playing != edit.number && snapshot.build < edit.first_build
    }

    /// The pass a Play posted and not yet taken by the engine starts with.
    pub(super) fn waiting_play(&self) -> Option<u64> {
        match &lock(&self.link.inbox).command {
            Some(Command::Play(pass)) => Some(pass.number),
            _ => None,
        }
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
