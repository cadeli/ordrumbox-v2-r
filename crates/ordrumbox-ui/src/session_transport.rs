//! What plays and what is shown: play and stop, the pattern, kit and song
//! stepped through or picked at random, the tempo, and the pattern a MIDI
//! note chooses.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::time::Instant;

use ordrumbox_core::Pattern;
use ordrumbox_core::automation::STEPS_PER_MEASURE;
use ordrumbox_core::num::step_index;
use ordrumbox_engine::Mode;

use super::Session;
use super::session_files::NO_SONG;
use super::session_pattern_loop::PatternLoopDrag;
use crate::menu;
use crate::menu_action::LoopTarget;

/// What a loop command says without a loop.
pub(super) const NO_LOOP: &str = "no loop: a drag on the ruler sets one";

/// The steps or ticks played in a loop: what they are of (the id of a
/// song or of a pattern), the first, and the end (excluded).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LoopSpan {
    pub(super) of: String,
    pub(super) first: u32,
    pub(super) end: u32,
}

/// Where and how the session plays, beside the engine's own state.
#[derive(Debug, Default)]
pub(super) struct Transport {
    /// The measure the song plays from.
    pub(super) song_cursor: u32,
    /// The steps a song plays in a loop, by the song's id, not its index, so
    /// the loop stays on its song when songs come and go.
    pub(super) song_loop: Option<LoopSpan>,
    /// The ticks a pattern plays in a loop, by the pattern's id, for the same reason.
    pub(super) pattern_loop: Option<LoopSpan>,
    /// Where a pattern plays from: its id and the tick of its play cursor
    /// (`Session::pattern_cursor`). Another pattern plays from its start.
    pub(super) pattern_cursor: Option<(String, u32)>,
    /// A press on a pattern's ruler, held.
    pub(super) loop_drag: Option<PatternLoopDrag>,
    /// The loop plays; off, its ends stay on the ruler, for Ctrl+L to turn it on again.
    pub(super) is_loop_on: bool,
    /// A click on every beat.
    pub(super) is_metronome_on: bool,
    /// The row keys put notes on the step the pattern plays (`session_record.rs`).
    pub(super) is_recording: bool,
    /// Recorded notes keep how early or late they were played, as their shift.
    pub(super) keeps_record_timing: bool,
    /// When tempo was tapped, oldest first (`session_tempo.rs`).
    pub(super) taps: VecDeque<Instant>,
}

impl Session {
    pub fn is_playing(&self) -> bool {
        self.playback.is_playing()
    }

    /// PANIC: every sound cut now, the echoes and reverbs too, the transport and
    /// the pass untouched.
    pub fn panic(&mut self) {
        if let Some(controller) = self.playback.controller_mut() {
            controller.panic();
        }
        self.message = "panic: every sound cut".into();
    }

    // ─── Transport ───────────────────────────────────────────────────────────

    /// Space: play or stop the selected pattern (in song mode: the song).
    pub fn toggle_play(&mut self) {
        if self.is_song_mode() {
            return self.toggle_play_song();
        }
        self.toggle(Mode::Pattern(self.pattern_index), 0);
    }

    /// Shift+Space: play or stop the selected song, from the cursor.
    pub fn toggle_play_song(&mut self) {
        // What plays stops, even with no song left.
        if self.editor.library().songs.is_empty() && !self.is_playing() {
            self.message = NO_SONG.into();
            return;
        }
        let start = self.song_start();
        self.toggle(Mode::Song(self.editor.selected_song()), start);
    }

    /// The song played from `measure`, whatever plays now.
    pub(super) fn play_song_from(&mut self, measure: u32) {
        self.set_song_cursor(measure);
        if self.is_song_playing() {
            return;
        }
        if self.is_playing() {
            self.playback.stop();
        }
        self.toggle_play_song();
    }

    /// Stop, or play `mode` from pass `first`.
    pub(super) fn toggle(&mut self, mode: Mode, first: u64) {
        if self.playback.controller().is_none() {
            return;
        }
        if self.playback.is_playing() {
            // A song stops where it is: Space goes on from this measure, Home goes back.
            if matches!(mode, Mode::Song(_)) && self.is_song_playing() {
                self.transport.song_cursor = self.playhead_measure();
                self.message =
                    format!("paused at measure {}, Space goes on, Home rewinds", self.transport.song_cursor + 1);
            }
            self.playback.stop();
        } else {
            self.song_panel.follow_playhead();
            if let Mode::Pattern(p) = mode {
                self.generators.auto_loop(&mut self.editor, p, 0);
            }
            self.playback.play_from(&self.editor, mode, first);
            // A pattern plays from its play cursor.
            let cursor = self.pattern_cursor();
            if let Mode::Pattern(_) = mode
                && cursor > 0
            {
                self.playback.seek_pattern(&self.editor, cursor);
            }
        }
    }

    /// Home: back to the start. A song goes to its first measure, or its
    /// loop's, and goes on from there if it plays; a pattern plays from its
    /// first beat again if it plays.
    pub fn rewind(&mut self) {
        if self.is_song_mode() {
            self.song_panel.follow_playhead();
            let first = self.song_loop_region().map_or(0, |(first, _)| first / STEPS_PER_MEASURE);
            self.set_song_cursor(first);
            self.message = format!("back to measure {}", first + 1);
        } else if self.playback.is_playing() {
            self.transport.pattern_cursor = None;
            self.playback.play_from(&self.editor, Mode::Pattern(self.pattern_index), 0);
            self.message = "back to the first beat".into();
        } else {
            self.transport.pattern_cursor = None;
            self.message = "stopped at the first beat".into();
        }
    }

    /// The steps the selected song plays in a loop, `first..end`; `None`
    /// without a loop or with it off.
    pub(super) fn song_loop_region(&self) -> Option<(u32, u32)> {
        self.song_loop_marks().filter(|_| self.transport.is_loop_on)
    }

    /// The selected song's loop, `first..end`, on or off.
    pub(super) fn song_loop_marks(&self) -> Option<(u32, u32)> {
        let LoopSpan { of: id, first, end } = self.transport.song_loop.as_ref()?;
        (self.song()?.id == *id && first < end).then_some((*first, *end))
    }

    /// Shift+click on the ruler: the song loops from the measure the cursor
    /// is on to measure `measure`, both included.
    pub(super) fn loop_to(&mut self, measure: u32) {
        let from = self.playhead_measure();
        let (first, last) = (from.min(measure), from.max(measure));
        self.set_song_loop(first * STEPS_PER_MEASURE, (last + 1) * STEPS_PER_MEASURE);
    }

    /// The selected song loops over steps `first..end`, the loop on, said
    /// as measures and steps (`2` for a measure's start, `2.5` for its
    /// fifth step).
    pub(super) fn set_song_loop(&mut self, first: u32, end: u32) {
        self.transport.is_loop_on = true;
        self.move_song_loop(first, end);
    }

    /// The selected song's loop moved to steps `first..end`, on or off as it was.
    pub(super) fn move_song_loop(&mut self, first: u32, end: u32) {
        let Some(id) = self.song().map(|song| song.id.clone()) else { return };
        self.transport.song_loop = Some(LoopSpan { of: id, first, end });
        let at = |step: u32| match step % STEPS_PER_MEASURE {
            0 => (step / STEPS_PER_MEASURE + 1).to_string(),
            in_measure => format!("{}.{}", step / STEPS_PER_MEASURE + 1, in_measure + 1),
        };
        let state = self.loop_state();
        self.message = format!("loop: {} to {}, {state}", at(first), at(end));
    }

    /// Whether the loop is on, and the key that changes it, as a message says it.
    pub(super) fn loop_state(&self) -> Cow<'static, str> {
        menu::shown(if self.transport.is_loop_on { "Ctrl+L turns it off" } else { "off, Ctrl+L turns it on" })
    }

    /// The loop Ctrl+L and the Play menu act on: the one of what the mode
    /// plays. A view never changes it: the song view open in pattern mode
    /// leaves them on the pattern's loop (its own controls act on the song's).
    #[must_use]
    pub(super) fn mode_loop(&self) -> LoopTarget {
        if self.is_song_mode() { LoopTarget::Song } else { LoopTarget::Pattern }
    }

    /// The loop of `target` (the song's, or the pattern shown's) is set, on or off.
    pub(super) fn has_loop(&self, target: LoopTarget) -> bool {
        match target {
            LoopTarget::Song => self.song_loop_marks().is_some(),
            LoopTarget::Pattern => self.pattern_loop_marks().is_some(),
        }
    }

    /// The loop of `target` is set and on: it plays.
    #[must_use]
    pub(super) fn is_loop_playing(&self, target: LoopTarget) -> bool {
        match target {
            LoopTarget::Song => self.song_loop_region().is_some(),
            LoopTarget::Pattern => self.pattern_loop_region().is_some(),
        }
    }

    /// Ctrl+L, LOOP or the ruler's menu: the loop of `target` on or off, its
    /// ends kept; the song without a loop gets one.
    pub fn toggle_loop(&mut self, target: LoopTarget) {
        if !self.has_loop(target) {
            if target == LoopTarget::Song {
                return self.start_song_loop();
            }
            self.message = NO_LOOP.into();
            return;
        }
        self.transport.is_loop_on = !self.transport.is_loop_on;
        self.message = (if self.transport.is_loop_on { "loop on" } else { "loop off" }).into();
    }

    /// Play > Clear the loop, CLEAR or the ruler's menu: the loop of `target`
    /// removed, what it is of plays on to its end.
    pub fn clear_loop(&mut self, target: LoopTarget) {
        let cleared = match target {
            LoopTarget::Song => self.transport.song_loop.take().is_some(),
            LoopTarget::Pattern => self.transport.pattern_loop.take().is_some(),
        };
        if cleared {
            self.message = "loop cleared".into();
        } else {
            self.message = NO_LOOP.into();
        }
    }

    /// Shift+[ ]: previous / next song.
    pub fn step_song(&mut self, delta: isize) {
        let count = self.editor.library().songs.len();
        if count == 0 {
            self.message = NO_SONG.into();
            return;
        }
        let index = step_index(self.editor.selected_song(), delta, count);
        self.select_song(index);
    }

    /// The pattern `delta` places from the selected one, wrapping around.
    pub fn step_pattern(&mut self, delta: isize) {
        let count = self.editor.library().patterns.len();
        if count == 0 {
            self.message = "no pattern in the library".into();
            return;
        }
        self.show_pattern(step_index(self.pattern_index, delta, count));
    }

    /// The kit `delta` places from the current one, wrapping around.
    pub fn step_kit(&mut self, delta: isize) {
        let count = self.kits.kits().len();
        if count == 0 {
            return;
        }
        self.use_kit(step_index(self.kit_index, delta, count));
    }

    /// The pattern shown, from 0.
    pub fn pattern_index(&self) -> usize {
        self.pattern_index
    }

    /// The kit used, from 0.
    pub fn kit_index(&self) -> usize {
        self.kit_index
    }

    /// Pattern `index` (from 0) chosen by a MIDI note: shown, and a pattern
    /// playing is left at once for the new one, from its first beat. False,
    /// with a message, when the library has no such pattern. In song mode the
    /// song plays on, and the message says so.
    pub fn select_pattern_now(&mut self, index: usize) -> bool {
        let count = self.editor.library().patterns.len();
        if index >= count {
            self.message = format!("MIDI: no pattern {} (the library has {count})", index + 1);
            return false;
        }
        if index != self.pattern_index {
            self.change_from_outside(|s| s.show_pattern(index));
            if matches!(self.playback.mode(), Some(Mode::Song(_))) {
                self.message = format!("MIDI: {}, shown only: a song plays", self.message);
            }
        }
        self.playback.restart_pattern(&self.editor, index);
        true
    }

    /// Use kit `index`, the library's from now on, and say so.
    pub(super) fn use_kit(&mut self, index: usize) {
        let Some(name) = self.kit_name(index) else { return };
        self.undoable(|s| {
            s.choose_kit(index);
            s.message = format!("kit {name}");
        });
    }

    /// The name of kit `index`.
    fn kit_name(&self, index: usize) -> Option<String> {
        self.kits.kits().get(index).map(|kit| kit.name.clone())
    }

    /// Use kit `index` and keep it in the library, one undo step.
    pub(super) fn choose_kit(&mut self, index: usize) {
        let Some(name) = self.kit_name(index) else { return };
        self.select_kit(index);
        if self.editor.set_kit(&name) {
            self.kit_revision = Some(self.editor.revision());
            self.saving.library.touch();
        }
    }

    /// The kit used follows the library's when the library changed (an undo,
    /// a project or a library loaded); a kit the library names that is not
    /// there is said once, and the kit in use stays.
    pub(super) fn follow_kit(&mut self) {
        let revision = self.editor.revision();
        if self.kit_revision == Some(revision) {
            return;
        }
        self.kit_revision = Some(revision);
        let Some(name) = &self.editor.library().kit else { return };
        match self.kits.kits().iter().position(|kit| kit.name == *name) {
            Some(index) if index == self.kit_index => {}
            Some(index) => self.select_kit(index),
            None => self.message = self.with_missing_kit(String::new()),
        }
    }

    /// `message`, then that the kit the library names is not there and which
    /// one plays, when it is so.
    pub(super) fn with_missing_kit(&self, message: String) -> String {
        match self.missing_kit() {
            Some(missing) if message.is_empty() => missing,
            Some(missing) => format!("{message}; {missing}"),
            None => message,
        }
    }

    /// That the kit the library names is not there, and which one plays; `None` when it is.
    pub(super) fn missing_kit(&self) -> Option<String> {
        let name = self.editor.library().kit.as_ref()?;
        if self.kits.kits().iter().any(|kit| kit.name == *name) {
            return None;
        }
        let used = self.kit().map_or("none", |kit| kit.name.as_str());
        Some(format!("no kit \"{name}\": kit {used} played"))
    }

    /// Use kit `index` (its sounds are assigned again).
    pub(super) fn select_kit(&mut self, index: usize) {
        let Some(kit) = self.kits.kits().get(index) else { return };
        self.kit_index = index;
        // A kit change affects every track's sound: rebuild the pass
        // playing now so it is heard at once (not at the next loop).
        if let Some(controller) = self.playback.controller_mut() {
            controller.set_kit(&kit.name);
            controller.refresh(self.editor.library());
        }
        if let Some(render) = &mut self.render {
            render.kit.clone_from(&kit.name);
        }
        if let Some(sample) = self.kit_editor.sample {
            self.kit_editor.sample = Some(sample.min(kit.samples.len().saturating_sub(1)));
        }
        self.update_analysis();
    }

    /// F: a random pattern, shown, and played as `show_pattern` does.
    pub fn select_random_pattern(&mut self) {
        let count = self.editor.library().patterns.len();
        if count == 0 {
            return;
        }
        let index = self.generators.rng.index_below(count);
        self.show_pattern(index);
    }

    /// Shift+G: a random kit.
    pub fn select_random_kit(&mut self) {
        let count = self.kits.kits().len();
        if count == 0 {
            return;
        }
        let index = self.generators.rng.index_below(count);
        self.use_kit(index);
    }

    /// The tempo `delta` BPM up (down below 0).
    pub fn step_tempo(&mut self, delta: f64) {
        self.set_tempo(self.tempo() + delta);
    }

    /// The song the header's tempo is: the one that plays, whatever the
    /// mode; stopped, the selected one in song mode (what Space plays then).
    /// None: the library's tempo.
    pub(super) fn tempo_song(&self) -> Option<usize> {
        match self.playback.mode().filter(|_| self.is_playing()) {
            Some(Mode::Song(s)) => Some(s).filter(|&s| s < self.editor.library().songs.len()),
            Some(Mode::Pattern(_)) => None,
            None => (self.is_song_mode() && self.song().is_some()).then(|| self.editor.selected_song()),
        }
    }

    /// The tempo the header shows and turns: the one heard, a song's
    /// ([`Self::tempo_song`]) or the library's, which every pattern plays at.
    pub fn tempo(&self) -> f64 {
        self.tempo_song()
            .and_then(|s| self.editor.library().songs.get(s))
            .map_or(self.editor.library().bpm, |song| song.bpm)
    }

    /// Show pattern `index` (it must exist), and play it if a pattern plays.
    pub(super) fn show_pattern(&mut self, index: usize) {
        self.set_shown_pattern(index);
        self.message = format!("pattern {}", self.pattern().and_then(|p| p.name.as_deref()).unwrap_or_default());
        // In pattern mode the new pattern plays once the one playing ends its loop.
        if let Some(controller) = self.playback.controller_mut()
            && let Mode::Pattern(_) = controller.mode()
        {
            controller.select_pattern(self.pattern_index);
            let library = self.editor.library();
            if let Some(name) = controller
                .playing_pattern()
                .filter(|&p| p != index)
                .and_then(|p| library.patterns.get(p))
                .map(Pattern::display_name)
            {
                self.message = format!("{} - next, after {name}", self.message);
            }
        }
    }
}
