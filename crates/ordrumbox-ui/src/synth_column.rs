//! The narrow cards of the synth editor, the voice, the unison, FM, the
//! sub-oscillator, the phases and the noise: their controls in lines of one to four, each centred in its column,
//! so that the cards stand beside the oscillators' or the filter's, in their row.

use crate::panel::{Id, Item};
use crate::scale::Scale;
use crate::synth_card::{Block, Card, HEAD_H, PAD_X, PAD_Y, Source};
use crate::synth_cells::{Cell, GAP, Place, push_head, push_row};
use crate::synth_fields::field_cells;

/// The narrow cards and the number of columns their controls take.
pub(crate) const COLUMN_GROUPS: [(&str, usize); 6] =
    [("voice", 1), ("unison", 1), ("fm", 1), ("sub", 2), ("phase", 2), ("noise", 4)];

/// The fields that open their card's first line, in this order; the others
/// follow in theirs: the noise's level, its filter's frequency and resonance, then whether it goes past the filters.
const FIRST: [&str; 4] = ["noise.mix", "noise.filterFreq", "noise.filterQ", "noise.direct"];

/// Card `group` (index `group_index` of the groups): its head, then its controls in
/// lines of `columns`, each control over its label, centred in its column.
pub(crate) fn column_block(
    source: &Source<'_, impl Fn(&str) -> Option<f64>>,
    (group, group_index): (&str, usize),
    columns: usize,
) -> Block {
    let s = source.s;
    let mut items = Vec::new();
    let (x, y) = (PAD_X * s, PAD_Y * s);
    let head_right = push_head(&mut items, source.draft, (group, group_index), (x, y), s);
    let top = y + HEAD_H * s;
    let columns = columns.max(1);
    let rows = rows_of(source, group);
    let mut next = x;
    let mut content_right = x;
    let row_count = rows.len();
    // Row k goes in column k % columns.
    let mut by_column: Vec<Vec<Vec<Cell>>> = (0..columns.min(row_count)).map(|_| Vec::new()).collect();
    for (k, row) in rows.into_iter().enumerate() {
        by_column[k % columns].push(row);
    }
    for column_rows in by_column {
        let (pushed, right) = push_column(column_rows, (next, top), source.row_h, s);
        items.extend(pushed);
        content_right = right;
        next = right + GAP * s;
    }
    let line_count = i32::try_from(row_count.div_ceil(columns).max(1)).unwrap_or(i32::MAX);
    let (w, h) = (content_right.max(head_right) + x, top + line_count * source.row_h * s + y);
    let card = Card::framed(source.draft, group, (w, h), None);
    // The columns move apart to the middle of a widened card.
    Block { controls: Some((x, top)), ..Block::of_card(items, card) }
}

/// The controls of `group` in rows, those of [`FIRST`] first: a stacked spin
/// stays with the one it goes under.
fn rows_of(source: &Source<'_, impl Fn(&str) -> Option<f64>>, group: &str) -> Vec<Vec<Cell>> {
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    for cell in field_cells(source.draft, group, source.fields, source.lfo) {
        match (cell.place, rows.last_mut()) {
            (Place::Under, Some(last)) => last.push(cell),
            _ => rows.push(vec![cell]),
        }
    }
    let rank = |row: &Vec<Cell>| {
        let path = row.first().and_then(|cell| match cell.id {
            Id::SynthField(fi) => source.fields.get(usize::from(fi)),
            _ => None,
        });
        path.and_then(|path| FIRST.iter().position(|first| first == path)).unwrap_or(FIRST.len())
    };
    rows.sort_by_key(rank);
    rows
}

/// The controls of `rows` at `(x, top)`, each row `row_h` high at scale 1, one row under the other, each centred
/// in the column; the x right of the column.
fn push_column(rows: Vec<Vec<Cell>>, (x, top): (i32, i32), row_h: i32, s: Scale) -> (Vec<Item>, i32) {
    let mut pushed = Vec::new();
    for (row, cells) in (0..).zip(rows) {
        let mut items = Vec::new();
        let row_top = top + row * row_h * s;
        let right = push_row(&mut items, cells, (x, row_top), row_h, s);
        pushed.push((items, right - x));
    }
    let width = pushed.iter().map(|&(_, w)| w).max().unwrap_or(0);
    let mut items = Vec::new();
    for (row, w) in pushed {
        let shift = (width - w) / 2;
        items.extend(row.into_iter().map(|item| Item { rect: item.rect.moved(shift, 0), ..item }));
    }
    (items, x + width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rect::Rect;
    use crate::synth_card::Family;
    use crate::synth_cells::QUIET_H;
    use crate::synth_fields::all_fields;
    use crate::synth_fields::field_item;
    use crate::synth_view::{test_build, test_draft};
    use ordrumbox_engine::synth_model as model;

    #[test]
    fn the_voice_and_the_unison_stand_beside_the_oscillators_their_controls_in_a_column() {
        // The smallest window's editor.
        let d = test_draft();
        let built = test_build(&d);
        let fields = all_fields(&d);
        let card =
            |group: &str| built.cards.iter().find(|c| c.group == group).unwrap_or_else(|| panic!("{group}")).rect;
        let oscillators = card(Family::Oscillators.name());
        let mut left = oscillators.right();
        for group in COLUMN_GROUPS.iter().take(2).map(|(group, _)| *group) {
            let r = card(group);
            assert_eq!((r.y, r.h), (oscillators.y, oscillators.h), "{group}: in the oscillators' row");
            assert!(r.x > left, "{group}: right of the card before");
            left = r.right();
            let controls: Vec<Rect> =
                model::fields(&d, group).iter().map(|path| field_item(&built.items, &fields, path).rect).collect();
            assert_eq!(controls.len(), 3, "{group}");
            for pair in controls.windows(2) {
                assert!(pair[1].y >= pair[0].y + pair[0].h, "{group}: one under the other");
                let middle = |c: Rect| 2 * c.x + c.w;
                assert!((middle(pair[0]) - middle(pair[1])).abs() <= 2, "{group}: centred in one column");
            }
            assert!(
                controls.iter().all(|c| c.x >= r.x && c.right() <= r.right() && c.bottom() <= r.bottom()),
                "{group}"
            );
        }
    }

    #[test]
    fn the_noise_is_narrow_four_columns_on_two_lines() {
        let d = test_draft();
        let built = test_build(&d);
        let fields = all_fields(&d);
        let card = built.cards.iter().find(|c| c.group == "noise").expect("the noise card").rect;
        assert!(card.w < 250, "narrower than the filter's row, {card:?}");
        let rect = |path: &str| field_item(&built.items, &fields, path).rect;
        let (mix, freq, q) = (rect("noise.mix"), rect("noise.filterFreq"), rect("noise.filterQ"));
        let direct = rect("noise.direct");
        assert!(q.right() < direct.x && direct.bottom() <= mix.bottom(), "its switch ends the line");
        assert_eq!((freq.y, q.y), (mix.y, mix.y), "one line: the level, the frequency, the resonance");
        assert!(mix.right() < freq.x && freq.right() < q.x, "in this order");
        let (kind, mode, rate) = (rect("noise.filterType"), rect("noise.mode"), rect("noise.rate"));
        assert!(kind.y >= mix.bottom(), "the second line");
        assert!(kind.right() <= mode.x && mode.right() <= rate.x, "the filter's type, the mode, the rate");
        assert!(card.h <= HEAD_H + 2 * QUIET_H + 2 * PAD_Y, "two lines high, {card:?}");
    }
}
