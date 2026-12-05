//! The notes of a step in the grid: which they are, and the share of the
//! step's cell each takes — side by side, in the track's order (as in the
//! lane), when several are stacked.

use crate::panel::Rect;
use ordrumbox_core::Track;

/// The notes of `track` on step `step` of beat `beat`: their indices.
#[must_use]
pub fn step_notes(track: &Track, beat: i32, step: i32) -> Vec<usize> {
    track.notes.iter().enumerate().filter(|(_, n)| n.beat == beat && n.step == step).map(|(i, _)| i).collect()
}

/// The share of `cell` of note `index` of the `count` on its step, `gap`
/// pixels apart when they leave room for it.
#[must_use]
pub fn note_slice(cell: Rect, index: usize, count: usize, gap: i32) -> Rect {
    let count = count.max(1) as i32;
    let index = (index as i32).min(count - 1);
    let left = |i: i32| cell.x + cell.w * i / count;
    let (x, next) = (left(index), left(index + 1));
    let gap = if index + 1 < count && next - x > 2 * gap { gap } else { 0 };
    Rect::new(x, cell.y, (next - x - gap).max(1), cell.h)
}

/// Which of the `count` notes of a cell is under `x`.
#[must_use]
pub fn slice_at(cell: Rect, x: i32, count: usize) -> usize {
    let at = i64::from(x - cell.x).max(0) * count as i64 / i64::from(cell.w.max(1));
    usize::try_from(at).unwrap_or(0).min(count.saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacked_notes_share_their_cell_and_the_pointer_finds_each() {
        let cell = Rect::new(100, 10, 20, 30);
        assert_eq!(note_slice(cell, 0, 1, 1), cell);
        let slices: Vec<Rect> = (0..3).map(|i| note_slice(cell, i, 3, 1)).collect();
        for pair in slices.windows(2) {
            assert!(pair[0].x + pair[0].w < pair[1].x, "apart: {pair:?}");
        }
        assert_eq!(slices[2].x + slices[2].w, cell.x + cell.w);
        for (i, slice) in slices.iter().enumerate() {
            assert_eq!(slice_at(cell, slice.x + slice.w / 2, 3), i);
        }
        assert_eq!((slice_at(cell, 0, 3), slice_at(cell, 999, 3)), (0, 2));
    }
}
