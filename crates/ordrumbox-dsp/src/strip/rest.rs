//! The stages of a strip that are off for a block, put at rest: a stage
//! turned back on starts from silence, or released; and the whole strip silenced.

use super::blocks::FilterBlock;
use super::{DelayLine, Dispersion, Eq, SaturationState, Strip, Svf};

impl Strip {
    /// Forget every sound held, the tails of the reverb and of the delay
    /// included (a PANIC). It writes over the whole of their memories: once, not per block.
    pub fn silence(&mut self) {
        self.filter = [Svf::default(); 2];
        self.filter_steep = [Svf::default(); 2];
        self.eq = Eq::default();
        self.saturation = SaturationState::default();
        self.rest_shaping(false, false, false);
        self.rest_reverb(false);
        self.delay.iter_mut().for_each(DelayLine::clear);
        self.delay_filter = [0.0; 2];
        self.duck_envelope = 0.0;
    }

    /// The filter's stages that `block` does not run.
    pub(super) fn rest_filter(&mut self, block: &FilterBlock) {
        if !block.on {
            self.filter = [Svf::default(); 2];
        }
        if !block.on || block.stage_2.is_none() {
            self.filter_steep = [Svf::default(); 2];
        }
    }

    /// The compressor, the bitcrusher and the hard clipper, unless on.
    pub(super) fn rest_shaping(&mut self, has_comp: bool, has_crush: bool, has_clip: bool) {
        if !has_comp {
            self.comp_reduction_db = 0.0;
        }
        if !has_crush {
            // A phase of 1 holds the first sample to come.
            self.crush_phase = 1.0;
            self.crush_hold = [0.0; 2];
        }
        if !has_clip {
            self.clip_prev = [0.0; 2];
        }
    }

    /// The reverb, unless `is_on`: its memories are cleared once, on the
    /// first block it is off, as they are long.
    pub(super) fn rest_reverb(&mut self, is_on: bool) {
        if is_on || !self.has_reverb_tail {
            self.has_reverb_tail = is_on;
            return;
        }
        self.has_reverb_tail = false;
        self.combs.iter_mut().flatten().for_each(super::Comb::clear);
        self.allpasses.iter_mut().flatten().for_each(super::Allpass::clear);
        self.predelay.clear();
        self.dispersion = [Dispersion::default(); super::DISPERSION_STAGES];
        self.gate_hold_frames = 0.0;
        self.gate_gain = 0.0;
    }
}
