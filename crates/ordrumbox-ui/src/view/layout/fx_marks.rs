//! The marks of a row's effects under its volume slider: where each one sits,
//! and which one the mouse is on.

use super::Layout;
use crate::editors::FX_COUNT;
use crate::panel::Rect;

/// A mark of an effect under a row's volume slider, its gap to the next, and
/// its gap under the slider's centre (the handle reaches 4 under it).
const FX_MARK: (i32, i32) = (5, 2);
const FX_MARK_GAP: i32 = 2;
const FX_MARK_TOP: i32 = 5;

impl Layout {
    /// The mark of effect `effect` (an index of `editors::FX_DEFS`) of row
    /// `track`, under its volume slider's handle; none in a row too short for it.
    #[must_use]
    pub fn fx_mark_rect(&self, track: usize, effect: usize) -> Option<Rect> {
        let s = self.scale;
        let slider = self.volume_rect(track);
        let (w, h) = (FX_MARK.0 * s, FX_MARK.1 * s);
        let x = slider.x + i32::try_from(effect).ok()?.checked_mul((FX_MARK.0 + FX_MARK_GAP) * s)?;
        let y = slider.y + slider.h / 2 + FX_MARK_TOP * s;
        (y + h <= self.row_top(track) + self.row - s.px()).then(|| Rect::new(x, y, w, h))
    }

    /// The effect whose mark of row `track` is at `(x, y)`, and its mark: the
    /// mark with the gap around it, so that a mark this small is easy to hit.
    #[must_use]
    pub fn fx_mark_at(&self, track: usize, x: i32, y: i32) -> Option<(usize, Rect)> {
        let gap = FX_MARK_GAP * self.scale;
        (0..FX_COUNT).find_map(|effect| {
            let mark = self.fx_mark_rect(track, effect)?;
            Rect::new(mark.x, mark.y - gap, mark.w + gap, mark.h + 2 * gap).contains(x, y).then_some((effect, mark))
        })
    }
}
