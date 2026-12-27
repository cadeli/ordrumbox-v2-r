//! The LFO of a lane's instrument over the lane: its wave where the song plays
//! the instrument and the lane sets nothing, as there the LFO has the control.

use ordrumbox_core::automation::{AutomationLane, AutomationTarget};
use ordrumbox_core::song::BEATS_PER_MEASURE;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Song, Track};
use ordrumbox_engine::pass::song_strips;

use super::SongView;
use crate::editors::{LfoView, lfo_index};
use crate::lfo_wave::WaveColumn;
use crate::scale::Scale;

/// The LFOs that move the control of a lane along the song.
#[derive(Debug)]
pub(super) struct LaneWaves<'a> {
    target: AutomationTarget,
    /// Each with the measures it plays over, from the first to before the last.
    spans: Vec<(f64, f64, LfoView<'a>)>,
}

impl<'a> LaneWaves<'a> {
    /// Those of `lane` in `song`, the song of `view`.
    pub(super) fn new(view: &SongView<'a>, song: &Song, lane: &AutomationLane) -> Self {
        let target = lane.target();
        let Some(index) = lfo_index(target.track_key()) else { return Self { target, spans: Vec::new() } };
        let patterns = view.patterns;
        let is_named = |track: &&Track| track.name == lane.instrument();
        // The song plays an instrument with the settings of its first track;
        // a note is moved by the LFOs of its own.
        let is_of_notes = matches!(target, AutomationTarget::Transpose | AutomationTarget::Probability);
        let strip = song_strips(song, patterns).into_iter().map(|(p, t)| &patterns[p].tracks[t]).find(is_named);
        let spans = song.clips.iter().filter(|clip| !song.is_row_silent(&clip.pattern_id)).filter_map(|clip| {
            let pattern = patterns.iter().find(|pattern| pattern.id == clip.pattern_id)?;
            let own = pattern.tracks.iter().find(is_named)?;
            let track = if is_of_notes { own } else { strip? };
            let lfo = LfoView::new(track, index).filter(|lfo| lfo.is_on() && lfo.unheard().is_none())?;
            Some((f64::from(clip.start_measure), clip.end_measure(), lfo))
        });
        Self { target, spans: spans.collect() }
    }

    /// Whether the control has no LFO in the song.
    pub(super) fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// What plays from measure `from` to measure `to`, a pixel apart.
    pub(super) fn column(&self, from: f64, to: f64, s: Scale) -> Option<WaveColumn> {
        let (.., lfo) = self.spans.iter().find(|&&(start, end, _)| (start..end).contains(&from))?;
        let ticks = f64::from(BEATS_PER_MEASURE * TICK);
        Some(WaveColumn::new(lfo, (from * ticks, to * ticks), |value| self.target.from_control(value), s))
    }
}
