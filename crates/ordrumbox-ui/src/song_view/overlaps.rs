//! Clips of a row that lie over each other: the measures they share are
//! marked, since the one drawn last hides the other.

use super::*;

/// Height of the mark of an overlap, at the clips' foot (scale units).
const MARK: i32 = 3;

/// The marks over the clips of `song` drawn by `view`.
pub(super) fn draw(canvas: &mut Canvas, view: &SongView, song: &Song, layout: &SongLayout) {
    let s = layout.scale;
    for (i, a) in song.clips.iter().enumerate() {
        let Some(over) = layout.clip_rect(view, i) else { continue };
        let others = song.clips.iter().enumerate().skip(i + 1).filter(|(_, b)| b.pattern_id == a.pattern_id);
        for r in others.filter_map(|(j, _)| intersection(over, layout.clip_rect(view, j)?)) {
            canvas.fill_rect(r.x, r.y, s.px(), r.h, ORPHAN);
            canvas.fill_rect(r.right() - s.px(), r.y, s.px(), r.h, ORPHAN);
            canvas.fill_rect(r.x, r.bottom() - MARK * s, r.w, MARK * s, ORPHAN);
        }
    }
}

/// What `a` and `b`, of one row, share across.
fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let (left, right) = (a.x.max(b.x), (a.right()).min(b.right()));
    (a.y == b.y && right > left).then(|| Rect::new(left, a.y, right - left, a.h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_clips_of_a_row_share_what_lies_over() {
        let a = Rect::new(10, 5, 20, 8);
        assert_eq!(intersection(a, Rect::new(25, 5, 20, 8)), Some(Rect::new(25, 5, 5, 8)));
        assert_eq!(intersection(a, Rect::new(30, 5, 20, 8)), None);
        assert_eq!(intersection(a, Rect::new(10, 30, 20, 8)), None);
    }
}
