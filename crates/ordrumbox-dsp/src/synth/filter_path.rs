//! The filters of a synth voice: the cutoff of each sample (moved by the
//! matrix, the filter envelope and `filter.open`), the main filter, 12 or
//! 24 dB/oct, and the second filter, serial or parallel.

use super::*;

/// What opens a voice's filter this sample, besides the matrix.
#[derive(Debug, Clone, Copy)]
pub(super) struct Opening {
    /// The depth of the filter envelope, 0 or more.
    pub(super) envelope_amount: f64,
    /// `filter.open`: a share of the way to the top.
    pub(super) open: f64,
}

/// When a sample of a note plays, seconds.
#[derive(Debug, Clone, Copy)]
pub(super) struct NoteClock {
    /// On the engine clock.
    pub(super) time: f64,
    /// From the note's start.
    pub(super) since_start: f64,
}

impl SynthVoice {
    /// The filter cutoff of this sample, Hz: the patch's, moved by the matrix,
    /// opened (or closed, inverted) by the filter envelope and opened by
    /// `filter.open` ([`Opening`]).
    #[inline]
    pub(super) fn cutoff(
        &mut self,
        p: &SynthPatch,
        mods: &Mods,
        env: &Adsr,
        opening: Opening,
        clock: NoteClock,
    ) -> f64 {
        let Opening { envelope_amount: filter_env_amount, open: filter_open } = opening;
        let NoteClock { time, since_start: t } = clock;
        let mut cutoff = modulated(mods, p.filter_freq, Slot::Filter);
        if !p.bypass.filter_env
            && filter_env_amount > SILENT
            && let Some(level) = self.filter_env_level(p, env, time, t)
        {
            let depth = filter_env_amount * level;
            let is_inverted = p.filter_env.is_inverted;
            cutoff = match p.filter_env.curve {
                FilterEnvCurve::Linear if is_inverted => cutoff - (cutoff - crate::MIN_FILTER_FREQ).max(0.0) * depth,
                FilterEnvCurve::Linear => cutoff + (crate::MAX_FILTER_FREQ - cutoff) * depth,
                FilterEnvCurve::Octaves => {
                    let end = if is_inverted { crate::MIN_FILTER_FREQ } else { crate::MAX_FILTER_FREQ };
                    octaves_towards(cutoff, end, depth)
                }
            };
        }
        if filter_open.abs() > SILENT {
            cutoff += (crate::MAX_FILTER_FREQ - cutoff) * filter_open;
        }
        cutoff
    }

    /// The filter envelope's level (0–1) at `t`, moved on by a sample; `None` once it is over.
    #[inline]
    pub(super) fn filter_env_level(&mut self, p: &SynthPatch, env: &Adsr, time: f64, t: f64) -> Option<f64> {
        match p.filter_env.adsr {
            None => (!self.filter_env.is_idle()).then(|| self.filter_env.step(t, env.attack, env.decay)),
            Some(adsr) => {
                if self.is_released(time) {
                    self.filter_adsr.release(t);
                }
                (!self.filter_adsr.is_idle()).then(|| self.filter_adsr.step(t, adsr, 0.0, 1.0, |norm| norm))
            }
        }
    }

    /// Whether the filter envelope still moves the cutoff.
    #[inline]
    pub(super) fn is_filter_env_running(&self, p: &SynthPatch) -> bool {
        if p.filter_env.adsr.is_some() { !self.filter_adsr.is_idle() } else { !self.filter_env.is_idle() }
    }

    /// The second filter's output (left, right): in series, `first` (the
    /// first filter's output) through it; in parallel, `dry` (the first
    /// filter's input) through it, mixed with `first` at the balance. At the
    /// block's coefficient and gains unless the matrix moves them, then at each
    /// sample's, as in [`Self::filter`].
    #[inline]
    pub(super) fn filter_2nd(
        &mut self,
        b: &Block,
        mods: &Mods,
        stage: &Filter2Stage,
        first: [f64; 2],
        dry: [f64; 2],
    ) -> [f64; 2] {
        let coefficients = if is_moved(mods, Slot::Filter2) {
            coefficients(cutoff_coefficient(modulated(mods, stage.freq, Slot::Filter2), b.sample_rate), stage.k)
        } else {
            stage.coefficients
        };
        let x = match stage.routing {
            Filter2Routing::Serial => first,
            Filter2Routing::Parallel => self.dry_beside(b, dry),
        };
        let left = tap(self.filter2.step(x[0], &coefficients), stage.weights);
        let right = if b.is_stereo { tap(self.filter2_right.step(x[1], &coefficients), stage.weights) } else { left };
        if stage.routing == Filter2Routing::Serial {
            return [left, right];
        }
        let [first_gain, second_gain] = if is_moved(mods, Slot::Filter2Balance) {
            balance_gains(modulated(mods, stage.balance, Slot::Filter2Balance))
        } else {
            stage.gains
        };
        [first[0] * first_gain + left * second_gain, first[1] * first_gain + right * second_gain]
    }

    /// The input of a second filter in parallel, as late as the warm filter it is mixed with.
    #[inline]
    fn dry_beside(&mut self, b: &Block, dry: [f64; 2]) -> [f64; 2] {
        let Some(stages) = b.warm_stages.filter(|_| !self.patch.bypass.filter) else {
            return dry;
        };
        let [left, right] = &mut self.warm_filters;
        let first = left.beside(dry[0], &stages);
        [first, if b.is_stereo { right.beside(dry[1], &stages) } else { first }]
    }

    /// `x` (left, right) through the main filter at `cutoff` Hz. The
    /// coefficients are the block's unless an LFO or an envelope moves them
    /// (`is_swept`) for this sample: a cutoff held for a block would step, as
    /// an envelope opens in a millisecond and an LFO goes up to 100 Hz, and
    /// it costs little (measured: 2 ns a frame of 31). The right channel has its own filter
    /// when the layers are spread, else it is the left one.
    #[inline]
    pub(super) fn filter(&mut self, b: &Block, mods: &Mods, x: [f64; 2], cutoff: f64, is_swept: bool) -> [f64; 2] {
        let is_modulated = is_swept || is_moved(mods, Slot::Filter) || is_moved(mods, Slot::FilterQ);
        let q = if is_modulated {
            within(modulated(mods, b.q, Slot::FilterQ), crate::MIN_SYNTH_Q, crate::MAX_SYNTH_Q)
        } else {
            b.q
        };
        if let Some(at_rest) = b.warm_stages {
            let stages = if is_modulated {
                WarmStages::new(cutoff, q, b.filter_mode, b.filter_weights, b.is_steep, b.sample_rate)
            } else {
                at_rest
            };
            let [left, right] = &mut self.warm_filters;
            let first = left.step(x[0], &stages);
            return [first, if b.is_stereo { right.step(x[1], &stages) } else { first }];
        }
        let stages = if is_modulated {
            FilterStages::new(cutoff_coefficient(cutoff, b.sample_rate), 1.0 / q, b.filter_mode, b.is_steep)
        } else {
            b.filter_stages
        };
        let left = filter_channel(&mut self.filter, &mut self.filter_steep, b, &stages, x[0]);
        let right = if b.is_stereo {
            filter_channel(&mut self.filter_right, &mut self.filter_steep_right, b, &stages, x[1])
        } else {
            left
        };
        [left, right]
    }
}

/// `x` through the filter stages `first` and `second` (24 dB/oct only), at `stages`.
#[inline]
fn filter_channel(first: &mut Svf, second: &mut Svf, b: &Block, stages: &FilterStages, x: f64) -> f64 {
    let stage_1 = tap(first.step(x, &stages.first), b.filter_weights);
    if !b.is_steep {
        return stage_1;
    }
    tap(second.step(stage_1, &stages.second), b.filter_weights) * stages.gain_2
}
