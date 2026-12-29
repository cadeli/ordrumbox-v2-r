//! The sub-oscillator: a plain wave locked to oscillator 1, at its pitch or
//! one or two octaves below. It goes through the filter with the
//! oscillators, or past it, straight to the amplitude envelope: the low end
//! then stays whole whatever the filter and the drive do.

use super::oscillator::{SQUARE_WIDTH, oscillator, phase_step};
use super::patch::SynthPatch;
use super::{Block, Mods, SILENT, Slot, SynthVoice, modulated, within};

/// The octaves the sub-oscillator may sound from oscillator 1.
pub const SUB_OCTAVE_RANGE: (f64, f64) = (-2.0, 0.0);

/// The cycles of oscillator 1 one of a sub `octave` octaves from it lasts.
pub(super) fn sub_cycles(octave: f64) -> f64 {
    (-within(octave.round(), SUB_OCTAVE_RANGE.0, SUB_OCTAVE_RANGE.1)).exp2()
}

impl SynthVoice {
    /// The sub-oscillator where oscillator 1, at `frequency` Hz, stands, at
    /// its gain. It starts each note at 0, whatever oscillator 1's own phase.
    #[inline]
    pub(super) fn sub(&self, p: &SynthPatch, b: &Block, mods: &Mods, frequency: f64) -> f64 {
        let gain = if p.bypass.osc[0] { 0.0 } else { within(modulated(mods, p.sub_gain, Slot::SubGain), 0.0, 1.0) };
        if gain <= SILENT {
            return 0.0;
        }
        let cycles = b.sub_cycles;
        // Within a cycle of the sub, but for the oscillator's own phase: one step back brings it in.
        let since_start =
            crate::wrap(self.osc_cycle[0][0], cycles) + self.phase[0][0] - crate::wrap(p.osc_phase[0], 1.0);
        let phase = if since_start < 0.0 { since_start + cycles } else { since_start } * b.sub_share;
        let dt = phase_step(frequency, b.sample_rate).abs() * b.sub_share;
        oscillator(b.tables, p.sub_wave, phase, dt, 0.0, SQUARE_WIDTH) * gain
    }
}

#[cfg(test)]
mod tests {
    use super::super::patch::SynthBypass;
    use super::*;
    use ordrumbox_test_support::rms;

    /// The end of a held second of the sub alone, under `patch`'s filter, oscillator 1 at 100 Hz.
    fn sub_alone(patch: SynthPatch) -> Vec<f32> {
        let bypass = SynthBypass { env: true, ..SynthBypass::default() };
        let patch =
            SynthPatch { osc_freq: [100.0; 3], osc_gain: [0.0; 3], sub_gain: 1.0, volume: 1.0, bypass, ..patch };
        let mut voice = SynthVoice::default();
        voice.start(&patch, 0, 0.0, 1);
        let (mut left, mut right) = (vec![0.0; 48_000], vec![0.0; 48_000]);
        voice.render(48_000.0, 0, &[], &mut left, &mut right);
        left.split_off(24_000)
    }

    #[test]
    fn the_sub_sounds_at_its_octave() {
        for (octave, cycles) in [(0.0, 50), (-1.0, 25), (-2.0, 12)] {
            let out = sub_alone(SynthPatch { sub_octave: octave, is_sub_direct: true, ..SynthPatch::default() });
            let rising = out.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count();
            assert!(rising.abs_diff(cycles) <= 1, "octave {octave}: {rising} cycles in half a second");
        }
    }

    #[test]
    fn a_direct_sub_ignores_the_filter_and_the_drive() {
        let closed = SynthPatch { filter_freq: 20.0, drive: 1.0, ..SynthPatch::default() };
        let open = SynthPatch { filter_freq: 20_000.0, drive: 0.0, ..closed };
        let direct = |patch: SynthPatch| sub_alone(SynthPatch { is_sub_direct: true, ..patch });
        assert_eq!(direct(closed), direct(open));
        assert!(rms(&sub_alone(closed)) < 0.7 * rms(&direct(closed)), "through the filter, it is cut");
    }

    #[test]
    fn the_phase_of_oscillator_1_does_not_move_the_sub() {
        let sub = |phase: f64| {
            sub_alone(SynthPatch { osc_phase: [phase, 0.0, 0.0], is_sub_direct: true, ..SynthPatch::default() })
        };
        for phase in [0.5, 1.0] {
            let gap = sub(0.0).iter().zip(sub(phase)).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(gap < 1e-5, "phase {phase}: {gap}");
        }
    }
}
