//! A synth card folded by the user down to its head: its power LED and its
//! title (a family's card, its name), the rest hidden until it is unfolded.
//! The preset bar's Cards list folds and unfolds them (► folded, ▼ shown);
//! the cards folded are kept with the place the user left
//! (`session_resume.rs`). Only the user folds a card: no state of the
//! preset does, so no control moves on its own.

use crate::font;
use crate::panel::{Item, Kind, Rect};
use crate::scale::Scale;
use crate::synth_family::Family;
use crate::synth_view::{Block, HEAD_H, PAD_Y};
use crate::theme;

/// Where a family's name starts in its folded head (at scale 1): where a
/// card's title starts after its LED.
const TITLE_X: i32 = 18;

/// The name a family's folded card shows.
const fn family_label(family: Family) -> &'static str {
    match family {
        Family::Oscillators => "Oscillators",
        Family::Lfos => "LFOs",
        Family::Envelopes => "Envelopes",
    }
}

/// The key `block` is folded by: the group of its first card (a family's name).
pub(crate) fn key(block: &Block) -> Option<&str> {
    block.cards.first().map(|card| card.group.as_str())
}

/// `block` folded down to its head, as wide as it was: its LED and title (a
/// family's card, its name alone).
pub(crate) fn fold(block: Block, s: Scale) -> Block {
    let head_h = HEAD_H * s;
    let family = Family::ALL.into_iter().find(|f| key(&block) == Some(f.name()));
    let items = match family {
        Some(family) => vec![Item::text(TITLE_X * s, PAD_Y * s + 3 * s, family_label(family), theme::text(), s)],
        None => block
            .items
            .into_iter()
            .filter(|item| item.rect.y < head_h && matches!(item.kind, Kind::Led { .. } | Kind::Text { .. }))
            .collect(),
    };
    let cards = block
        .cards
        .into_iter()
        .take(1)
        .map(|card| crate::synth_view::Card {
            rect: Rect::new(0, 0, card.rect.w, head_h),
            plot: None,
            framed: true,
            ..card
        })
        .collect();
    Block { items, size: (block.size.0, head_h), cards, matrix: None, controls: None, grows_down: false }
}

/// The name of the card of `key` in the list of the cards.
pub(crate) fn label(key: &str) -> String {
    Family::ALL
        .into_iter()
        .find(|family| family.name() == key)
        .map_or_else(|| ordrumbox_engine::synth_model::group_label(key), |family| family_label(family).to_owned())
}

/// The line of the card of `key` in the list: ► folded, ▼ shown.
pub(crate) fn line(key: &str, is_folded: bool) -> String {
    format!("{} {}", if is_folded { font::NEXT } else { font::UNFOLDED }, label(key))
}

#[cfg(test)]
mod tests {
    use crate::panel::{Id, Rect};
    use crate::scale::Scale;
    use crate::synth_view::{Built, SynthLayout, build};
    use ordrumbox_core::json::Object;
    use ordrumbox_engine::synth_model as model;

    fn draft() -> Object {
        let mut d = model::defaults();
        model::hydrate(&mut d);
        d
    }

    fn built(folded: &[String]) -> Built {
        build(&draft(), (&[], ""), &SynthLayout::new(1248, 680, Scale::ONE, 0), (0, folded), &|_| None)
    }

    fn card(built: &Built, key: &str) -> Rect {
        built.cards.iter().find(|c| c.framed && c.group == key).unwrap_or_else(|| panic!("{key}")).rect
    }

    #[test]
    fn every_card_has_a_line_of_its_own_with_a_name() {
        let built = built(&[]);
        for key in &built.folds {
            assert!(!super::label(key).is_empty() && built.folds.iter().filter(|k| *k == key).count() == 1, "{key}");
            card(&built, key);
        }
        assert_eq!(super::line("lfos", true), format!("{} LFOs", crate::font::NEXT));
    }

    #[test]
    fn a_folded_card_keeps_its_head_and_a_row_all_folded_gives_its_height_up() {
        let open = built(&[]);
        let last_row_y = open.folds.iter().map(|key| card(&open, key).y).max().unwrap();
        let row: Vec<String> = open.folds.iter().filter(|key| card(&open, key).y == last_row_y).cloned().collect();
        let folded = built(&row);
        for key in &row {
            let r = card(&folded, key);
            assert_eq!((r.y, r.h), (last_row_y, crate::synth_view::HEAD_H), "{key}: its head alone");
            let controls = folded
                .items
                .iter()
                .filter(|i| matches!(i.id, Some(Id::SynthField(_))) && r.contains(i.rect.x, i.rect.y));
            assert_eq!(controls.count(), 0, "{key}: no control shown");
        }
        // The rows above stay as they were: only the user's fold moves a card.
        for key in open.folds.iter().filter(|key| !row.contains(key)) {
            assert_eq!(card(&folded, key), card(&open, key), "{key}");
        }
        assert_eq!(folded.folds, open.folds, "a folded card is still listed, to unfold");
    }
}
