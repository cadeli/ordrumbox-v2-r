//! The notes of a pass reworked by Perform's moves: spans of a track played
//! from others (a beat repeated, steps reversed or shuffled, half time), notes
//! transposed, doubled, and ghost notes added. Each copy keeps the sound of
//! the note it copies; only its frame, pitch or velocity change.

use ordrumbox_core::{LoopVariation, Move, MoveKind};

use super::{Event, Pass, Sound};

impl Pass {
    /// `events`, as the pass was built, reworked by the moves of `variation`
    /// on the tracks `heard`: replays first, then transpositions, doubles
    /// and ghost notes, each on what the one before left.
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
                !heard.contains(&t) || !variation.is_replayed_at(t, self.pattern_tick_at(e.frame))
            })
            .copied()
            .collect();
        for m in &moves {
            if let MoveKind::Replay { from, source_ticks } = m.kind() {
                reworked.extend(self.replayed(&events, m, from, source_ticks));
            }
        }
        for m in &moves {
            if let MoveKind::Transpose { semitones } = m.kind() {
                self.transpose(&mut reworked, m, semitones);
            }
        }
        let mut added = Vec::new();
        for m in &moves {
            match m.kind() {
                MoveKind::Double { offset_ticks, share } => {
                    added.extend(self.doubled(&reworked, m, offset_ticks, share))
                }
                MoveKind::Ghost { share } => added.extend(self.ghost(&events, m, share)),
                _ => {}
            }
        }
        reworked.extend(added);
        reworked
    }

    /// Whether `event` is a note of the track of `m` starting over its span.
    fn starts_in(&self, event: &Event, m: &Move) -> bool {
        event.sound.track() == m.track_index() && m.ticks().contains(&self.pattern_tick_at(event.frame))
    }

    /// The notes of the track of `replay` in `events` over `from..from +
    /// source_ticks`, moved to its span; those that would leave the pass are left out.
    fn replayed(&self, events: &[Event], replay: &Move, from: u32, source_ticks: u32) -> Vec<Event> {
        let source = from..from.saturating_add(source_ticks);
        let shift = i128::from(self.frame_of_tick(replay.ticks().start)) - i128::from(self.frame_of_tick(from));
        events
            .iter()
            .filter(|e| e.sound.track() == replay.track_index() && source.contains(&self.pattern_tick_at(e.frame)))
            .filter_map(|&e| {
                let frame = u64::try_from(i128::from(e.frame) + shift).ok().filter(|&f| f < self.frames)?;
                Some(Event { frame, ..e })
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
    /// oscillators higher (on a patch of its own), its MIDI note moved.
    fn transposed(&mut self, mut event: Event, semitones: i32) -> Event {
        let ratio = 2f64.powf(f64::from(semitones) / 12.0);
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
        if let Some(note) = &mut event.note {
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
                Event { frame: e.frame + offset, note_frames: copy.note_frames.min(offset), ..copy }
            })
            .collect()
    }

    /// A ghost note of the track of `ghost` on its first tick, a copy of the
    /// track's first note in `events` at `share` of its velocity; none
    /// without a note to copy.
    fn ghost(&mut self, events: &[Event], ghost: &Move, share: f64) -> Option<Event> {
        let played = *events.iter().find(|e| e.sound.track() == ghost.track_index())?;
        let frame = self.frame_of_tick(ghost.ticks().start);
        (frame < self.frames).then(|| Event { frame, ..self.softened(played, share) })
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
    use super::super::tests::{events_of, pass_with};
    use super::*;
    use ordrumbox_core::steps::TICK;

    fn track(pass: &Pass, t: usize) -> Vec<Event> {
        pass.events.iter().filter(|e| e.sound.track() == t).copied().collect()
    }

    fn with(moves: Vec<Move>) -> Pass {
        let mut variation = LoopVariation::new();
        moves.into_iter().for_each(|m| variation.push(m));
        pass_with(&variation)
    }

    #[test]
    fn a_replay_plays_another_span_in_the_place_of_its_own() {
        let was = track(&pass_with(&LoopVariation::new()), 1);
        let now = track(&with(vec![Move::replay(1, 2 * TICK..3 * TICK, 0, TICK)]), 1);
        assert_eq!(now.len(), 4);
        assert_eq!(now[2], Event { frame: was[2].frame, ..was[0] }, "beat 0 on beat 2, the soft note gone");
        assert_eq!((now[0], now[1], now[3]), (was[0], was[1], was[3]));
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
        let offset = pass.frame_of_tick(12);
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
    fn a_muted_span_silences_what_is_replayed_on_it() {
        let pass = with(vec![Move::replay(0, 2 * TICK..3 * TICK, 0, TICK), Move::mute(0, 2 * TICK..3 * TICK)]);
        assert_eq!(events_of(&pass, 0), 3);
    }
}
