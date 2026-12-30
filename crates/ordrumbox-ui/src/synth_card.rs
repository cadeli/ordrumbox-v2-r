//! What the cards of the synth editor are made of: the sizes they share, a
//! card and its plot, a block of them before the rows place it, the
//! families of groups that share a card, and what a card is built from.

use ordrumbox_core::json::Object;
use ordrumbox_engine::synth_model as model;

use crate::panel::Item;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::synth_cells::{ENVELOPE_H, is_fader};
use crate::synth_matrix::MatrixList;
use crate::synth_spread;

/// The space inside a card around what it holds, across and down (at scale 1).
pub(crate) const PAD_X: i32 = 6;
pub(crate) const PAD_Y: i32 = 4;
/// The height of a card's head, the space under it included (at scale 1).
pub(crate) const HEAD_H: i32 = 18;
/// A plot's width left of its card's controls, and the space right of it (at scale 1).
pub(crate) const PLOT_W: i32 = 120;
pub(crate) const PLOT_GAP: i32 = 8;

/// A plot of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plot {
    Scope,
    Filter,
    /// The curve of the main envelope (the note's volume).
    Envelope,
}

/// A card as built: its place, whether it is bypassed, its plot; `framed`:
/// as tall as its row, with a border (an oscillator's strip is a band of the oscillators' card,
/// shaded only when bypassed).
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub(crate) group: String,
    pub(crate) rect: Rect,
    pub(crate) bypassed: bool,
    pub(crate) plot: Option<(Plot, Rect)>,
    pub(crate) framed: bool,
}

impl Card {
    /// The framed card of `group`, `size` big at the block's corner, with
    /// its `plot`, greyed out when the draft bypasses the group.
    pub(crate) fn framed(draft: &Object, group: &str, size: (i32, i32), plot: Option<(Plot, Rect)>) -> Self {
        let rect = Rect::new(0, 0, size.0, size.1);
        Self { group: group.into(), rect, bypassed: is_bypassed(draft, group), plot, framed: true }
    }

    /// The card, its plot with it, `x` and `y` further.
    pub(crate) fn moved(self, x: i32, y: i32) -> Self {
        Self { rect: self.rect.moved(x, y), plot: self.plot.map(|(plot, r)| (plot, r.moved(x, y))), ..self }
    }
}

/// A card (or a family's card) built from (0, 0), before the rows place it.
pub(crate) struct Block {
    pub(crate) items: Vec<Item>,
    pub(crate) size: (i32, i32),
    pub(crate) cards: Vec<Card>,
    pub(crate) matrix: Option<MatrixList>,
    /// The top-left corner of its controls, spread when it is widened; none:
    /// what reaches its right edge takes the width (the scope, the matrix).
    pub(crate) controls: Option<(i32, i32)>,
    /// Whether its faders, its plot and its bands grow down with it when
    /// its row is taller than it (the filters' card).
    pub(crate) grows_down: bool,
}

impl Block {
    /// A block of one card, `items` on it, that neither has a matrix nor
    /// spreads its controls or grows down.
    pub(crate) fn of_card(items: Vec<Item>, card: Card) -> Self {
        let size = (card.rect.w, card.rect.h);
        Self { items, size, cards: vec![card], matrix: None, controls: None, grows_down: false }
    }

    /// The block made `w` × `h` (no smaller than it is): its frame, and what
    /// reaches its right or bottom edge (a card's plot), grown with it, its
    /// controls spread across the width. A family's bands and their plots
    /// (unframed) grow across only: a strip keeps its height.
    pub(crate) fn stretch(&mut self, w: i32, h: i32, s: Scale) {
        let (old_w, old_h) = self.size;
        let (dw, dh) = ((w - old_w).max(0), (h - old_h).max(0));
        let grow = |r: Rect, framed: bool| {
            let wide = r.right() >= old_w - PAD_X * s;
            let tall = framed && r.bottom() >= old_h - PAD_Y * s;
            Rect::new(r.x, r.y, r.w + if wide { dw } else { 0 }, r.h + if tall { dh } else { 0 })
        };
        for card in &mut self.cards {
            card.rect = grow(card.rect, card.framed);
            card.plot = card.plot.map(|(plot, r)| (plot, grow(r, card.framed)));
        }
        if let Some(origin) = self.controls {
            synth_spread::spread(&mut self.items, origin, dw);
        }
        if self.grows_down {
            let taller = |r: Rect| Rect::new(r.x, r.y, r.w, r.h + dh);
            for item in self.items.iter_mut().filter(|item| is_fader(&item.kind)) {
                item.rect = taller(item.rect);
            }
            for card in self.cards.iter_mut().filter(|card| !card.framed) {
                card.rect = taller(card.rect);
                card.plot = card.plot.map(|(plot, r)| (plot, taller(r)));
            }
        }
        self.size = (old_w + dw, old_h + dh);
    }
}

/// A family of groups drawn as strips of one card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Oscillators,
    Lfos,
    Envelopes,
}

impl Family {
    /// Every family, in no particular order (each card goes where its first strip's group is).
    pub const ALL: [Self; 3] = [Self::Oscillators, Self::Lfos, Self::Envelopes];

    /// The family `group` is a strip of, if any.
    #[must_use]
    pub fn of(group: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|family| family.groups().contains(&group))
    }

    /// The family whose card is named `name`, if any.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|family| family.name() == name)
    }

    /// The groups of the family, in the order of its strips.
    #[must_use]
    pub const fn groups(self) -> &'static [&'static str] {
        match self {
            Self::Oscillators => &["vco1", "vco2", "vco3"],
            Self::Lfos => &["lfo", "lfo2"],
            Self::Envelopes => &["envelope", "filterEnv", "modEnvelope"],
        }
    }

    /// The name of the family's card, as [`Card::group`] holds it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Oscillators => "oscillators",
            Self::Lfos => "lfos",
            Self::Envelopes => "envelopes",
        }
    }

    /// The name the family's folded card shows.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Oscillators => "Oscillators",
            Self::Lfos => "LFOs",
            Self::Envelopes => "Envelopes",
        }
    }

    /// The plot right of the first strip's controls: the main envelope's
    /// curve right of the envelope's, before the others.
    pub(crate) fn plot(self, first: bool) -> Option<Plot> {
        match self {
            Self::Envelopes => first.then_some(Plot::Envelope),
            Self::Oscillators | Self::Lfos => None,
        }
    }

    /// The height of a strip: a row `row_h` high at scale 1, its title on its left — or over
    /// it, for the envelopes, which stand side by side.
    pub(crate) fn strip_height(self, row_h: i32, s: Scale) -> i32 {
        match self {
            Self::Envelopes => (HEAD_H + ENVELOPE_H) * s,
            Self::Oscillators | Self::Lfos => row_h * s,
        }
    }
}

/// What a card is built from: the draft, its fields
/// ([`all_fields`](crate::synth_fields::all_fields)), the
/// scale, the LFOs' values now, the first line of the matrix shown.
pub(crate) struct Source<'a, L: Fn(&str) -> Option<f64>> {
    pub(crate) draft: &'a Object,
    pub(crate) fields: &'a [String],
    pub(crate) s: Scale,
    pub(crate) lfo: &'a L,
    pub(crate) matrix_first: usize,
    /// The height of the rows of knobs (at scale 1): `QUIET_H`, or `VALUE_H` with their values.
    pub(crate) row_h: i32,
}

/// Whether the card of `group` is bypassed.
pub(crate) fn is_bypassed(draft: &Object, group: &str) -> bool {
    model::has_power(group) && model::bypassed(draft, group)
}
