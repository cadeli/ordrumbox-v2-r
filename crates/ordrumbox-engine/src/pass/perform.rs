//! A pass of a pattern played with the moves of Perform mode
//! ([`LoopVariation`]): a muted track's notes left out and its strip silent
//! tick by tick (tails cut), a rolled track's notes replaced by the hits of
//! its roll, a control's levels set on the strip as a song's lanes set them,
//! the notes of a swap trading all but their places, the notes reworked by
//! the other moves ([`notes`]). A track the pattern already silences stays as it is.

mod notes;

use ordrumbox_core::steps::TICK;
use ordrumbox_core::{AutomationTarget, LoopVariation, Move, MoveKind, Pattern};

use super::strip_levels::{set_levels, set_per_tick};
use super::{Event, GridPlace, Pass, Sound, is_track_silent};
use crate::strip_settings::StripLfo;

impl Pass {
    /// This pass of `pattern`, built whole (not yet cut), played with `variation`.
    pub fn apply_variation(&mut self, pattern: &Pattern, variation: &LoopVariation) {
        if variation.is_empty() {
            return;
        }
        let heard: Vec<usize> = variation
            .track_indices()
            .into_iter()
            .filter(|&t| t < self.strips.len() && !is_track_silent(pattern, t))
            .collect();
        let built = std::mem::take(&mut self.events);
        let mut events = self.rework_notes(built, variation, &heard);
        let rolls: Vec<Event> = variation
            .moves()
            .iter()
            .filter(|m| heard.contains(&m.track_index()))
            .flat_map(|m| self.roll_events(&events, m, variation))
            .collect();
        events.retain(|e| {
            let (t, tick) = (e.sound.track(), self.pattern_tick_at(e.frame));
            !heard.contains(&t) || !(variation.is_muted_at(t, tick) || variation.is_rolled_at(t, tick))
        });
        events.extend(rolls);
        events.sort_by_key(|e| e.frame); // stable: the pass's own order within a frame
        self.swap_notes(&mut events, variation, &heard);
        self.events = events;
        for t in heard {
            self.vary_strip(t, variation);
        }
    }

    /// The tick of the grid `event`'s note sits on: its place, else the tick
    /// it sounds on.
    fn grid_tick(&self, event: &Event) -> u32 {
        event.place.map_or_else(|| self.pattern_tick_at(event.frame), |place| place.tick)
    }

    /// The tick of its pattern playing at `frame`.
    fn pattern_tick_at(&self, frame: u64) -> u32 {
        u32::try_from(self.tick_at(frame)).unwrap_or(u32::MAX)
    }

    /// The events of roll `roll` (none for another move), each a copy of the
    /// last note of its track before the roll ends in `events` (else its
    /// first), at the velocity of its hit; a hit `variation` mutes is left out.
    fn roll_events(&mut self, events: &[Event], roll: &Move, variation: &LoopVariation) -> Vec<Event> {
        let t = roll.track_index();
        let own: Vec<&Event> = events.iter().filter(|e| e.sound.track() == t).collect();
        let before_end = own.iter().rev().find(|e| self.grid_tick(e) < roll.ticks().end);
        let Some(&&played) = before_end.or(own.first()) else { return Vec::new() };
        let hits = roll.hits();
        let count = u32::try_from(hits.len()).unwrap_or(u32::MAX).max(1);
        let hit_frames = self.frame_of_tick(roll.ticks().end.saturating_sub(roll.ticks().start) / count);
        let ticks = self.ticks;
        hits.into_iter()
            .filter(|&(tick, _)| tick < ticks && !variation.is_muted_at(t, tick))
            .map(|(tick, share)| {
                let hit = self.softened(played, share);
                let place = Some(GridPlace { tick, is_written: false });
                Event { frame: self.frame_of_tick(tick), note_frames: hit.note_frames.min(hit_frames), place, ..hit }
            })
            .collect()
    }

    /// The swaps of `variation` on the tracks `heard` played in `events`: the
    /// last written notes of the two beats of each trade all but their frames
    /// and places. A pair one of whose beats has no note left (cut, muted) is
    /// skipped.
    fn swap_notes(&self, events: &mut [Event], variation: &LoopVariation, heard: &[usize]) {
        for m in variation.moves().iter().filter(|m| heard.contains(&m.track_index())) {
            let MoveKind::Swap { beats } = m.kind() else { continue };
            let [Some(a), Some(b)] = beats.map(|beat| Self::last_in_beat(events, m.track_index(), beat)) else {
                continue;
            };
            let kept = |e: &Event| (e.frame, e.place);
            let (at_a, at_b) = (kept(&events[a]), kept(&events[b]));
            events.swap(a, b);
            ((events[a].frame, events[a].place), (events[b].frame, events[b].place)) = (at_a, at_b);
        }
    }

    /// The index in `events` of the last written note of track `t` on beat
    /// `beat` of the grid (not a repeat, nor a note added).
    fn last_in_beat(events: &[Event], t: usize, beat: u32) -> Option<usize> {
        let start = beat.saturating_mul(TICK);
        let ticks = start..start.saturating_add(TICK);
        let is_last = |e: &Event| e.place.is_some_and(|place| place.is_written && ticks.contains(&place.tick));
        events.iter().rposition(|e| e.sound.track() == t && is_last(e))
    }

    /// Strip `t` and its LFO with the moves of `variation` for it.
    fn vary_strip(&mut self, t: usize, variation: &LoopVariation) {
        let ticks = 0..self.ticks;
        let mut lfo = match self.lfos.iter().position(|l| l.track == t) {
            Some(i) => self.lfos.remove(i),
            None => StripLfo { track: t, ..StripLfo::default() },
        };
        let Some(strip) = self.strips.get_mut(t) else { return };
        let volumes: Vec<Option<f32>> = ticks
            .clone()
            .map(|tick| {
                if variation.is_muted_at(t, tick) {
                    Some(0.0)
                } else {
                    let level = variation.level_at(t, AutomationTarget::Volume, tick);
                    level.map(|level| AutomationTarget::Volume.to_control(level) as f32)
                }
            })
            .collect();
        set_per_tick(&mut strip.volume, &mut lfo.volume, &volumes);
        set_levels(strip, &mut lfo, |target| {
            if !variation.sets(t, target) {
                return Vec::new();
            }
            let level_at = |tick| variation.level_at(t, target, tick).map(|level| target.to_control(level) as f32);
            ticks.clone().map(level_at).collect()
        });
        if !lfo.is_empty() {
            self.lfos.push(lfo);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assign::TrackSound;
    use crate::kit::{BankSample, KitSample, SampleBank};
    use crate::pass::tests::context;
    use crate::pass::{SynthStart, build_pass};
    use crate::synth_preset::SynthPresets;
    use ordrumbox_core::midi_keys::DRUM_CHANNEL;
    use ordrumbox_core::steps::TICK;
    use ordrumbox_core::{Library, Move, Rng, Scales};
    use ordrumbox_dsp::SampleBuffer;

    /// A note on each beat of KICK and HAT (the third softer), and a muted SNARE.
    const PATTERN: &str = r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[
        {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]},
        {"name":"HAT","notes":[{"beat":0},{"beat":1},{"beat":2,"velocity":0.3},{"beat":3}],"echoSend":0.1},
        {"name":"SNARE","mute":true,"notes":[{"beat":1},{"beat":3}]}]}]}"#;

    pub(super) fn pass_with(variation: &LoopVariation) -> Pass {
        pass_of(PATTERN, variation)
    }

    /// The pass of the first pattern of library `text`, its tracks on one sample, played with `variation`.
    pub(super) fn pass_of(text: &str, variation: &LoopVariation) -> Pass {
        let (library, _) = Library::parse(text).unwrap();
        let pattern = &library.patterns[0];
        let sample =
            KitSample { key: Some("X".into()), display_name: "x".into(), path: "x".into(), ..Default::default() };
        let buffer = SampleBuffer::mono(vec![1.0], 48_000).into();
        let bank = SampleBank::from_samples(vec![BankSample { kit: "k".into(), sample, buffer }]);
        let sounds = vec![TrackSound::Sample(0); pattern.tracks.len()];
        let (scales, synths) = (Scales::default(), SynthPresets::default());
        let context = context(&bank, &sounds, &scales, &synths);
        let mut pass = build_pass(pattern, 0, &mut Rng::new(1), context, 120.0);
        pass.apply_variation(pattern, variation);
        pass
    }

    pub(super) fn events_of(pass: &Pass, t: usize) -> usize {
        pass.events.iter().filter(|e| e.sound.track() == t).count()
    }

    #[test]
    fn no_move_leaves_the_pass_as_built() {
        assert_eq!(pass_with(&LoopVariation::new()), pass_with(&LoopVariation::new()));
        let pass = pass_with(&LoopVariation::new());
        assert_eq!((events_of(&pass, 0), events_of(&pass, 1)), (4, 4));
        assert!(pass.lfos.is_empty());
    }

    #[test]
    fn an_octave_moves_the_midi_key_of_a_melodic_channel_only() {
        // More lines than melodic channels: the last one is a key of the drum channel.
        let tracks: Vec<String> = (0..15).map(|t| format!(r#"{{"name":"LINE{t}","notes":[{{}}]}}"#)).collect();
        let text = format!(r#"{{"patterns":[{{"name":"p","tracks":[{}]}}]}}"#, tracks.join(","));
        let mut variation = LoopVariation::new();
        variation.push(Move::transpose(0, 0..TICK, 12));
        variation.push(Move::transpose(14, 0..TICK, 12));
        let note_of = |pass: &Pass, t: usize| pass.events.iter().find(|e| e.sound.track() == t).and_then(|e| e.note);
        let (plain, moved) = (pass_of(&text, &LoopVariation::new()), pass_of(&text, &variation));
        assert_eq!(note_of(&plain, 14).map(|n| n.channel), Some(DRUM_CHANNEL));
        assert_eq!(note_of(&moved, 14), note_of(&plain, 14), "the key is the track's own");
        assert_eq!(note_of(&moved, 0).map(|n| n.key), note_of(&plain, 0).map(|n| n.key + 12));
    }

    #[test]
    fn a_mute_leaves_its_notes_out_and_silences_its_strip_on_its_ticks() {
        let mut variation = LoopVariation::new();
        variation.push(Move::mute(0, 2 * TICK..4 * TICK)); // beats 2 and 3
        let pass = pass_with(&variation);
        assert_eq!((events_of(&pass, 0), events_of(&pass, 1)), (2, 4), "the other track plays on");
        assert_eq!(pass.strips[0].volume, 1.0);
        let [lfo] = pass.lfos.as_slice() else { panic!("one strip varied") };
        let half = (2 * TICK) as usize;
        assert_eq!((lfo.track, lfo.volume.len()), (0, (4 * TICK) as usize));
        assert!(lfo.volume[..half].iter().all(|&v| v == 1.0) && lfo.volume[half..].iter().all(|&v| v == 0.0));
    }

    #[test]
    fn a_swap_trades_the_notes_of_two_beats_but_their_places() {
        let before = pass_with(&LoopVariation::new());
        let mut variation = LoopVariation::new();
        variation.push(Move::swap(1, 0..4 * TICK, [0, 2]));
        let after = pass_with(&variation);
        let hats =
            |pass: &Pass| -> Vec<Event> { pass.events.iter().filter(|e| e.sound.track() == 1).copied().collect() };
        let (was, now) = (hats(&before), hats(&after));
        let frames = |events: &[Event]| -> Vec<u64> { events.iter().map(|e| e.frame).collect() };
        assert_eq!(frames(&was), frames(&now), "the rhythm stays");
        let moved = |e: Event, to: Event| Event { frame: to.frame, place: to.place, ..e };
        assert_eq!(now[0], moved(was[2], was[0]));
        assert_eq!(now[2], moved(was[0], was[2]));
        assert_eq!((now[1], now[3]), (was[1], was[3]));
        assert!(was[0].velocity > was[2].velocity && now[0].velocity < now[2].velocity, "the soft note first");
        assert_eq!(after.lfos, before.lfos, "the strip as it was");
        let mut silent_beat = LoopVariation::new();
        silent_beat.push(Move::mute(1, 2 * TICK..3 * TICK));
        silent_beat.push(Move::swap(1, 0..4 * TICK, [0, 2]));
        assert_eq!(hats(&pass_with(&silent_beat))[0], was[0], "beat 2 muted: nothing to trade");
    }

    #[test]
    fn a_swap_trades_the_written_note_not_its_last_repeat() {
        let text = r#"{"patterns":[{"name":"p","beatCount":2,"tracks":[{"name":"HAT","notes":[
            {"beat":0,"retriggerCount":4,"retriggerFade":0},{"beat":1,"velocity":0.3}]}]}]}"#;
        let was = pass_of(text, &LoopVariation::new()).events;
        let mut variation = LoopVariation::new();
        variation.push(Move::swap(0, 0..2 * TICK, [0, 1]));
        let now = pass_of(text, &variation).events;
        let velocities = |events: &[Event]| -> Vec<f32> { events.iter().map(|e| e.velocity).collect() };
        assert_eq!(velocities(&was), [0.8, 0.8, 0.8, 0.8, 0.3]);
        assert_eq!(velocities(&now), [0.3, 0.8, 0.8, 0.8, 0.8], "the note on beat 0 traded, not its last repeat");
    }

    #[test]
    fn a_mute_over_the_whole_loop_silences_the_strip() {
        let mut variation = LoopVariation::new();
        variation.push(Move::mute(1, 0..4 * TICK));
        let pass = pass_with(&variation);
        assert_eq!((events_of(&pass, 1), pass.strips[1].volume), (0, 0.0));
        assert!(pass.lfos.is_empty(), "one value for the whole pass");
    }

    #[test]
    fn a_roll_replaces_its_track_s_notes_with_hits_louder_and_louder() {
        let mut variation = LoopVariation::new();
        variation.push(Move::roll(1, 2 * TICK..4 * TICK, 8, 0.5, 1.0));
        let pass = pass_with(&variation);
        let hats: Vec<&Event> = pass.events.iter().filter(|e| e.sound.track() == 1).collect();
        assert_eq!((hats.len(), events_of(&pass, 0)), (2 + 8, 4), "beats 0 and 1, then the roll");
        let peaks: Vec<f32> = hats
            .iter()
            .map(|e| match e.sound {
                Sound::Sample(v) => v.peak,
                Sound::Synth(_) => 0.0,
            })
            .collect();
        assert!(peaks[2..].windows(2).all(|pair| pair[0] < pair[1]) && peaks[9] == peaks[0], "rising to the note's");
        let half = pass.frames / 2;
        assert_eq!(hats[2].frame, half);
        assert!(pass.events.windows(2).all(|pair| pair[0].frame <= pair[1].frame), "sorted");
        assert!(pass.lfos.is_empty(), "the strip as it is");
    }

    #[test]
    fn a_roll_of_a_synth_track_rises_too() {
        let (library, _) = Library::parse(PATTERN).unwrap();
        let mut pass = pass_with(&LoopVariation::new());
        pass.patches.push(ordrumbox_dsp::SynthPatch::default());
        let patch = pass.patches.len() - 1;
        for event in pass.events.iter_mut().filter(|e| e.sound.track() == 1) {
            event.sound = Sound::Synth(SynthStart { track: 1, patch, length_seconds: 0.1, sample: None });
        }
        let mut variation = LoopVariation::new();
        variation.push(Move::roll(1, 2 * TICK..4 * TICK, 8, 0.5, 1.0));
        pass.apply_variation(&library.patterns[0], &variation);
        let peaks: Vec<f64> = pass
            .events
            .iter()
            .filter_map(|e| match e.sound {
                Sound::Synth(start) if start.track == 1 => Some(pass.patches[start.patch].peak),
                _ => None,
            })
            .collect();
        let roll = &peaks[peaks.len() - 8..];
        assert!(roll.windows(2).all(|pair| pair[0] < pair[1]), "{roll:?}");
    }

    #[test]
    fn a_roll_on_a_track_without_notes_or_muted_plays_nothing() {
        let mut variation = LoopVariation::new();
        variation.push(Move::roll(2, 0..4 * TICK, 4, 1.0, 1.0));
        variation.push(Move::roll(0, 3 * TICK..4 * TICK, 4, 1.0, 1.0));
        variation.push(Move::mute(0, 3 * TICK..4 * TICK));
        let pass = pass_with(&variation);
        assert_eq!((events_of(&pass, 2), events_of(&pass, 0)), (0, 3));
    }

    #[test]
    fn a_track_the_pattern_mutes_stays_silent() {
        let mut variation = LoopVariation::new();
        variation.push(Move::level(2, 0..4 * TICK, AutomationTarget::Volume, 1.0, 1.0).unwrap());
        let pass = pass_with(&variation);
        assert_eq!((events_of(&pass, 2), pass.strips[2].volume), (0, 0.0));
    }

    #[test]
    fn a_level_sweeps_its_control_tick_by_tick() {
        let mut variation = LoopVariation::new();
        variation.push(Move::level(1, 3 * TICK..4 * TICK, AutomationTarget::EchoSend, 0.0, 1.0).unwrap());
        let pass = pass_with(&variation);
        assert_eq!(events_of(&pass, 1), 4, "a level leaves the notes");
        let [lfo] = pass.lfos.as_slice() else { panic!("one strip varied") };
        let [(target, echo)] = lfo.controls.as_slice() else { panic!("one control") };
        let last_beat = (3 * TICK) as usize;
        assert_eq!(*target, AutomationTarget::EchoSend);
        assert!(echo[..last_beat].iter().all(|&v| v == 0.1), "the track's own before");
        assert_eq!((echo[last_beat], echo[echo.len() - 1]), (0.0, 1.0));
        assert!(echo[last_beat..].windows(2).all(|pair| pair[0] < pair[1]), "rising");
    }

    #[test]
    fn a_cutoff_level_switches_the_filter_on() {
        let mut variation = LoopVariation::new();
        variation.push(Move::level(0, 0..4 * TICK, AutomationTarget::Cutoff, 0.5, 0.5).unwrap());
        let pass = pass_with(&variation);
        let cutoff = AutomationTarget::Cutoff.to_control(0.5) as f32;
        assert_eq!((pass.strips[0].filter_on, pass.strips[0].cutoff), (1.0, cutoff));
    }
}
