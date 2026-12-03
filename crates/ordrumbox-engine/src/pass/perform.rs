//! A pass of a pattern played with the moves of Perform mode
//! ([`LoopVariation`]): a muted track's notes left out and its strip silent
//! tick by tick (tails cut), a control's levels set on the strip as a song's
//! lanes set them. A track the pattern already silences stays as it is.

use ordrumbox_core::{AutomationTarget, LoopVariation, Pattern};

use super::strip_levels::{set_levels, set_per_tick};
use super::{Pass, is_silent};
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
            .filter(|&t| t < self.strips.len() && !is_silent(pattern, t))
            .collect();
        let mut events = std::mem::take(&mut self.events);
        events.retain(|e| {
            let (t, tick) = (e.sound.track(), u32::try_from(self.tick_at(e.frame)).unwrap_or(u32::MAX));
            !heard.contains(&t) || !variation.is_muted_at(t, tick)
        });
        self.events = events;
        for t in heard {
            self.vary_strip(t, variation);
        }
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
    use crate::pass::{PassContext, build_pass};
    use crate::synth_preset::SynthPresets;
    use ordrumbox_core::steps::TICK;
    use ordrumbox_core::{Library, Move, Rng, Scales};
    use ordrumbox_dsp::SampleBuffer;

    /// A note on each beat of KICK and HAT, and a muted SNARE.
    const PATTERN: &str = r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[
        {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]},
        {"name":"HAT","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}],"echoSend":0.1},
        {"name":"SNARE","mute":true,"notes":[{"beat":1},{"beat":3}]}]}]}"#;

    fn pass_with(variation: &LoopVariation) -> Pass {
        let (library, _) = Library::parse(PATTERN).unwrap();
        let pattern = &library.patterns[0];
        let sample =
            KitSample { key: Some("X".into()), display_name: "x".into(), path: "x".into(), ..Default::default() };
        let buffer = SampleBuffer::mono(vec![1.0], 48_000).into();
        let bank = SampleBank { samples: vec![BankSample { kit: "k".into(), sample, buffer }] };
        let sounds = vec![TrackSound::Sample(0); 3];
        let (scales, synths) = (Scales::default(), SynthPresets::default());
        let context = PassContext {
            bank: &bank,
            sounds: &sounds,
            scales: &scales,
            synths: &synths,
            sample_rate: 48_000.0,
            first_tick: 0,
        };
        let mut pass = build_pass(pattern, 0, &mut Rng::new(1), context, 120.0);
        pass.apply_variation(pattern, variation);
        pass
    }

    fn events_of(pass: &Pass, t: usize) -> usize {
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
    fn a_mute_over_the_whole_loop_silences_the_strip() {
        let mut variation = LoopVariation::new();
        variation.push(Move::mute(1, 0..4 * TICK));
        let pass = pass_with(&variation);
        assert_eq!((events_of(&pass, 1), pass.strips[1].volume), (0, 0.0));
        assert!(pass.lfos.is_empty(), "one value for the whole pass");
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
