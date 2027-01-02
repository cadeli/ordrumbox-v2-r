//! What is worked out of the samples' sound, once for each: the analysis the
//! track editor shows, and the traits that place a sound on the map. Both are
//! asked for wherever the layout is, by a click as by a frame.

use std::cell::RefCell;
use std::collections::HashMap;

use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::analysis::{Analysis, SoundTraits, analyze, sound_traits};

/// The analyses and the traits of the samples asked for so far, by path.
#[derive(Debug, Default)]
pub(crate) struct SampleAnalyses {
    analyses: RefCell<HashMap<String, Analysis>>,
    traits: RefCell<HashMap<String, SoundTraits>>,
}

impl SampleAnalyses {
    /// The analysis of the sample of `path`, which plays `buffer`.
    pub(crate) fn analysis_of(&self, path: &str, buffer: &SampleBuffer) -> Analysis {
        self.analyses.borrow_mut().entry(path.to_owned()).or_insert_with(|| analyze(buffer)).clone()
    }

    /// The traits of the sample of `path`, which plays `buffer`.
    pub(crate) fn traits_of(&self, path: &str, buffer: &SampleBuffer) -> SoundTraits {
        *self.traits.borrow_mut().entry(path.to_owned()).or_insert_with(|| sound_traits(buffer))
    }

    /// The samples changed: nothing worked out of them holds any more.
    pub(crate) fn forget(&mut self) {
        self.analyses.get_mut().clear();
        self.traits.get_mut().clear();
    }
}
