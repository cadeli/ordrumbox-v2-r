//! The metronome: a short click on every beat of a pass, the first of each
//! measure higher. Beats and measures (4 beats) count from the start of the
//! song, or of the pattern each time round: a pattern of 3 beats has its
//! accent on its first beat every round. It is built into the pass on the
//! UI side, on a strip of its own after the tracks' (a synth voice, so no
//! sample is needed), and the audio thread plays it like any note.

use ordrumbox_core::song::BEATS_PER_MEASURE;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::track::MAX_TRACKS;
use ordrumbox_dsp::synth::patch::Adsr;
use ordrumbox_dsp::{StripSettings, SynthPatch};

use crate::pass::{Event, Pass, Sound, SynthStart};

/// Pitch of the click on the first beat of a measure, Hz.
const ACCENT_HZ: f64 = 1760.0;
/// Pitch of the click on the other beats, Hz.
const BEAT_HZ: f64 = 1175.0;
/// How long the click lasts, seconds.
const CLICK_SECONDS: f64 = 0.03;
/// The click's level, 0–1.
const CLICK_LEVEL: f64 = 0.6;
/// The click's attack and release, seconds: short, without a click of their own.
const CLICK_ATTACK_SECONDS: f64 = 0.0005;
const CLICK_RELEASE_SECONDS: f64 = 0.01;

/// The synth patch of a click at `hz`: one oscillator, a short decay.
fn click_patch(hz: f64) -> SynthPatch {
    SynthPatch {
        osc_freq: [hz; 3],
        osc_gain: [1.0, 0.0, 0.0],
        envelope: Adsr {
            attack: CLICK_ATTACK_SECONDS,
            decay: CLICK_SECONDS,
            sustain: 0.0,
            release: CLICK_RELEASE_SECONDS,
        },
        volume: CLICK_LEVEL,
        peak: CLICK_LEVEL,
        ..SynthPatch::default()
    }
}

/// Add a click on every beat of `pass`, which starts at tick `grid_tick` of
/// what the beats count from: the song's tick, or its pattern's
/// (`Pass::offset_ticks`). Nothing is added when every strip is taken by a
/// track.
pub fn add_clicks(pass: &mut Pass, grid_tick: u64) {
    let strip = pass.strips.len();
    if strip >= MAX_TRACKS || pass.ticks == 0 {
        return;
    }
    pass.strips.push(StripSettings::default());
    let patch_base = pass.patches.len();
    pass.patches.extend([click_patch(ACCENT_HZ), click_patch(BEAT_HZ)]);
    let tick = u64::from(TICK);
    // A pass of a loop can start and end between beats.
    let end = grid_tick + u64::from(pass.ticks);
    for beat in grid_tick.div_ceil(tick)..end.div_ceil(tick) {
        let accent = beat.is_multiple_of(u64::from(BEATS_PER_MEASURE));
        let frame = pass.frame_of_tick(beat * tick - grid_tick);
        let sound = Sound::Synth(SynthStart {
            track: strip,
            patch: patch_base + usize::from(!accent),
            length_seconds: CLICK_SECONDS,
            sample: None,
        });
        pass.events.push(Event { velocity: CLICK_LEVEL as f32, ..Event::plain(frame, sound) });
    }
    // Stable: a note and a click on the same frame keep their order.
    pass.events.sort_by_key(|event| event.frame);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_falls_on_every_beat_and_the_first_of_a_measure_is_higher() {
        let mut pass = Pass { ticks: TICK * 8, frames: 8000, first_tick: u64::from(TICK) * 4, ..Pass::default() };
        add_clicks(&mut pass, u64::from(TICK) * 4);
        assert_eq!(pass.strips.len(), 1);
        let frames: Vec<u64> = pass.events.iter().map(|e| e.frame).collect();
        assert_eq!(frames, [0, 1000, 2000, 3000, 4000, 5000, 6000, 7000]);
        let patches: Vec<usize> = pass
            .events
            .iter()
            .map(|e| match e.sound {
                Sound::Synth(s) => s.patch,
                Sound::Sample(_) => usize::MAX,
            })
            .collect();
        // The pass starts on beat 4: a measure starts there and 4 beats later.
        assert_eq!(patches, [0, 1, 1, 1, 0, 1, 1, 1]);
    }

    #[test]
    fn no_click_without_a_free_strip() {
        let mut pass =
            Pass { ticks: TICK, frames: 100, strips: vec![StripSettings::default(); MAX_TRACKS], ..Pass::default() };
        add_clicks(&mut pass, 0);
        assert!(pass.events.is_empty());
    }

    /// The frame and the patch (0 the accent) of each click of a pass of
    /// `beats` beats at 1000 frames a beat, from `grid_tick`.
    fn clicks(beats: u32, grid_tick: u64) -> Vec<(u64, usize)> {
        let mut pass = Pass { ticks: TICK * beats, frames: u64::from(beats) * 1000, ..Pass::default() };
        add_clicks(&mut pass, grid_tick);
        let patch = |sound: &Sound| match sound {
            Sound::Synth(s) => s.patch,
            Sound::Sample(_) => usize::MAX,
        };
        pass.events.iter().map(|e| (e.frame, patch(&e.sound))).collect()
    }

    #[test]
    fn a_pattern_of_three_beats_has_its_accent_on_its_first_beat_every_round() {
        // Each round of the pattern is a pass that starts at its tick 0.
        assert_eq!(clicks(3, 0), [(0, 0), (1000, 1), (2000, 1)]);
    }

    #[test]
    fn a_pass_cut_between_beats_clicks_on_its_patterns_beats() {
        // A loop from a beat and a half: the next beats of the pattern are 2 and 3.
        let half = u64::from(TICK / 2);
        assert_eq!(clicks(2, 3 * half), [(500, 1), (1500, 1)]);
        // From beat 3 and a half: beat 4 starts a measure.
        assert_eq!(clicks(1, 7 * half), [(500, 0)]);
    }
}
