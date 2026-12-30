//! Where the cycles of a voice's oscillators start, and a note that starts
//! them again over one still sounding: the step this leaves in the output
//! fades out instead of clicking.

use super::oscillator::noise_seed;
use super::patch::SynthPatch;
use super::unison::start_phases;
use super::{MAX_UNISON, SynthVoice};

/// The seconds the step of a restart takes to fall to a hundredth of itself.
pub(super) const DECLICK_SECONDS: f64 = 0.01;
/// A step under this is over.
const DECLICK_END: f64 = 1e-6;

/// The step a restart leaves between two samples of the output, faded out
/// from the first: left and right.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Declick {
    /// The last output, which the first sample after a restart goes on from.
    last: [f64; 2],
    /// What is left of the step.
    offset: [f64; 2],
    /// Whether the next sample is the first after a restart.
    is_armed: bool,
}

impl Declick {
    /// `x` with what is left of the step, of which a sample keeps the share `fall`.
    #[inline]
    pub(super) fn apply(&mut self, x: [f64; 2], fall: f64) -> [f64; 2] {
        if self.is_armed {
            self.is_armed = false;
            self.offset = [self.last[0] - x[0], self.last[1] - x[1]];
        }
        self.last = [x[0] + self.offset[0], x[1] + self.offset[1]];
        self.offset = self.offset.map(|left| if left.abs() > DECLICK_END { left * fall } else { 0.0 });
        self.last
    }
}

/// The phase each layer of each oscillator of `patch` starts note `serial`
/// at: the oscillator's own, and for a unison its layers apart (the saws of
/// a supersaw do not rise together), the same way for every note when the
/// cycles restart with each.
fn note_phases(patch: &SynthPatch, serial: u64) -> [[f64; MAX_UNISON]; 3] {
    let seed = noise_seed(if patch.is_phase_restarted { 0 } else { serial });
    std::array::from_fn(|n| {
        let layers =
            if patch.unison_count > 1 { start_phases(seed.rotate_left(8 * n as u32 + 5)) } else { [0.0; MAX_UNISON] };
        layers.map(|phase| crate::wrap(phase + patch.osc_phase[n], 1.0))
    })
}

impl SynthVoice {
    /// Start the cycles of the oscillators for note `serial` of `patch`.
    pub(super) fn start_cycles(&mut self, patch: &SynthPatch, serial: u64) {
        self.phase = note_phases(patch, serial);
        self.osc_cycle = [[0.0; MAX_UNISON]; 3];
    }

    /// Start them again under a note that plays over this voice, whose
    /// output goes on from where it stood.
    pub(super) fn restart_cycles(&mut self, patch: &SynthPatch, serial: u64) {
        self.start_cycles(patch, serial);
        self.declick.is_armed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::super::Retrigger;
    use super::super::patch::{SynthBypass, VoiceMode};
    use super::*;
    use crate::lfo::Wave;

    const RATE: f64 = 48_000.0;

    /// The left side of `frames` frames of `voice` from clock frame `first_frame`.
    fn render(voice: &mut SynthVoice, first_frame: u64, frames: usize) -> Vec<f32> {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        voice.render(RATE as f32, first_frame, &[], &mut left, &mut right);
        left
    }

    /// Two saws at 65 Hz, 6 cents apart, unfiltered, in mono.
    fn two_saws(is_phase_restarted: bool) -> SynthPatch {
        SynthPatch {
            osc_freq: [65.0; 3],
            osc_gain: [0.5, 0.5, 0.0],
            osc_wave: [Wave::Sawtooth; 3],
            osc_detune: [0.0, 6.0, 0.0],
            volume: 1.0,
            voice_mode: VoiceMode::Mono,
            is_phase_restarted,
            bypass: SynthBypass { filter: true, env: true, ..SynthBypass::default() },
            ..SynthPatch::default()
        }
    }

    /// How far a note played over another at 2.21 s is from the first, once the restart's step is over.
    fn difference_between_notes(is_phase_restarted: bool) -> f32 {
        let patch = two_saws(is_phase_restarted);
        let mut voice = SynthVoice::default();
        voice.start(&patch, 0, 0.0, 1);
        let frames = 106_080;
        let first = render(&mut voice, 0, frames);
        voice.retrigger(&patch, frames as f64 / RATE, 2, Retrigger::Glide);
        let second = render(&mut voice, frames as u64, 4_800);
        first[2_400..4_800].iter().zip(&second[2_400..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn restarted_cycles_make_every_note_sound_the_same() {
        assert!(difference_between_notes(true) < 1e-3, "{}", difference_between_notes(true));
        assert!(difference_between_notes(false) > 0.1, "{}", difference_between_notes(false));
    }

    #[test]
    fn a_restart_does_not_click() {
        // A lone sine cut at its top: the step would be its whole peak.
        let patch =
            SynthPatch { osc_freq: [100.0; 3], osc_gain: [1.0, 0.0, 0.0], osc_wave: [Wave::Sine; 3], ..two_saws(true) };
        let mut voice = SynthVoice::default();
        voice.start(&patch, 0, 0.0, 1);
        let before = render(&mut voice, 0, 600);
        voice.retrigger(&patch, 600.0 / RATE, 2, Retrigger::Glide);
        let after = render(&mut voice, 600, 4_800);
        let out: Vec<f32> = before.into_iter().chain(after).collect();
        let peak = out.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
        let largest_step = out.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
        assert!(largest_step < 0.05 * peak, "{largest_step} against a peak of {peak}");
    }

    #[test]
    fn a_legato_note_keeps_the_cycles_going() {
        let patch = two_saws(true);
        let mut voice = SynthVoice::default();
        voice.start(&patch, 0, 0.0, 1);
        render(&mut voice, 0, 1_000);
        let phases = voice.phase;
        voice.retrigger(&patch, 1_000.0 / RATE, 2, Retrigger::Legato);
        assert_eq!(voice.phase, phases);
    }

    #[test]
    fn an_oscillator_starts_at_its_phase() {
        let patch = SynthPatch { osc_phase: [0.0, 0.5, 0.25], ..two_saws(false) };
        assert_eq!(note_phases(&patch, 1).map(|layers| layers[0]), [0.0, 0.5, 0.25]);
        let layered = SynthPatch { unison_count: 4, ..patch };
        assert_eq!(note_phases(&layered, 1).map(|layers| layers[0]), [0.0, 0.5, 0.25], "the layer on the pitch");
        assert_ne!(note_phases(&layered, 1), note_phases(&layered, 2));
        let restarted = SynthPatch { is_phase_restarted: true, ..layered };
        assert_eq!(note_phases(&restarted, 1), note_phases(&restarted, 2));
    }

    #[test]
    fn both_sides_go_on_from_where_they_stood() {
        let mut declick = Declick::default();
        assert_eq!(declick.apply([0.5, -0.25], 0.5), [0.5, -0.25]);
        declick.is_armed = true;
        assert_eq!(declick.apply([0.0, 0.5], 0.5), [0.5, -0.25], "as the last sample");
        assert_eq!(declick.apply([0.0, 0.5], 0.5), [0.25, 0.125], "half of the step left");
    }
}
