//! Where the synth editor's cards go: in rows, left to right in their order,
//! each row filled to the full width (its cards share the room left at its
//! end, by their widths) and each card as tall as its row, so that the cards
//! make one block with straight edges, as on a hardware panel. A card of a
//! fixed width takes no share.

use crate::panel::Rect;

/// The size a card needs, and whether it keeps its width in its row
/// (it takes no share of the room, unless no card of the row grows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Size {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) is_fixed: bool,
}

impl From<(i32, i32)> for Size {
    fn from((w, h): (i32, i32)) -> Self {
        Self { w, h, is_fixed: false }
    }
}

/// The places of cards of sizes `sizes` (width, height), in their order, in
/// `area`, `gap` apart: one rect each, at least as large as its size.
#[must_use]
pub(crate) fn place(sizes: &[Size], area: Rect, gap: i32) -> Vec<Rect> {
    let mut rects = Vec::with_capacity(sizes.len());
    let mut row_top = area.y;
    let mut rest = sizes;
    loop {
        let count = row_len(rest, area.w, gap);
        if count == 0 {
            break;
        }
        let (cards, after) = rest.split_at(count);
        let h = cards.iter().map(|size| size.h).max().unwrap_or(0);
        rects.extend(fill(cards, (area.x, row_top), area.w, h, gap));
        row_top += h + gap;
        rest = after;
    }
    rects
}

/// How many of `sizes` the next row holds: as many as fit in `width`, at
/// least one (none when there is none).
fn row_len(sizes: &[Size], width: i32, gap: i32) -> usize {
    let mut right = -gap;
    let fit = sizes.iter().take_while(|size| {
        right += gap + size.w;
        right <= width
    });
    fit.count().max(sizes.len().min(1))
}

/// The cards of one row from `(x, top)`, `h` high, those that grow widened
/// by their share of the room up to `width`, in proportion to their widths
/// (the last that grows takes what does not divide; the last card, when
/// none grows).
fn fill(cards: &[Size], (x, top): (i32, i32), width: i32, h: i32, gap: i32) -> Vec<Rect> {
    let count = i32::try_from(cards.len()).unwrap_or(i32::MAX);
    let total: i32 = cards.iter().map(|size| size.w).sum();
    let room = (width - total - gap * (count - 1).max(0)).max(0);
    let growing: i32 = cards.iter().filter(|size| !size.is_fixed).map(|size| size.w).sum();
    let last = cards.iter().rposition(|size| !size.is_fixed).unwrap_or(cards.len().saturating_sub(1));
    let mut left = x;
    let mut given = 0;
    let mut rects = Vec::with_capacity(cards.len());
    for (i, size) in cards.iter().enumerate() {
        let share = if i == last {
            room - given
        } else if size.is_fixed {
            0
        } else {
            // Within i32: room × w is at most the area's width squared.
            i32::try_from(i64::from(room) * i64::from(size.w) / i64::from(growing.max(1))).unwrap_or(0)
        };
        given += share;
        rects.push(Rect::new(left, top, size.w + share, h));
        left += size.w + share + gap;
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_filled_to_the_width_and_cards_to_their_row() {
        let sizes = [(100, 50), (80, 30), (120, 40), (60, 60), (100, 20)];
        let rects = place(&sizes.map(Size::from), Rect::new(10, 20, 300, 500), 8);
        // 100 + 80 + 120 and their gaps: 316, too wide for 300.
        let rows: Vec<_> = rects.iter().map(|r| r.y).collect();
        assert_eq!(rows, [20, 20, 78, 78, 78]);
        for (i, r) in rects.iter().enumerate() {
            assert!(r.w >= sizes[i].0 && r.h >= sizes[i].1, "{i}: {r:?}");
        }
        assert_eq!(rects[0].h, 50, "as tall as its row");
        assert_eq!(rects[1].h, 50);
        assert_eq!(rects[3].h, 60);
        // Every row ends at the area's right edge, its cards `gap` apart.
        for pair in rects.windows(2).filter(|p| p[0].y == p[1].y) {
            assert_eq!(pair[0].x + pair[0].w + 8, pair[1].x);
        }
        assert_eq!(rects[1].x + rects[1].w, 310);
        assert_eq!(rects[4].x + rects[4].w, 310);
    }

    #[test]
    fn a_card_wider_than_the_area_has_a_row_of_its_own() {
        let rects = place(&[(100, 10), (100, 10)].map(Size::from), Rect::new(0, 0, 50, 100), 4);
        assert_eq!(rects, [Rect::new(0, 0, 100, 10), Rect::new(0, 14, 100, 10)]);
        assert!(place(&[], Rect::new(0, 0, 50, 100), 4).is_empty());
    }

    #[test]
    fn a_card_of_a_fixed_width_takes_no_share_of_the_room() {
        let fixed = |w, h| Size { w, h, is_fixed: true };
        let sizes = [Size::from((100, 20)), fixed(60, 20), Size::from((100, 20)), fixed(80, 20)];
        let rects = place(&sizes, Rect::new(0, 0, 400, 100), 10);
        assert_eq!((rects[1].w, rects[3].w), (60, 80), "the fixed cards keep their width");
        assert_eq!(rects[0].w + rects[2].w, 400 - 60 - 80 - 30, "the others share the room");
        assert_eq!(rects[3].x + rects[3].w, 400);
        // A row of fixed cards still reaches the right edge: its last card takes the room.
        let rects = place(&[fixed(50, 10), fixed(50, 10)], Rect::new(0, 0, 200, 100), 10);
        assert_eq!((rects[0].w, rects[1].w), (50, 140));
    }
}
