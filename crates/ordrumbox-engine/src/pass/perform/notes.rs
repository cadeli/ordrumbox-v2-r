//! The notes of a pass reworked by Perform's moves: spans of a track played
//! from others (a beat repeated, steps reversed or shuffled, half time), notes
//! transposed, doubled, and ghost notes added. Each copy keeps the sound of
//! the note it copies; only its frame, pitch or velocity change.

use ordrumbox_core::midi_keys::{DRUM_CHANNEL, semitone_ratio};
use ordrumbox_core::{LoopVariation, Move, MoveKind};

use super::{Event, GridPlace, Pass, Sound};

impl Pass {
    /// `events`, as the pass was built, reworked by the moves of `variation`
    /// on the tracks `heard`: replays first, then ghost notes, transpositions
    /// (of the notes and ghosts over their span) and doubles, each on what
    /// the one before left.
    pub(super) fn rework_notes(
        &mut self,
        events: Vec<Event>,
        variation: &LoopVariation,
        heard: &[usize],
    ) -> Vec<Event> {
        let moves: Vec<&Move> = variation.moves().iter().filter(|m| heard.contains(&m.track_index())).collect();
        if !moves.iter().any(|m| is_note_move(m)) {
            return events;
        }
        let mut reworked: Vec<Event> = events
            .iter()
            .filter(|e| {
                let t = e.sound.track();
                !heard.contains(&t) || !variation.is_replayed_at(t, self.grid_tick(e))
            })
            .copied()
            .collect();
        for m in &moves {
            if let MoveKind::Replay { from, source_ticks } = m.kind() {
                reworked.extend(self.replayed(&events, m, from, source_ticks));
            }
        }
        let mut ghosts = Vec::new();
        for m in &moves {
            if let MoveKind::Ghost { share } = m.kind() {
                ghosts.extend(self.ghost(&events, m, share));
            }
        }
        for m in &moves {
            if let MoveKind::Transpose { semitones } = m.kind() {
                self.transpose(&mut reworked, m, semitones);
                self.transpose(&mut ghosts, m, semitones);
            }
        }
        let mut doubles = Vec::new();
        for m in &moves {
            if let MoveKind::Double { offset_ticks, share } = m.kind() {
                doubles.extend(self.doubled(&reworked, m, offset_ticks, share));
            }
        }
        reworked.extend(doubles);
        reworked.extend(ghosts);
        reworked
    }

    /// Whether `event` is a note of the track of `m` placed on the grid over its span.
    fn starts_in(&self, event: &Event, m: &Move) -> bool {
        event.sound.track() == m.track_index() && m.ticks().contains(&self.grid_tick(event))
    }

    /// The notes of the track of `replay` in `events` placed over
    /// `from..from + source_ticks`, moved to its span with their places; those
    /// that would leave the pass are left out.
    fn replayed(&self, events: &[Event], replay: &Move, from: u32, source_ticks: u32) -> Vec<Event> {
        let source = from..from.saturating_add(source_ticks);
        let to = replay.ticks().start;
        let shift = i128::from(self.frame_of_tick(to)) - i128::from(self.frame_of_tick(from));
        events
            .iter()
            .filter(|e| e.sound.track() == replay.track_index() && source.contains(&self.grid_tick(e)))
            .filter_map(|&e| {
                let frame = u64::try_from(i128::from(e.frame) + shift).ok().filter(|&f| f < self.frames)?;
                let place = e.place.map(|place| GridPlace { tick: to.saturating_add(place.tick - from), ..place });
                Some(Event { frame, place, ..e })
            })
            .collect()
    }

    /// The notes of `events` that start over the span of `m`, played `semitones` higher.
    fn transpose(&mut self, events: &mut [Event], m: &Move, semitones: i32) {
        for event in events {
            if self.starts_in(event, m) {
                *event = self.transposed(*event, semitones);
            }
        }
    }

    /// `event` played `semitones` higher: a sample faster, a synth's
    /// oscillators higher (on a patch of its own), its MIDI note moved on a
    /// melodic channel.
    fn transposed(&mut self, mut event: Event, semitones: i32) -> Event {
        let ratio = semitone_ratio(f64::from(semitones));
        match &mut event.sound {
            Sound::Sample(voice) => voice.ratio *= ratio,
            Sound::Synth(start) => {
                if let Some(&patch) = self.patches.get(start.patch) {
                    self.patches
                        .push(ordrumbox_dsp::SynthPatch { osc_freq: patch.osc_freq.map(|f| f * ratio), ..patch });
                    start.patch = self.patches.len() - 1;
                }
            }
        }
        // On the drum channel a key is a track of its own, not a pitch.
        if let Some(note) = event.note.as_mut().filter(|note| note.channel != DRUM_CHANNEL) {
            note.key = u8::try_from((i32::from(note.key) + semitones).clamp(0, 127)).unwrap_or(note.key);
        }
        event
    }

    /// A copy of each note of the track of `double` starting over its span in
    /// `events`, `offset_ticks` later at `share` of its velocity, cut before
    /// the next; a copy past the pass is left out.
    fn doubled(&mut self, events: &[Event], double: &Move, offset_ticks: u32, share: f64) -> Vec<Event> {
        let offset = self.frame_of_tick(offset_ticks);
        let doubled: Vec<Event> =
            events.iter().filter(|e| self.starts_in(e, double) && e.frame + offset < self.frames).copied().collect();
        doubled
            .into_iter()
            .map(|e| {
                let copy = self.softened(e, share);
                let place =
                    Some(GridPlace { tick: self.grid_tick(&e).saturating_add(offset_ticks), is_written: false });
                Event { frame: e.frame + offset, note_frames: copy.note_frames.min(offset), place, ..copy }
            })
            .collect()
    }

    /// A ghost note of the track of `ghost` on its first tick, a copy of the
    /// track's first note in `events` at `share` of its velocity (a
    /// transposition over its tick moves it after); none without a note to
    /// copy.
    fn ghost(&mut self, events: &[Event], ghost: &Move, share: f64) -> Option<Event> {
        let played = *events.iter().find(|e| e.sound.track() == ghost.track_index())?;
        let frame = self.frame_of_tick(ghost.ticks().start);
        let place = Some(GridPlace { tick: ghost.ticks().start, is_written: false });
        (frame < self.frames).then(|| Event { frame, place, ..self.softened(played, share) })
    }

    /// `hit` played at `share` of its velocity, a synth's on a patch of its own.
    pub(super) fn softened(&mut self, hit: Event, share: f64) -> Event {
        let mut hit = softer(hit, share);
        if let Sound::Synth(start) = &mut hit.sound
            && let Some(&patch) = self.patches.get(start.patch)
        {
            self.patches.push(ordrumbox_dsp::SynthPatch { peak: patch.peak * share, ..patch });
            start.patch = self.patches.len() - 1;
        }
        hit
    }
}

/// Whether `m` reworks the notes of its track.
fn is_note_move(m: &Move) -> bool {
    matches!(
        m.kind(),
        MoveKind::Replay { .. } | MoveKind::Transpose { .. } | MoveKind::Double { .. } | MoveKind::Ghost { .. }
    )
}

/// `hit` played at `share` of its velocity: its MIDI velocity, a sample's
/// peak (a synth's is in its patch, [`Pass::softened`]).
fn softer(mut hit: Event, share: f64) -> Event {
    hit.velocity *= share as f32;
    if let Sound::Sample(voice) = &mut hit.sound {
        voice.peak *= share as f32;
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::super::tests::{events_of, pass_of, pass_with};
    use super::*;
    use ordrumbox_core::steps::TICK;

    fn track(pass: &Pass, t: usize) -> Vec<Event> {
        pass.events.iter().filter(|e| e.sound.track() == t).copied().collect()
    }

    fn with(moves: Vec<Move>) -> Pass {
        let mut variation = LoopVariation::new();
        variation.extend(moves);
        pass_with(&variation)
    }

    #[test]
    fn a_replay_plays_another_span_in_the_place_of_its_own() {
        let was = track(&pass_with(&LoopVariation::new()), 1);
        let now = track(&with(vec![Move::replay(1, 2 * TICK..3 * TICK, 0, TICK)]), 1);
        assert_eq!(now.len(), 4);
        assert_eq!(
            now[2],
            Event { frame: was[2].frame, place: was[2].place, ..was[0] },
            "beat 0 on beat 2, the soft note gone"
        );
        assert_eq!((now[0], now[1], now[3]), (was[0], was[1], was[3]));
    }

    #[test]
    fn a_replay_picks_its_notes_by_their_step_not_when_they_sound() {
        // Shifted a step and a half: the note of beat 0 sounds in beat 1.
        let text = r#"{"patterns":[{"name":"p","beatCount":2,"tracks":[{"name":"HAT","notes":[
            {"beat":0,"step":3,"shiftSteps":1.5}]}]}]}"#;
        let was = pass_of(text, &LoopVariation::new()).events;
        let mut variation = LoopVariation::new();
        variation.push(Move::replay(0, TICK..2 * TICK, 0, TICK));
        let now = pass_of(text, &variation).events;
        assert_eq!(was.len(), 1);
        assert!(was[0].frame > pass_with(&LoopVariation::new()).frame_of_tick(TICK) / 2, "it sounds late");
        assert_eq!(now.len(), 2, "kept on beat 0 and replayed on beat 1");
        assert_eq!(now[0], was[0]);
    }

    #[test]
    fn a_reverse_moves_every_note_once() {
        let was = track(&pass_with(&LoopVariation::new()), 1);
        let beats = (0..4).map(|b| Move::replay(1, b * TICK..(b + 1) * TICK, (3 - b) * TICK, TICK)).collect();
        let now = track(&with(beats), 1);
        let velocities = |events: &[Event]| -> Vec<f32> { events.iter().map(|e| e.velocity).collect() };
        let mut reversed = velocities(&was);
        reversed.reverse();
        assert_eq!(velocities(&now), reversed);
    }

    #[test]
    fn a_transpose_plays_its_notes_higher() {
        let was = track(&pass_with(&LoopVariation::new()), 0);
        let now = track(&with(vec![Move::transpose(0, TICK..2 * TICK, 12)]), 0);
        let ratios: Vec<f64> = now
            .iter()
            .zip(&was)
            .map(|(n, w)| match (n.sound, w.sound) {
                (Sound::Sample(n), Sound::Sample(w)) => n.ratio / w.ratio,
                _ => panic!("samples"),
            })
            .collect();
        assert_eq!(ratios, [1.0, 2.0, 1.0, 1.0], "the beat 1 note an octave up");
    }

    #[test]
    fn a_double_adds_a_softer_copy_after_each_note() {
        let pass = with(vec![Move::double(0, 0..4 * TICK, 12, 0.5)]);
        let kicks = track(&pass, 0);
        assert_eq!(kicks.len(), 8);
        let offset = pass.frame_of_tick(12_u32);
        assert_eq!(kicks[1].frame, kicks[0].frame + offset);
        assert_eq!(kicks[1].velocity, kicks[0].velocity * 0.5);
        assert!(kicks[1].note_frames <= offset);
        assert_eq!(events_of(&pass, 1), 4, "the other track as it was");
    }

    #[test]
    fn a_ghost_adds_a_soft_hit_on_its_tick() {
        let pass = with(vec![Move::ghost(0, TICK / 2, 0.25)]);
        let kicks = track(&pass, 0);
        assert_eq!(kicks.len(), 5);
        assert_eq!(kicks[1].frame, pass.frame_of_tick(TICK / 2));
        assert_eq!(kicks[1].velocity, kicks[0].velocity * 0.25);
    }

    #[test]
    fn a_ghost_takes_the_pitch_of_the_span_it_falls_in() {
        let ratio = |pass: &Pass| match track(pass, 0)[1].sound {
            Sound::Sample(voice) => voice.ratio,
            Sound::Synth(_) => panic!("a sample"),
        };
        let plain = ratio(&with(vec![Move::ghost(0, TICK / 2, 0.25)]));
        let up = ratio(&with(vec![Move::transpose(0, 0..TICK, 12), Move::ghost(0, TICK / 2, 0.25)]));
        assert_eq!(up / plain, 2.0, "an octave up, as the notes of its span");
        let elsewhere = ratio(&with(vec![Move::transpose(0, 2 * TICK..3 * TICK, 12), Move::ghost(0, TICK / 2, 0.25)]));
        assert_eq!(elsewhere, plain);
    }

    #[test]
    fn a_muted_span_silences_what_is_replayed_on_it() {
        let pass = with(vec![Move::replay(0, 2 * TICK..3 * TICK, 0, TICK), Move::mute(0, 2 * TICK..3 * TICK)]);
        assert_eq!(events_of(&pass, 0), 3);
    }
}
