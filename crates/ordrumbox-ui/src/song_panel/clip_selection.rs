//! The clips of the song selected and copied. A clip is known by its pattern
//! and its first measure, so that an edit, an undo or another song never
//! leaves another clip selected in its place.

use ordrumbox_core::{Song, SongClip};

use super::clip_drag::LassoArea;
use crate::song_view::Row;

/// The clips selected, those a lasso began with, and those copied.
#[derive(Debug, Default)]
pub(crate) struct ClipSelection {
    /// The clips selected, each by its pattern and its first measure.
    keys: Vec<(String, u32)>,
    /// The clips selected before a lasso held with Shift, by their index.
    lasso_base: Vec<usize>,
    /// The clips copied, their starts counted from the first one's.
    copied: Vec<SongClip>,
}

impl ClipSelection {
    /// The indices of the clips selected that are still in `song`, in its order.
    pub(crate) fn indices(&self, song: &Song) -> Vec<usize> {
        let mut wanted: Vec<&(String, u32)> = self.keys.iter().collect();
        song.clips
            .iter()
            .enumerate()
            .filter(|(_, clip)| {
                // Each key takes one clip: twins are selected one by one.
                let at = wanted.iter().position(|(id, start)| *id == clip.pattern_id && *start == clip.start_measure);
                at.map(|at| wanted.swap_remove(at)).is_some()
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// `clips` selected, and no other.
    pub(crate) fn select(&mut self, clips: &[SongClip]) {
        self.keys = clips.iter().map(|clip| (clip.pattern_id.clone(), clip.start_measure)).collect();
    }

    /// No clip selected.
    pub(crate) fn clear(&mut self) {
        self.keys.clear();
    }

    /// A lasso begins, which keeps the clips of `base` selected.
    pub(crate) fn start_lasso(&mut self, base: &[usize]) {
        self.lasso_base = base.to_vec();
    }

    /// The clips of `song`, drawn in `rows`, that the lasso touches, with those it began with.
    pub(crate) fn lassoed(&self, song: &Song, rows: &[Row], ((a_row, a), (b_row, b)): LassoArea) -> Vec<usize> {
        let (low, high) = (f64::from(a.min(b)), f64::from(a.max(b)) + 1.0);
        let is_touched = |clip: &SongClip| {
            let row = rows.iter().position(|row| row.id == clip.pattern_id);
            row.is_some_and(|row| (a_row.min(b_row)..=a_row.max(b_row)).contains(&row))
                && f64::from(clip.start_measure) < high
                && clip.end_measure() > low
        };
        let clips = song.clips.iter().enumerate();
        clips.filter(|&(i, clip)| self.lasso_base.contains(&i) || is_touched(clip)).map(|(i, _)| i).collect()
    }

    /// `block` copied in the place of the clips copied before; whether it held one.
    pub(crate) fn copy(&mut self, mut block: Vec<SongClip>) -> bool {
        let Some(first) = block.iter().map(|clip| clip.start_measure).min() else { return false };
        for clip in &mut block {
            clip.start_measure -= first;
        }
        self.copied = block;
        true
    }

    /// The clips copied, their starts counted from the first one's.
    pub(crate) fn copied(&self) -> &[SongClip] {
        &self.copied
    }
}
