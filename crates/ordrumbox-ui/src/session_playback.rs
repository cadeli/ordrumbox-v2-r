//! The session's playback: the engine's controller and the sound output it
//! feeds, the editor revision the playing pass was built from, and the loop
//! of a pattern in auto mode posted ahead. The session reaches the engine
//! only through it.

use std::ops::Range;

use ordrumbox_core::pattern_engine::pattern_pass_ticks;
use ordrumbox_core::{AutomationTarget, Stutter, Track, Trigger};
use ordrumbox_engine::{Controller, HostMix, HostTransport, Mode, PatternLoop, Position, SongLoop};
use ordrumbox_logic::Editor;
use ordrumbox_logic::generate::{self, Structure};

use super::session_offers::Offers;
use super::session_perform::{PerformQueue, Place, PressAt};
use crate::audio_output::{AudioOutput, StartOutput};
use crate::panel::TriggerLight;
use crate::play_mode::PlayMode;

/// A trigger is not posted with the next loop, nor started or stopped on a
/// beat, this close to it, in seconds: the engine, a block of sound ahead of
/// the position it published, may have started it already. It waits for the
/// loop, or the beat, after.
const LATE_SECONDS: f64 = 0.1;

/// The next loop of a pattern in auto mode, posted ahead to the engine. Its
/// lines enter the library when that loop starts: what the grid shows and what
/// an edit changes is the loop playing.
#[derive(Debug)]
struct UpcomingLoop {
    pattern_index: usize,
    pass: u64,
    tracks: Vec<Track>,
}

/// The engine as the session drives it; without a sound device, everything
/// it is asked does nothing and it never plays.
#[derive(Default)]
pub(super) struct Playback {
    /// Before `controller`, as fields are dropped in order: the sound stops
    /// first, so the audio thread never holds the last reference to what the
    /// controller posted.
    output: Option<Box<dyn AudioOutput>>,
    /// `None` when no audio device could be opened.
    controller: Option<Controller>,
    /// What started `output`, to start it again when the session reloads
    /// (`None`: a session built without assets or by a test).
    start_output: Option<StartOutput>,
    /// What the program offers for the sound and the MIDI input.
    offers: Offers,
    /// Editor revision the playing pass was built from.
    played_revision: u64,
    /// The id of the song played last: songs change places in the library.
    played_song: Option<String>,
    upcoming_loop: Option<UpcomingLoop>,
    /// Perform mode's triggers armed, and posted with their loop.
    perform: PerformQueue,
    /// The song form Perform mode follows, loop after loop.
    structure: Structure,
    /// The last pass given its moves ahead, and the pattern they are of.
    varied: Option<(u64, usize)>,
}

impl std::fmt::Debug for Playback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Playback")
            .field("audio", &self.controller.is_some())
            .field("played_revision", &self.played_revision)
            .finish_non_exhaustive()
    }
}

impl Playback {
    /// The playback of `controller`, playing through `output`.
    pub(super) fn new(output: Box<dyn AudioOutput>, controller: Controller) -> Self {
        Self { controller: Some(controller), output: Some(output), ..Self::default() }
    }

    /// The playback of `controller` with no sound output (a test renders its audio side).
    #[cfg(test)]
    pub(super) fn without_output(controller: Controller) -> Self {
        Self { controller: Some(controller), ..Self::default() }
    }

    /// Keep `start_output`, to start the sound again on a reload.
    pub(super) fn keep_start_output(&mut self, start_output: StartOutput) {
        self.start_output = Some(start_output);
    }

    pub(super) fn offers(&self) -> Offers {
        self.offers
    }

    pub(super) fn offers_mut(&mut self) -> &mut Offers {
        &mut self.offers
    }

    /// The MIDI input open or not: the notes it plays reach the pattern's tracks.
    pub(super) fn set_live_midi(&mut self, on: bool) {
        if let Some(controller) = &mut self.controller {
            controller.set_live_midi(on);
        }
    }

    /// Pattern `index` plays now, if a pattern plays: its pass starts over.
    pub(super) fn restart_pattern(&mut self, editor: &Editor, index: usize) {
        let Some(controller) = &mut self.controller else { return };
        controller.select_pattern(index);
        let (true, Mode::Pattern(_), Some(at)) = (controller.is_playing(), controller.mode(), controller.position())
        else {
            return;
        };
        self.upcoming_loop = None;
        self.vary(editor, index, at.pass);
        let Some(controller) = &mut self.controller else { return };
        controller.jump(editor.library(), at.pass);
        self.played_revision = editor.revision();
    }

    /// The live mix a MIDI controller's knobs make.
    pub(super) fn set_live_mix(&mut self, mix: HostMix) {
        if let Some(controller) = &mut self.controller {
            controller.set_live_mix(mix);
        }
    }

    /// The transport follows a MIDI clock, or does not any more.
    pub(super) fn set_clock_follow(&mut self, editor: &Editor, on: bool) {
        match &mut self.controller {
            Some(controller) if on => controller.follow_clock_again(),
            Some(controller) => controller.leave_host(editor.library()),
            None => {}
        }
    }

    /// The track and pitch MIDI key `key` of channel `channel` plays.
    pub(super) fn midi_track(&mut self, editor: &Editor, channel: u8, key: u8) -> Option<(usize, f64)> {
        self.controller.as_mut()?.midi_track(editor.library(), channel, key)
    }

    /// Stop the sound for good; what started it, for a new session. Two
    /// outputs never run at once: they would share the MIDI queues, which have
    /// one reader and one writer.
    pub(super) fn close_output(&mut self) -> Option<StartOutput> {
        self.output = None;
        self.start_output.take()
    }

    /// An error the sound output reported since the last call.
    pub(super) fn take_output_error(&self) -> Option<String> {
        self.output.as_ref().and_then(|output| output.take_error())
    }

    /// The controller, for what only it is asked (`None`: no sound).
    pub(super) fn controller(&self) -> Option<&Controller> {
        self.controller.as_ref()
    }

    /// The controller, for what is posted to it without changing what plays.
    pub(super) fn controller_mut(&mut self) -> Option<&mut Controller> {
        self.controller.as_mut()
    }

    pub(super) fn is_playing(&self) -> bool {
        self.controller.as_ref().is_some_and(Controller::is_playing)
    }

    /// What plays, or played last (`None`: no sound).
    pub(super) fn mode(&self) -> Option<Mode> {
        self.controller.as_ref().map(Controller::mode)
    }

    /// Whether a pattern plays, or played last (not a song).
    pub(super) fn is_pattern_mode(&self) -> bool {
        matches!(self.mode(), Some(Mode::Pattern(_)))
    }

    /// Whether `mode` is what plays now.
    pub(super) fn plays(&self, mode: Mode) -> bool {
        self.is_playing() && self.mode() == Some(mode)
    }

    /// What is heard: a pattern or a song; `None` while nothing plays.
    pub(super) fn mode_heard(&self) -> Option<PlayMode> {
        let heard = if self.is_pattern_mode() { PlayMode::Pattern } else { PlayMode::Song };
        self.is_playing().then_some(heard)
    }

    pub(super) fn position(&self) -> Option<Position> {
        self.controller.as_ref().and_then(Controller::position)
    }

    pub(super) fn tick(&self) -> Option<u64> {
        self.controller.as_ref().and_then(Controller::tick)
    }

    /// The transport of the MIDI clock followed, once seen.
    pub(super) fn host(&self) -> Option<HostTransport> {
        self.controller.as_ref().and_then(Controller::host)
    }

    /// The tracks' levels now (none without sound).
    pub(super) fn levels(&self) -> Vec<f32> {
        self.controller.as_ref().map(Controller::levels).unwrap_or_default()
    }

    /// Play `mode` of `editor`'s library from pass `first`.
    pub(super) fn play_from(&mut self, editor: &Editor, mode: Mode, first: u64) {
        self.plan_first(editor, mode, first);
        let Some(controller) = &mut self.controller else { return };
        self.upcoming_loop = None;
        self.played_song = song_id(editor, mode);
        controller.play_from(editor.library(), mode, first);
        self.played_revision = editor.revision();
    }

    /// Play `mode` of `editor`'s library where it is.
    pub(super) fn play(&mut self, editor: &Editor, mode: Mode) {
        self.plan_first(editor, mode, 0);
        let Some(controller) = &mut self.controller else { return };
        self.upcoming_loop = None;
        self.played_song = song_id(editor, mode);
        controller.play(editor.library(), mode);
        self.played_revision = editor.revision();
    }

    /// The song's lanes taken back (an instrument and its control), played without them.
    pub(super) fn set_overridden(&mut self, editor: &Editor, overridden: &[(String, AutomationTarget)]) {
        if let Some(controller) = &mut self.controller {
            controller.set_overridden(editor.library(), overridden);
        }
    }

    /// The ticks a song plays in a loop (`None`: on to its end).
    pub(super) fn set_song_loop(&mut self, editor: &Editor, region: Option<SongLoop>) {
        if let Some(controller) = &mut self.controller {
            controller.set_song_loop(editor.library(), region);
        }
    }

    /// The ticks a pattern plays in a loop (`None`: all of it).
    pub(super) fn set_pattern_loop(&mut self, editor: &Editor, region: Option<PatternLoop>) {
        if let Some(controller) = &mut self.controller {
            controller.set_pattern_loop(editor.library(), region);
        }
    }

    /// The pattern playing goes on from tick `tick` at once.
    pub(super) fn seek_pattern(&mut self, editor: &Editor, tick: u32) {
        let Some(controller) = &mut self.controller else { return };
        self.upcoming_loop = None;
        controller.seek_pattern(editor.library(), tick);
        self.played_revision = editor.revision();
    }

    /// The tick of its pattern the pass playing is at.
    pub(super) fn pattern_tick(&self) -> Option<u32> {
        self.controller.as_ref().and_then(Controller::pattern_tick)
    }

    /// Where the pass playing is in its pattern, in ticks with their
    /// fraction, and the tick it ends at.
    pub(super) fn pattern_place(&self) -> Option<(f64, u32)> {
        self.controller.as_ref().and_then(Controller::pattern_place)
    }

    /// The pattern of the pass playing (`None` in song mode, or stopped).
    pub(super) fn playing_pattern(&self) -> Option<usize> {
        self.controller.as_ref().and_then(Controller::playing_pattern)
    }

    /// The metronome on or off.
    pub(super) fn set_metronome(&mut self, editor: &Editor, on: bool) {
        if let Some(controller) = &mut self.controller {
            controller.set_metronome(editor.library(), on);
        }
    }

    /// The moves Perform mode plays in pass `first` of `mode`, the first
    /// one played: the next ones are drawn as the engine asks for them.
    fn plan_first(&mut self, editor: &Editor, mode: Mode, first: u64) {
        if let Mode::Pattern(p) = mode {
            self.vary(editor, p, first);
        }
    }

    /// Pass `pass` plays pattern `p` as it is now with its moves: those
    /// Perform mode draws, and the triggers posted with that pass.
    fn vary(&mut self, editor: &Editor, p: usize, pass: u64) {
        let Some(controller) = &mut self.controller else { return };
        let Some(pattern) = editor.library().patterns.get(p) else { return };
        let element = self.structure.element(pass);
        self.perform.plan(pass, generate::plan_triggers(pattern, pass, &element));
        let mut variation = generate::plan_loop(pattern, pass, &element);
        let cues = self.perform.posted_with(pass);
        variation.append(Trigger::variation_within(cues, pattern, &mut generate::trigger_rng(pattern, pass)));
        variation.extend(self.perform.stutter_moves(pattern, pass));
        controller.set_variation(pass, variation);
    }

    /// The pass playing and its pattern (`None` in song mode, or stopped).
    fn playing_pass(&self) -> Option<(u64, usize)> {
        let controller = self.controller.as_ref()?;
        Some((controller.position()?.pass, controller.playing_pattern()?))
    }

    /// A press or a release of a Perform control: `change` applied to the
    /// queue, given where it falls on the grid of `every` ticks
    /// ([`Self::press_at`]). The pass playing, and the next one if posted,
    /// are built again when what they play changed.
    pub(super) fn change_perform<R>(
        &mut self,
        editor: &Editor,
        every: u32,
        change: impl FnOnce(&mut PerformQueue, Option<PressAt>) -> R,
    ) -> R {
        let at = self.press_at(editor, every);
        let before = self.perform.clone();
        let result = change(&mut self.perform, at);
        if self.perform.plays_unlike(&before)
            && let Some((pass, p)) = self.playing_pass()
        {
            self.vary(editor, p, pass);
            if let Some((next, q)) = self.varied.filter(|&(n, _)| n > pass) {
                self.vary(editor, q, next);
            }
            if let Some(controller) = &mut self.controller {
                controller.refresh(editor.library());
            }
        }
        result
    }

    /// Where a press of a Perform control falls in the pattern playing, the
    /// next tick on the grid of `every` ticks (`None`: stopped, in song
    /// mode, or before its first pass).
    fn press_at(&self, editor: &Editor, every: u32) -> Option<PressAt> {
        let (pass, p) = self.playing_pass()?;
        let controller = self.controller.as_ref()?;
        let pattern = editor.library().patterns.get(p)?;
        Some(PressAt {
            place: Place::new(pass, controller.pattern_tick()?),
            next_tick: controller.next_tick(LATE_SECONDS, every),
            loop_ticks: pattern_pass_ticks(pattern),
        })
    }

    /// How `stutter`'s button lights.
    pub(super) fn stutter_light(&self, stutter: Stutter) -> TriggerLight {
        self.perform.stutter_light(stutter, self.playing_place())
    }

    /// The pass and the tick of its pattern that play; a pass at its last
    /// frame is over, its last tick lights nothing.
    fn playing_place(&self) -> Option<Place> {
        let position = self.position().filter(|at| at.frame < at.frames);
        position.zip(self.pattern_tick()).map(|(at, tick)| Place::new(at.pass, tick))
    }

    /// How `trigger`'s button lights, the pattern playing `loop_ticks`
    /// long: heard while its loop plays the span of its move over the
    /// ticks it plays, else armed while it is armed or plays ahead.
    pub(super) fn trigger_light(&self, trigger: Trigger, loop_ticks: u32) -> TriggerLight {
        let playing = self.playing_place();
        if !self.perform.is_lit(trigger, playing) {
            return TriggerLight::Off;
        }
        let is_heard = playing.is_some_and(|at| self.heard_ticks(trigger, at, loop_ticks).is_some());
        if is_heard { TriggerLight::Heard } else { TriggerLight::Armed }
    }

    /// The ticks over which the move of `trigger` is heard in the pass of
    /// `at`, while it is at that place.
    fn heard_ticks(&self, trigger: Trigger, at: Place, loop_ticks: u32) -> Option<Range<u32>> {
        let span = trigger.span(loop_ticks);
        let ticks = self.perform.ticks_in(trigger, at.pass)?;
        let heard = span.start.max(ticks.start)..span.end.min(ticks.end);
        heard.contains(&at.tick).then_some(heard)
    }

    /// What is left of the move of `trigger`, from 1 to 0; 0 while it is not heard.
    pub(super) fn trigger_left(&self, trigger: Trigger, loop_ticks: u32) -> f64 {
        let Some(at) = self.playing_place() else { return 0.0 };
        self.heard_ticks(trigger, at, loop_ticks)
            .map_or(0.0, |heard| f64::from(heard.end - at.tick) / f64::from(heard.end - heard.start))
    }

    /// Whether Perform mode plays `trigger` by itself, now or in a loop to come.
    pub(super) fn is_trigger_automatic(&self, trigger: Trigger) -> bool {
        self.playing_place().is_some_and(|at| self.perform.is_drawn(trigger, at))
    }

    /// Stop; the loop posted ahead is dropped with what played.
    pub(super) fn stop(&mut self) {
        if let Some(controller) = &mut self.controller {
            controller.stop();
        }
        self.upcoming_loop = None;
        self.varied = None;
        self.perform.clear();
    }

    /// Song `s` left the library: it stops if it plays, and the song playing
    /// stays the same one when it is another.
    pub(super) fn remove_song(&mut self, s: usize) {
        if self.plays(Mode::Song(s)) {
            self.stop();
        }
        if let Some(controller) = &mut self.controller {
            controller.remove_song(s);
        }
    }

    /// The songs changed otherwise than by [`Self::remove_song`] (an undo,
    /// another library): the song playing stays the same one, or stops when
    /// it left. Whether it stopped.
    pub(super) fn follow_song(&mut self, editor: &Editor) -> bool {
        let Some(controller) = self.controller.as_mut().filter(|c| matches!(c.mode(), Mode::Song(_))) else {
            return false;
        };
        let id = self.played_song.as_deref();
        match editor.library().songs.iter().position(|song| Some(song.id.as_str()) == id) {
            Some(s) => {
                controller.follow_song(s);
                false
            }
            None => {
                let was_playing = controller.is_playing();
                self.stop();
                was_playing
            }
        }
    }

    /// The library was edited since the passes were built: the loop ahead,
    /// generated before the edit, is generated again, and the passes rebuilt.
    fn follow_edit(&mut self, editor: &mut Editor) {
        self.upcoming_loop = None;
        // The moves of the pass playing name tracks by their place: drawn
        // again from the pattern as edited, before the pass is rebuilt.
        if let Some((pass, p)) = self.playing_pass() {
            self.vary(editor, p, pass);
        }
        if let Some(controller) = &mut self.controller {
            controller.refresh(editor.library());
        }
    }

    /// Keep the engine fed with `editor`'s library, pattern `pattern_index`
    /// selected. The next pass of a pattern is built with the new lines
    /// `auto_loop` gives its tracks in auto mode; they
    /// replace the library's when that pass starts.
    pub(super) fn update(
        &mut self,
        editor: &mut Editor,
        pattern_index: usize,
        mut auto_loop: impl FnMut(&mut Editor, usize, u64) -> bool,
    ) {
        let Some(controller) = &mut self.controller else { return };
        controller.select_pattern(pattern_index);
        if editor.revision() != self.played_revision {
            self.follow_edit(editor);
        }
        let Some(controller) = &mut self.controller else { return };
        if !matches!(controller.mode(), Mode::Pattern(_)) {
            self.upcoming_loop = None;
        }
        // Read before the position: asking for the pass after the upcoming
        // one means that one has started, and the position then says so.
        let pending = controller.pending_pass();
        let position = controller.position();
        if let Some(mut started) = self.upcoming_loop.take_if(|u| position.is_some_and(|at| at.pass >= u.pass)) {
            editor.swap_tracks(started.pattern_index, &mut started.tracks);
        }
        // The loop ahead is asked for again when the pass playing was built
        // again (a trigger, the loop, the metronome): its lines are kept, for
        // what is heard to be what the grid then shows.
        let mut upcoming = self.upcoming_loop.take_if(|u| Some(u.pass) == pending);
        if let Some(ahead) = &mut upcoming {
            if controller.mode() == Mode::Pattern(ahead.pattern_index) {
                editor.swap_tracks(ahead.pattern_index, &mut ahead.tracks);
            } else {
                upcoming = None;
            }
        }
        if let (None, Some(pass), Mode::Pattern(p)) = (&upcoming, pending, controller.mode())
            && let Some(playing) = editor.library().patterns.get(p).map(|pattern| pattern.tracks.clone())
            && auto_loop(editor, p, pass)
        {
            upcoming = Some(UpcomingLoop { pattern_index: p, pass, tracks: playing });
        }
        // A next loop already posted is built again for a trigger armed
        // since (with the lines in auto mode it was built with), or for
        // another pattern chosen since.
        // Saturating: a tenth of a second is a few thousand frames.
        let late_frames = (LATE_SECONDS * controller.sample_rate()) as u64;
        let next = position.filter(|_| pending.is_none()).and_then(|at| {
            let pass = at.pass + 1;
            let is_late = at.frames.saturating_sub(at.frame) < late_frames;
            let is_of_another = matches!(controller.mode(), Mode::Pattern(p)
                if self.varied.is_some_and(|(n, q)| n == pass && q != p));
            (is_of_another || (self.perform.is_waiting() && !is_late)).then_some(pass)
        });
        let mut posted = upcoming.as_ref().map(|u| u.pass).or(pending);
        if let (Some(pass), None) = (next, posted) {
            if let Some(mut ahead) = self.upcoming_loop.take_if(|u| u.pass == pass) {
                editor.swap_tracks(ahead.pattern_index, &mut ahead.tracks);
                upcoming = Some(ahead);
            }
            posted = Some(pass);
        }
        if let (Some(pass), Mode::Pattern(p)) = (posted, controller.mode()) {
            // The triggers armed join it; only the list of what it plays is kept.
            self.perform.post(pass, position.map(|at| at.pass));
            self.varied = Some((pass, p));
            self.vary(editor, p, pass);
        }
        let Some(controller) = &mut self.controller else { return };
        controller.update(editor.library());
        if let Some(mut next) = upcoming {
            editor.swap_tracks(next.pattern_index, &mut next.tracks);
            self.upcoming_loop = Some(next);
        }
        self.played_revision = editor.revision();
    }
}

/// The id of the song `mode` plays.
fn song_id(editor: &Editor, mode: Mode) -> Option<String> {
    let Mode::Song(s) = mode else { return None };
    editor.library().songs.get(s).map(|song| song.id.clone())
}
