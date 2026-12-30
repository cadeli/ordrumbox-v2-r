//! The library being edited and every edit the app makes to it (notes,
//! tracks, patterns and songs), each one an undo step. The song commands are
//! in `songs.rs`.
//!
//! Patterns, tracks and notes are addressed by index. An edit that changes nothing records nothing.

use std::time::Instant;

use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::midi_keys::{MIDDLE_C, ROLL_KEY_MAX, ROLL_KEY_MIN};
use ordrumbox_core::num::{clamp, round2};
use ordrumbox_core::{Library, Pattern, SetField, Track};

use crate::history::{Change, History, Target};
use crate::tries::Tries;

/// Step of a velocity nudge (`VELOCITY_STEP`).
pub const VELOCITY_STEP: f64 = 0.05;

/// How a note was played: its pitch, its velocity (0–1; `None`: the default
/// one), and how far off its step, in steps (0: on it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Played {
    pub pitch: f64,
    pub velocity: Option<f64>,
    pub shift_steps: f64,
}

/// What a nudge changes: ↑/↓ pitch, ←/→ one step in time (the velocity nudge
/// stays for the note editor and the drag).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nudge {
    VelocityUp,
    VelocityDown,
    PitchUp,
    PitchDown,
    /// One step later in the pattern (it wraps at its length).
    Later,
    /// One step earlier in the pattern (it wraps at its length).
    Earlier,
}

/// Which way a value is nudged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeDirection {
    Up,
    Down,
}

impl NudgeDirection {
    /// 1 up, -1 down.
    #[must_use]
    pub const fn sign(self) -> f64 {
        match self {
            Self::Up => 1.0,
            Self::Down => -1.0,
        }
    }
}

/// A velocity nudged: ±0.05, rounded to 2 decimals, unchanged past 0–1.
#[must_use]
pub fn nudge_velocity(velocity: f64, direction: NudgeDirection) -> f64 {
    let next = round2(velocity + direction.sign() * VELOCITY_STEP);
    if (0.0..=1.0).contains(&next) { next } else { velocity }
}

/// A pitch nudged: ±1 semitone (rounded first), unchanged past the piano
/// roll's range once the track transposition is added.
#[must_use]
pub fn nudge_pitch(pitch: f64, direction: NudgeDirection, track_pitch: f64) -> f64 {
    let current = if pitch.is_finite() { pitch.round() } else { 0.0 };
    let next = current + direction.sign();
    let (min, max) = (ROLL_KEY_MIN - MIDDLE_C - track_pitch, ROLL_KEY_MAX - MIDDLE_C - track_pitch);
    if next < min || next > max { current } else { next }
}

/// Set track settings by JSON key: only track settings, numbers clamped to
/// their range, non-finite numbers and wrong types ignored.
fn apply_updates(track: &mut Track, updates: &[(&str, Value)]) {
    for (key, value) in updates {
        if !Track::is_setting(key) {
            continue;
        }
        let value = match (Track::given_value(key, value), Track::value_range(key)) {
            (Value::Number(n), _) if !n.is_finite() => continue,
            (Value::Number(n), Some((min, max))) => Value::Number(clamp(*n, min, max)),
            (value, _) => value.clone(),
        };
        // A value of the wrong type leaves the setting as it is.
        let _: SetField = track.set_field(key, &value);
    }
}

/// The settings that differ from `before` to `after`, with their new value.
pub(crate) fn changed_settings(before: &Track, after: &Track) -> impl Iterator<Item = (&'static str, Value)> {
    let settings = Track::KEYS.iter().copied().filter(|key| Track::is_setting(key));
    settings.filter_map(|key| {
        after.field(key).filter(|value| before.field(key).as_ref() != Some(value)).map(|value| (key, value))
    })
}

/// The library and its undo history.
#[derive(Debug)]
pub struct Editor {
    library: Library,
    history: History,
    /// The song the song panel edits.
    selected_song: usize,
    /// Bumped by every change (edits, undo, redo).
    revision: u64,
    started: Instant,
    /// Fixed time for tests, ms.
    clock: Option<f64>,
    /// Inside [`Editor::batch`]: edits are not recorded one by one.
    batching: bool,
    /// The song mode: an edit of a track goes to the tracks of the same
    /// instrument in the selected song (`song_link.rs`).
    is_song_linked: bool,
    /// What the generations made of each pattern (`editor/tries.rs`).
    tries: Tries,
    /// The output settings the last undo or redo gave back, until they are taken.
    output: Option<Value>,
}

impl Editor {
    pub fn new(library: Library) -> Self {
        Self {
            library,
            history: History::default(),
            selected_song: 0,
            revision: 0,
            started: Instant::now(),
            clock: None,
            batching: false,
            is_song_linked: false,
            tries: Tries::default(),
            output: None,
        }
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// Changes so far: compare to know whether to redraw or save.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Use `ms` as the time of the next edits (coalescing), `None` for the real clock.
    pub fn set_clock(&mut self, ms: Option<f64>) {
        self.clock = ms;
    }

    fn now(&self) -> f64 {
        self.clock.unwrap_or_else(|| self.started.elapsed().as_secs_f64() * 1000.0)
    }

    /// Record `change` as an undo step, unless a batch is under way (it
    /// records one step for all its edits at its end).
    fn record(&mut self, description: String, change: Change, coalesce: Option<String>) {
        if !self.batching {
            let now = self.now();
            self.history.record(description, change, coalesce, now);
        }
    }

    /// Run `edits` as one undo step named `description`, whatever edits it makes;
    /// none when they changed nothing. A batch inside a batch is part of it.
    pub fn batch<R>(&mut self, description: &str, edits: impl FnOnce(&mut Self) -> R) -> R {
        if self.batching {
            return edits(self);
        }
        let before = Box::new(self.library.clone());
        let selected_before = self.selected_song;
        self.batching = true;
        let result = edits(self);
        self.batching = false;
        if *before != self.library {
            let change = Change::Library {
                before,
                after: Box::new(self.library.clone()),
                select: (selected_before, self.selected_song),
            };
            self.record(description.to_owned(), change, None);
        }
        result
    }

    /// Run `edits` as one undo step named `description`, as [`Editor::batch`]; when
    /// they fail, the library and the selected song go back to what they
    /// were before them, and nothing is recorded: no edit is left half done.
    pub fn try_batch<T, E>(
        &mut self,
        description: &str,
        edits: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let library_before = self.library.clone();
        let selected_before = self.selected_song;
        self.batch(description, move |editor| {
            let result = edits(editor);
            if result.is_err() {
                editor.restore(library_before, selected_before);
            }
            result
        })
    }

    /// Put back `library` and `selected_song`, as they were before edits that failed.
    fn restore(&mut self, library: Library, selected_song: usize) {
        if self.library != library {
            self.library = library;
            self.revision += 1;
        }
        self.selected_song = selected_song;
    }

    /// A gesture begins (a press of the mouse): its edits are a step of their
    /// own, never joined to those of the gesture before, however soon, and
    /// one step however long it lasts, until [`Self::end_gesture`].
    pub fn start_gesture(&mut self) {
        self.history.start_gesture();
    }

    /// The gesture under way, if any, is over (the mouse let go).
    pub fn end_gesture(&mut self) {
        self.history.end_gesture();
    }

    /// Undo the last step; what it did.
    pub fn undo(&mut self) -> Option<String> {
        let description = self.history.undo(Target {
            library: &mut self.library,
            selected_song: &mut self.selected_song,
            output: &mut self.output,
        })?;
        self.revision += 1;
        Some(description)
    }

    /// Redo the last undone step; what it does.
    pub fn redo(&mut self) -> Option<String> {
        let description = self.history.redo(Target {
            library: &mut self.library,
            selected_song: &mut self.selected_song,
            output: &mut self.output,
        })?;
        self.revision += 1;
        Some(description)
    }

    /// Record a change of the output (the master bus, the shared returns), made
    /// and kept outside the library: `before` and `after`, as the caller writes
    /// them; those with the same `key` join, as a knob's drag does.
    pub fn record_output(&mut self, description: String, before: Value, after: Value, key: &str) {
        if before != after {
            self.record(description, Change::Output { before, after }, Some(format!("output:{key}")));
        }
    }

    /// The output settings the last undo or redo gave back, once.
    pub fn take_output(&mut self) -> Option<Value> {
        self.output.take()
    }

    /// Run `edit` on pattern `p` and record it when it changed something.
    /// `None` when there is no such pattern.
    fn edit<R>(
        &mut self,
        p: usize,
        description: impl FnOnce(&Pattern) -> String,
        coalesce: Option<String>,
        edit: impl FnOnce(&mut Pattern) -> R,
    ) -> Option<R> {
        let before = self.library.patterns.get(p)?.clone();
        let result = edit(&mut self.library.patterns[p]);
        self.record_pattern(p, before, description, coalesce);
        Some(result)
    }

    /// Run `edit` on pattern `p`, as [`Self::edit`], the undo step named
    /// after what `edit` returns (a switch: what it is now), not after the
    /// pattern.
    fn edit_named_by_result<R>(
        &mut self,
        p: usize,
        description: impl FnOnce(&R) -> String,
        edit: impl FnOnce(&mut Pattern) -> R,
    ) -> Option<R> {
        let before = self.library.patterns.get(p)?.clone();
        let result = edit(&mut self.library.patterns[p]);
        self.record_pattern(p, before, |_| description(&result), None);
        Some(result)
    }

    /// Record pattern `p`, which was `before`, when it changed.
    fn record_pattern(
        &mut self,
        p: usize,
        before: Pattern,
        description: impl FnOnce(&Pattern) -> String,
        coalesce: Option<String>,
    ) {
        let after = &self.library.patterns[p];
        if *after != before {
            let change = Change::Pattern { index: p, before: Box::new(before), after: Box::new(after.clone()) };
            let description = description(after);
            self.record(description, change, coalesce);
            self.revision += 1;
        }
    }

    /// Run `edit` on pattern `p` (see [`Self::edit`]); whether it changed
    /// the pattern (`false` too when there is no pattern `p`).
    fn edit_changes(
        &mut self,
        p: usize,
        description: impl FnOnce(&Pattern) -> String,
        edit: impl FnOnce(&mut Pattern),
    ) -> bool {
        let revision = self.revision;
        self.edit(p, description, None, edit);
        self.revision != revision
    }

    /// Run `edit` on track `t` of pattern `p` (see [`Self::edit`]). In the
    /// song mode, the settings it changes go to the tracks linked to it, in
    /// the same undo step (`song_link.rs`).
    fn edit_track<R>(
        &mut self,
        p: usize,
        t: usize,
        description: impl FnOnce(&Track) -> String,
        coalesce: Option<String>,
        edit: impl FnOnce(&mut Track) -> R,
    ) -> Option<R> {
        self.library.patterns.get(p)?.tracks.get(t)?;
        let linked = self.linked_tracks(p, t);
        if !linked.is_empty() {
            return Some(self.edit_linked(p, t, &linked, description, coalesce, edit));
        }
        self.edit(p, |pattern| description(&pattern.tracks[t]), coalesce, |pattern| edit(&mut pattern.tracks[t]))
    }

    /// Run `edit` on the pattern list and record it when it changed something.
    fn edit_patterns<R>(&mut self, description: String, edit: impl FnOnce(&mut Vec<Pattern>) -> R) -> R {
        let before = self.library.patterns.clone();
        let result = edit(&mut self.library.patterns);
        if self.library.patterns != before {
            self.tries.forget_new(&before, &self.library.patterns);
            let change = Change::Patterns { before, after: self.library.patterns.clone() };
            self.record(description, change, None);
            self.revision += 1;
        }
        result
    }

    /// Run `edit` on the synth presets saved with the library (made when
    /// there were none) and record it as step `description` when it changed
    /// something; edits with the same `coalesce` key close together are one
    /// step (a knob turned). Whether it changed something.
    pub fn edit_synths(
        &mut self,
        description: String,
        coalesce: Option<String>,
        edit: impl FnOnce(&mut Object),
    ) -> bool {
        let before = self.library.synths.clone();
        edit(self.library.synths.get_or_insert_default());
        if before.is_none() && self.library.synths.as_ref().is_some_and(Object::is_empty) {
            self.library.synths = None;
        }
        if self.library.synths == before {
            return false;
        }
        let change = Change::Synths { before, after: self.library.synths.clone() };
        self.record(description, change, coalesce);
        self.revision += 1;
        true
    }
}

/// A track cleared: its notes removed, its loop its whole length.
fn clear(track: &mut Track) {
    track.notes.clear();
    track.loop_steps = Some(track.whole_loop_steps());
}

/// How an edit takes its place in the undo history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoStep {
    /// A step of its own.
    Own,
    /// One step with the edits of the same thing just before it (a drag,
    /// a run of key presses).
    Joined,
}

impl UndoStep {
    /// The key that joins the run, made by `key`, when joined.
    fn join_key(self, key: impl FnOnce() -> String) -> Option<String> {
        (self == Self::Joined).then(key)
    }
}

mod chords;
pub use chords::put_chord;
mod generation;
mod implied;
pub use implied::FX_ON_AMOUNT;
mod names;
mod notes;
mod patterns;
mod song_link;
mod songs;
pub use songs::{ImportedSong, OPEN_PROJECT, SongSettings};
#[cfg(test)]
mod tests;
mod tracks;
mod tries;
