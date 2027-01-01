//! The synth editor's filter card: Filter and Filter 2 side by side, each
//! with its head over its controls, Filter 1's response curve under its head
//! and left of its faders. Filter 2 has no card of its own; its routing (in
//! series or in parallel) is a spin in its head, as the switch of Filter's
//! warm resonance is in its own. The faders and the curve
//! take the height of the card's row.

use crate::rect::Rect;
use crate::synth_card::{Block, Card, HEAD_H, PAD_X, PAD_Y, PLOT_GAP, PLOT_W, Plot, Source, is_bypassed};
use crate::synth_cells::{GAP, KNOB_H, push_head, push_head_labelled, push_head_spin, push_row};
use crate::synth_control::field_id;
use crate::synth_family::BESIDE_GAP;
use crate::synth_fields::field_cells;
use crate::synth_strip::STRIP_GAP;
use ordrumbox_engine::synth_model as model;

/// The group merged into Filter's card; [`crate::synth_view::build`] skips its own.
pub(crate) const MERGED_GROUP: &str = model::FILTER2_GROUP;
/// The field of Filter 2 whose spin stands in its head, not in its row.
const HEAD_FIELD: &str = "filter2.routing";
/// The switch of Filter that stands in its head, after its label.
const HEAD_SWITCH: &str = "filter.warm";

/// The card of Filter (`fi` in the groups) with Filter 2 (`f2i`) beside it.
pub(crate) fn filter_block(source: &Source<'_, impl Fn(&str) -> Option<f64>>, (fi, f2i): (usize, usize)) -> Block {
    let s = source.s;
    let mut items = Vec::new();
    let (x, y) = (PAD_X * s, PAD_Y * s);
    let top = y + HEAD_H * s;
    let mut head_right = push_head(&mut items, source.draft, (model::FILTER_GROUP, fi), (x, y), s);
    let switch_id = field_id(source.fields, HEAD_SWITCH);
    let (in_first_head, first_row): (Vec<_>, Vec<_>) =
        field_cells(source.draft, model::FILTER_GROUP, source.fields, source.lfo)
            .into_iter()
            .partition(|c| Some(c.id) == switch_id);
    for cell in in_first_head {
        head_right = push_head_labelled(&mut items, cell, (head_right + BESIDE_GAP * s, y), s);
    }
    let plot = Rect::new(x, top, PLOT_W * s, KNOB_H * s);
    let left = plot.right() + PLOT_GAP * s;
    let first_right = push_row(&mut items, first_row, (left, top), KNOB_H, s);
    let beside = first_right.max(head_right) + BESIDE_GAP * s;
    let mut second_head = push_head(&mut items, source.draft, (MERGED_GROUP, f2i), (beside, y), s);
    let head_id = field_id(source.fields, HEAD_FIELD);
    let (in_head, row): (Vec<_>, Vec<_>) = field_cells(source.draft, MERGED_GROUP, source.fields, source.lfo)
        .into_iter()
        .partition(|c| Some(c.id) == head_id);
    for cell in in_head {
        second_head = push_head_spin(&mut items, cell, (second_head + GAP * s, y), s);
    }
    let second_right = push_row(&mut items, row, (beside, top), KNOB_H, s).max(second_head);
    let (w, h) = (second_right + PAD_X * s, top + KNOB_H * s + PAD_Y * s);
    let strip_h = (HEAD_H + KNOB_H) * s;
    let half_gap = STRIP_GAP * s / 2;
    let frame = Card::framed(source.draft, model::FILTER_GROUP, (w, h), None);
    let merged = Card {
        group: MERGED_GROUP.into(),
        rect: Rect::new(beside, y - half_gap, second_right - beside, strip_h + 2 * half_gap),
        bypassed: is_bypassed(source.draft, MERGED_GROUP),
        plot: None,
        framed: false,
    };
    let curve = Card {
        group: model::FILTER_GROUP.into(),
        rect: plot,
        bypassed: false,
        plot: Some((Plot::Filter, plot)),
        framed: false,
    };
    Block { items, size: (w, h), cards: vec![frame, merged, curve], matrix: None, controls: None, grows_down: true }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::Scale;
    use crate::synth_fields::all_fields;
    use crate::synth_fields::field_item;
    use crate::synth_view::{SynthLayout, build};
    use crate::synth_view::{test_build, test_draft};

    #[test]
    fn filter_2_is_beside_filter_1_in_its_card_the_curve_left_of_its_controls() {
        let d = test_draft();
        let built = test_build(&d);
        let fields = all_fields(&d);
        let rect = |path: &str| field_item(&built.items, &fields, path).rect;
        let frame = built.cards.iter().find(|c| c.group == "filter" && c.framed).expect("the filter card").rect;
        let merged = built.cards.iter().find(|c| c.group == MERGED_GROUP).expect("Filter 2's strip").rect;
        let (_, curve) =
            built.cards.iter().find_map(|c| c.plot.filter(|(plot, _)| *plot == Plot::Filter)).expect("curve");
        assert!(merged.x > frame.x && merged.right() <= frame.right(), "in the filter's card");
        assert!(merged.y >= frame.y && merged.bottom() <= frame.bottom());
        assert!(rect("filter2.type").x > rect("filter.drive").x + rect("filter.drive").w, "beside Filter 1");
        assert_eq!(rect("filter2.type").y, rect("filter.type").y, "same row");
        assert!(curve.right() < rect("filter.type").x, "left of the controls");
        for path in ["filter2.freq", "filter2.Q", "filter2.balance"] {
            assert!(rect(path).x >= merged.x, "{path}: in its strip");
        }
        // The routing in Filter 2's head, over its controls, inside its strip.
        let routing = rect(HEAD_FIELD);
        assert!(routing.bottom() <= rect("filter2.type").y, "in the head: {routing:?}");
        assert!(routing.x > merged.x && routing.right() <= merged.right(), "{routing:?} {merged:?}");
        // The warm switch in Filter's head, over its curve and its controls.
        let warm = rect(HEAD_SWITCH);
        assert!(warm.bottom() <= curve.y && warm.x > frame.x && warm.right() < merged.x, "{warm:?}");
        // The row is as tall as the noise card: the faders and the curve take its height.
        let foot = frame.bottom() - PAD_Y;
        assert!(curve.h > KNOB_H, "{curve:?}");
        assert_eq!(curve.bottom(), foot, "the curve");
        for path in ["filter.freq", "filter.Q", "filter.drive", "filter2.freq", "filter2.Q"] {
            assert_eq!((rect(path).y, rect(path).y + rect(path).h), (curve.y, foot), "{path}");
        }
        assert!(merged.bottom() <= frame.bottom(), "Filter 2's strip in the card");
        // In a row no taller than it (narrow, the noise has a row of its own), they keep a knob's height.
        let narrow = build(&d, (&[], ""), &SynthLayout::new(740, 680, Scale::ONE, 0), (0, &[]), &|_| None);
        let (_, curve) =
            narrow.cards.iter().find_map(|c| c.plot.filter(|(plot, _)| *plot == Plot::Filter)).expect("curve");
        assert_eq!(curve.h, KNOB_H);
        let narrow_type = field_item(&narrow.items, &fields, "filter.type").rect;
        assert_eq!(rect("filter.type").h, narrow_type.h, "a spin keeps its height");
    }
}
