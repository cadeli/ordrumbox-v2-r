//! The notes of a step in the grid: which they are, and the share of the
//! step's cell each takes — side by side, in the track's order (as in the
//! lane), when several are stacked.

use crate::panel::Rect;
use ordrumbox_core::{Note, Track};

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

/// The marks along the top of a note's `slice` that tell which parameters it
/// locks: the filter's in the left third, the reverb's in the middle, the
/// delay's in the right, each `thickness` high; none for a note without a lock.
#[must_use]
pub fn lock_marks(slice: Rect, note: &Note, thickness: i32) -> Vec<Rect> {
    let height = thickness.clamp(1, (slice.h / 2).max(1));
    let locks = [note.filter_lock.is_some(), note.reverb_lock.is_some(), note.delay_lock.is_some()];
    let third = |i: i32| slice.x + slice.w * i / 3;
    (0..3)
        .zip(locks)
        .filter(|&(_, locked)| locked)
        .map(|(i, _)| Rect::new(third(i), slice.y, (third(i + 1) - third(i)).max(1), height))
        .collect()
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

    #[test]
    fn a_locked_note_is_marked_by_the_parameter_it_locks() {
        let slice = Rect::new(30, 10, 12, 20);
        let mut note = Note::default();
        assert!(lock_marks(slice, &note, 2).is_empty(), "no lock, no mark");
        note.reverb_lock = Some(0.5);
        assert_eq!(lock_marks(slice, &note, 2), [Rect::new(34, 10, 4, 2)]);
        note.filter_lock = Some(0.2);
        note.delay_lock = Some(0.1);
        let marks = lock_marks(slice, &note, 2);
        assert_eq!(marks.iter().map(|m| m.x).collect::<Vec<_>>(), [30, 34, 38]);
        assert_eq!(lock_marks(Rect::new(0, 0, 1, 1), &note, 5).len(), 3, "a tiny cell keeps its marks");
    }
}
