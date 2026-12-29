//! Undo/redo: a bounded list of steps, each
//! holding what it changed as it was before and after it.
//!
//! A step keeps copies of what changed (one pattern, the pattern list, the
//! songs, or the whole library), which needs no per-command inverse
//! and cannot drift from the state.

use std::collections::VecDeque;

use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::{Library, Pattern, Song};

/// What undo and redo act on.
#[derive(Debug)]
pub struct Target<'a> {
    pub library: &'a mut Library,
    /// The selected song.
    pub selected_song: &'a mut usize,
    /// The output settings a step gives back ([`Change::Output`]), for the caller to use.
    pub output: &'a mut Option<Value>,
}

/// Steps kept; the oldest goes when one more comes.
pub const MAX_STEPS: usize = 50;
/// Two edits with the same coalescing key this close together (ms) are one
/// undo step: a whole slider drag, a held key.
pub const COALESCE_WINDOW_MS: f64 = 400.0;

/// What one step changed.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Pattern `index`, before and after.
    Pattern { index: usize, before: Box<Pattern>, after: Box<Pattern> },
    /// The whole pattern list (patterns added or removed).
    Patterns { before: Vec<Pattern>, after: Vec<Pattern> },
    /// The songs; `select` is the song undo and redo select
    /// (adding or removing one), `None` when they leave the selection.
    Songs { before: Vec<Song>, after: Vec<Song>, select: Option<(usize, usize)> },
    /// The whole library (a song loaded or imported), and the song
    /// undo and redo select.
    Library { before: Box<Library>, after: Box<Library>, select: (usize, usize) },
    /// The library's tempo, before and after.
    Tempo { before: f64, after: f64 },
    /// The library's kit, before and after.
    Kit { before: Option<String>, after: Option<String> },
    /// The library's header (the project's name and description), before and after.
    Info { before: Object, after: Object },
    /// The synth presets saved with the library, before and after.
    Synths { before: Option<Object>, after: Option<Object> },
    /// The master bus and the shared returns, which the library does not hold:
    /// their settings as the caller writes them, before and after.
    Output { before: Value, after: Value },
}

/// Which way a step is walked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Undo,
    Redo,
}

impl Way {
    /// The side of a change this way leads to: `before` on undo, `after` on redo.
    fn side<T>(self, before: T, after: T) -> T {
        match self {
            Self::Undo => before,
            Self::Redo => after,
        }
    }
}

impl Change {
    fn apply(&self, target: Target<'_>, way: Way) {
        let Target { library, selected_song, output } = target;
        match self {
            Self::Pattern { index, before, after } => {
                if let Some(slot) = library.patterns.get_mut(*index) {
                    *slot = way.side(before, after).as_ref().clone();
                }
            }
            Self::Patterns { before, after } => library.patterns = way.side(before, after).clone(),
            Self::Songs { before, after, select } => {
                library.songs = way.side(before, after).clone();
                if let Some((on_undo, on_redo)) = select {
                    *selected_song = way.side(*on_undo, *on_redo);
                }
            }
            Self::Library { before, after, select: (on_undo, on_redo) } => {
                *library = way.side(before, after).as_ref().clone();
                *selected_song = way.side(*on_undo, *on_redo);
            }
            Self::Tempo { before, after } => library.bpm = way.side(*before, *after),
            Self::Kit { before, after } => library.kit = way.side(before, after).clone(),
            Self::Info { before, after } => library.info = way.side(before, after).clone(),
            Self::Synths { before, after } => library.synths = way.side(before, after).clone(),
            Self::Output { before, after } => *output = Some(way.side(before, after).clone()),
        }
    }

    /// Same target: the same pattern for two pattern changes, else the same
    /// kind of change (the pattern list, the songs, the library, the tempo,
    /// the kit, the header, the synth presets, the output), whose target is unique.
    fn same_target(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Pattern { index: a, .. }, Self::Pattern { index: b, .. }) => a == b,
            (Self::Patterns { .. }, Self::Patterns { .. }) => true,
            (Self::Songs { .. }, Self::Songs { .. })
            | (Self::Library { .. }, Self::Library { .. })
            | (Self::Tempo { .. }, Self::Tempo { .. })
            | (Self::Kit { .. }, Self::Kit { .. })
            | (Self::Info { .. }, Self::Info { .. })
            | (Self::Synths { .. }, Self::Synths { .. })
            | (Self::Output { .. }, Self::Output { .. }) => true,
            _ => false,
        }
    }

    /// `self` followed by `next` (same target): the first before, the last after.
    fn merge(&mut self, next: Self) {
        match (self, next) {
            (Self::Pattern { after, .. }, Self::Pattern { after: next_after, .. }) => *after = next_after,
            (Self::Patterns { after, .. }, Self::Patterns { after: next_after, .. }) => *after = next_after,
            (Self::Songs { after, .. }, Self::Songs { after: next_after, .. }) => *after = next_after,
            (Self::Library { after, .. }, Self::Library { after: next_after, .. }) => *after = next_after,
            (Self::Tempo { after, .. }, Self::Tempo { after: next_after, .. }) => *after = next_after,
            (Self::Kit { after, .. }, Self::Kit { after: next_after, .. }) => *after = next_after,
            (Self::Info { after, .. }, Self::Info { after: next_after, .. }) => *after = next_after,
            (Self::Synths { after, .. }, Self::Synths { after: next_after, .. }) => *after = next_after,
            (Self::Output { after, .. }, Self::Output { after: next_after, .. }) => *after = next_after,
            _ => {}
        }
    }
}

/// One undo step.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// What the step did, for the user ("Add note on KICK in \"rock\"").
    description: String,
    change: Change,
    coalesce_key: Option<String>,
    /// Time of the last edit merged into this step, ms.
    at: f64,
}

/// The undo steps (`past`, the newest last) and the redo steps (`future`,
/// the next to redo last).
#[derive(Debug, Clone, Default)]
pub struct History {
    past: VecDeque<Step>,
    future: Vec<Step>,
    /// The oldest steps dropped past [`MAX_STEPS`].
    dropped_count: usize,
    /// A gesture is under way (the mouse holds a control): its edits join
    /// however long it pauses.
    is_in_gesture: bool,
}

impl History {
    /// Whether there is a step to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Whether there is a step to redo.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// The steps that can be undone.
    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.past.len()
    }

    /// The steps done and not undone, those too old to be undone included: one
    /// more at each new step, past [`MAX_STEPS`] too.
    #[must_use]
    pub fn step_count(&self) -> usize {
        self.dropped_count + self.past.len()
    }

    /// The steps that can be redone.
    #[must_use]
    pub fn redo_len(&self) -> usize {
        self.future.len()
    }

    /// What undo would revert.
    pub fn next_undo(&self) -> Option<&str> {
        self.past.back().map(|s| s.description.as_str())
    }

    /// What redo would apply again.
    pub fn next_redo(&self) -> Option<&str> {
        self.future.last().map(|s| s.description.as_str())
    }

    /// Record a change made at `now` (ms). With the coalescing key of the last
    /// step, on the same target, within [`COALESCE_WINDOW_MS`] or in the same
    /// gesture, it extends that step instead (its description becomes the newest one). Recording
    /// drops what could be redone.
    pub fn record(&mut self, description: String, change: Change, coalesce_key: Option<String>, now: f64) {
        if let (Some(key), Some(last)) = (&coalesce_key, self.past.back_mut())
            && last.coalesce_key.as_ref() == Some(key)
            && last.change.same_target(&change)
            && (self.is_in_gesture || now - last.at < COALESCE_WINDOW_MS)
        {
            last.change.merge(change);
            last.description = description;
            last.at = now;
            self.future.clear();
            return;
        }
        self.past.push_back(Step { description, change, coalesce_key, at: now });
        if self.past.len() > MAX_STEPS {
            self.past.pop_front();
            self.dropped_count += 1;
        }
        self.future.clear();
    }

    /// Revert the last step on `target`; its description.
    pub fn undo(&mut self, target: Target<'_>) -> Option<String> {
        let step = self.past.pop_back()?;
        step.change.apply(target, Way::Undo);
        let description = step.description.clone();
        self.future.push(step);
        Some(description)
    }

    /// Apply the last undone step again on `target`; its description.
    pub fn redo(&mut self, target: Target<'_>) -> Option<String> {
        let mut step = self.future.pop()?;
        step.change.apply(target, Way::Redo);
        let description = step.description.clone();
        step.coalesce_key = None; // a redone step never absorbs the next edit
        self.past.push_back(step);
        Some(description)
    }

    /// A gesture of the user begins: its first edit is a step of its own,
    /// whatever its coalescing key, and the next ones join it without a time
    /// limit, until [`Self::end_gesture`].
    pub fn start_gesture(&mut self) {
        if let Some(last) = self.past.back_mut() {
            last.coalesce_key = None;
        }
        self.is_in_gesture = true;
    }

    /// The gesture under way, if any, is over.
    pub fn end_gesture(&mut self) {
        self.is_in_gesture = false;
    }

    /// Forget every step (another library loaded).
    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(beat_count: i32) -> Pattern {
        Pattern { beat_count, ..Pattern::default() }
    }

    /// What the tests undo and redo on.
    #[derive(Default)]
    struct State {
        library: Library,
        selected_song: usize,
        output: Option<Value>,
    }

    impl State {
        fn new(patterns: Vec<Pattern>) -> Self {
            Self { library: Library { patterns, ..Library::default() }, ..Self::default() }
        }

        fn target(&mut self) -> Target<'_> {
            Target { library: &mut self.library, selected_song: &mut self.selected_song, output: &mut self.output }
        }
    }

    fn change(before: i32, after: i32) -> Change {
        Change::Pattern { index: 0, before: Box::new(pattern(before)), after: Box::new(pattern(after)) }
    }

    #[test]
    fn undo_redo_and_limit() {
        let mut history = History::default();
        let mut state = State::new(vec![pattern(1)]);
        for i in 1..=60 {
            history.record(format!("beats {i}"), change(i, i + 1), None, f64::from(i) * 1000.0);
        }
        assert_eq!(history.undo_len(), MAX_STEPS);
        assert_eq!(history.undo(state.target()).as_deref(), Some("beats 60"));
        assert_eq!(state.library.patterns[0].beat_count, 60);
        assert_eq!(history.redo(state.target()).as_deref(), Some("beats 60"));
        assert_eq!(state.library.patterns[0].beat_count, 61);
        history.undo(state.target());
        history.record("new".into(), change(60, 3), None, 1e9);
        assert!(!history.can_redo());
    }

    #[test]
    fn coalescing_keeps_the_first_before() {
        let mut history = History::default();
        let key = Some("track:0:velocity".to_owned());
        history.record("a".into(), change(1, 2), key.clone(), 0.0);
        history.record("b".into(), change(2, 3), key.clone(), 300.0);
        history.record("c".into(), change(3, 4), key.clone(), 600.0); // 300 ms after the last
        history.record("d".into(), change(4, 5), key, 1100.0); // too late: a new step
        assert_eq!(history.undo_len(), 2);
        let mut state = State::new(vec![pattern(5)]);
        history.undo(state.target());
        assert_eq!(state.library.patterns[0].beat_count, 4);
        assert_eq!(history.undo(state.target()).as_deref(), Some("c"));
        assert_eq!(state.library.patterns[0].beat_count, 1);
    }

    #[test]
    fn a_tempo_change_undoes_and_coalesces() {
        let mut history = History::default();
        let key = Some("bpm".to_owned());
        history.record("a".into(), Change::Tempo { before: 120.0, after: 121.0 }, key.clone(), 0.0);
        history.record("b".into(), Change::Tempo { before: 121.0, after: 122.0 }, key, 300.0);
        assert_eq!(history.undo_len(), 1);
        let mut state = State::new(Vec::new());
        state.library.bpm = 122.0;
        history.undo(state.target());
        assert_eq!(state.library.bpm, 120.0);
        history.redo(state.target());
        assert_eq!(state.library.bpm, 122.0);
    }

    #[test]
    fn an_ended_run_takes_no_more_edits() {
        let mut history = History::default();
        let key = Some("bpm".to_owned());
        history.record("a".into(), Change::Tempo { before: 120.0, after: 121.0 }, key.clone(), 0.0);
        history.start_gesture();
        history.record("b".into(), Change::Tempo { before: 121.0, after: 122.0 }, key.clone(), 10.0);
        history.record("c".into(), Change::Tempo { before: 122.0, after: 123.0 }, key, 20.0);
        assert_eq!(history.undo_len(), 2, "a new gesture, then its own run");
    }
}
