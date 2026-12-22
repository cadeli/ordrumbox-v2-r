//! The synth editor, in the place of
//! the grid: the preset bar (`synth_bar.rs`), the line of the track it is
//! for, and every card on one screen, always in the same order — what makes the sound (the sources, the
//! filter, the envelopes), then what moves it (the LFOs, the modulation
//! envelope, the matrix), then the master — in rows filled to the full width, each card as tall as its
//! row (`synth_rows.rs`); the oscillators, the scope, the voice, the unison and FM
//! in the first — its power LED
//! and title, then its plot (the filter curve left of its controls, the main
//! envelope's curve right of its own) and its knobs, faders, spins and
//! switches in a row (`synth_cells.rs`; the filter's slope under its type).
//! The oscillators, the LFOs and the
//! envelopes are strips in bands of a card of their family
//! (`synth_family.rs`); the scope (four cycles of the oscillators) is a
//! square card of its own right of the oscillators'; the three
//! envelopes side by side, each title over its faders, the main envelope's
//! curve right of its own. Filter 2 shares Filter's card, beside it
//! (`synth_filters.rs`); the voice, the unison, FM and the noise are narrow cards
//! of columns (`synth_column.rs`).
//!
//! [`SynthLayout`] and [`build`] place everything as panel items (the ids
//! name groups and fields by their index in [`model::groups`] and
//! [`all_fields`]), each in the hardware skin (`panel/hardware.rs`); `synth_paint.rs`
//! paints the metal, the cards and the plots under them.

use crate::scale::Scale;
use ordrumbox_core::json::Object;
use ordrumbox_engine::synth_model as model;

use crate::frame;
use crate::panel::{Item, Rect, Skin};
use crate::synth_bar::{self, Bar};
use crate::synth_cells::{KNOB_H, is_fader, push_head, push_row};
use crate::synth_column::{COLUMN_GROUPS, column_block};
use crate::synth_family::{Family, family_block};
use crate::synth_fields::{all_fields, field_cells};
use crate::synth_filters::{MERGED_GROUP, filter_block};
use crate::synth_fold;
use crate::synth_matrix::MatrixList;
use crate::synth_rows::{self, Size};
use crate::synth_spread;

/// The space inside a card around what it holds, across and down (at scale 1).
pub(crate) const PAD_X: i32 = 6;
pub(crate) const PAD_Y: i32 = 4;
/// The space between two cards (at scale 1).
const CARD_GAP: i32 = 8;
/// The height of a card's head, the space under it included (at scale 1).
pub(crate) const HEAD_H: i32 = 18;
/// A plot's width left of its card's controls, and the space right of it (at scale 1).
pub(crate) const PLOT_W: i32 = 120;
pub(crate) const PLOT_GAP: i32 = 8;
/// The height of the scope's plot, at least (at scale 1): its card is square, as
/// tall as the oscillators' ([`sizes_of`]).
const SCOPE_H: i32 = 60;

/// A plot of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plot {
    Scope,
    Filter,
    /// The curve of the main envelope (the note's volume).
    Envelope,
}

/// The space above the preset bar, under the menu bar and the toolbar (at scale 1).
const HEAD_TOP: i32 = 8;
/// The top of the cards' area, under the preset bar and the track's line (at scale 1).
const AREA_TOP: i32 = HEAD_TOP + 42;
/// The height the cards take, every one shown, in the narrowest editor: five
/// rows (at scale 1, rounding included). The smallest window leaves them this
/// (`every_card_fits_the_smallest_window`).
const CARDS_H: i32 = 552;
/// The height the editor needs under the header, at scale 1: the smallest window gives it.
pub const MIN_HEIGHT: i32 = AREA_TOP + CARDS_H;

/// Where the editor's parts are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthLayout {
    scale: Scale,
    /// The whole editor.
    panel: Rect,
    pub(crate) bar: Bar,
    /// The line under the preset bar: what the track edited plays.
    pub(crate) track_line: Rect,
    pub(crate) area: Rect,
}

impl SynthLayout {
    /// The editor on a `width` × `height` window (`width` without the track editor).
    pub fn new(width: i32, height: i32, scale: Scale, status_count: usize) -> Self {
        let s = scale;
        let margin = 16 * s;
        let top = frame::body_top(scale);
        let head_top = top + HEAD_TOP * s;
        let track_line = Rect::new(margin, head_top + 20 * s, (width - 2 * margin).max(0), 14 * s);
        let area_top = top + AREA_TOP * s;
        let footer = frame::footer_top(height, scale, status_count);
        let bottom = footer - margin / 2;
        Self {
            scale,
            panel: Rect::new(0, top, width.max(0), (frame::panels_bottom(height, scale, status_count) - top).max(0)),
            bar: Bar::new(margin, head_top, s),
            track_line,
            area: Rect::new(margin, area_top, (width - 2 * margin).max(0), (bottom - area_top).max(0)),
        }
    }

    #[must_use]
    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// The whole editor, painted as one panel.
    #[must_use]
    pub fn panel(&self) -> Rect {
        self.panel
    }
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

    fn moved(self, x: i32, y: i32) -> Self {
        Self { rect: self.rect.moved(x, y), plot: self.plot.map(|(plot, r)| (plot, r.moved(x, y))), ..self }
    }
}

/// What the editor shows, as built: the panel items, the cards, the
/// matrix's list, and the key of each card, in order (`synth_fold.rs`).
#[derive(Debug, Default)]
pub struct Built {
    pub(crate) items: Vec<Item>,
    pub(crate) cards: Vec<Card>,
    pub(crate) matrix: Option<MatrixList>,
    pub(crate) folds: Vec<String>,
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
}

impl Block {
    /// The block made `w` × `h` (no smaller than it is): its frame, and what
    /// reaches its right or bottom edge (a card's plot), grown with it, its
    /// controls spread across the width. A family's bands and their plots
    /// (unframed) grow across only: a strip keeps its height.
    fn stretch(&mut self, w: i32, h: i32, s: Scale) {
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

impl Built {
    /// `block` at `rect`, stretched to it.
    fn place(&mut self, mut block: Block, rect: Rect, s: Scale) {
        block.stretch(rect.w, rect.h, s);
        let (x, y) = (rect.x, rect.y);
        self.items.extend(block.items.into_iter().map(|item| Item { rect: item.rect.moved(x, y), ..item }));
        self.cards.extend(block.cards.into_iter().map(|card| card.moved(x, y)));
        if let Some(list) = block.matrix {
            self.matrix = Some(list.moved(x, y));
        }
    }
}

/// What a card is built from: the draft, its fields ([`all_fields`]), the
/// scale, the LFOs' values now, the first line of the matrix shown.
pub(crate) struct Source<'a, L: Fn(&str) -> Option<f64>> {
    pub(crate) draft: &'a Object,
    pub(crate) fields: &'a [String],
    pub(crate) s: Scale,
    pub(crate) lfo: &'a L,
    matrix_first: usize,
}

/// The editor for `draft` (preset `current` of `presets`), its matrix
/// scrolled to line `matrix_first` of those listed, the cards whose key is
/// in `folded` folded (`synth_fold.rs`);
/// `lfo`: the value an LFO gives a control now, if it moves it.
pub fn build(
    draft: &Object,
    (presets, current): (&[String], &str),
    layout: &SynthLayout,
    (matrix_first, folded): (usize, &[String]),
    lfo: &impl Fn(&str) -> Option<f64>,
) -> Built {
    let s = layout.scale;
    let mut built = Built::default();
    synth_bar::push_bar(&mut built.items, (presets, current), &layout.bar, false);
    let bar_count = built.items.len();

    let groups = model::groups(draft);
    let fields = all_fields(draft);
    let source = Source { draft, fields: &fields, s, lfo, matrix_first };
    let shown: Vec<(usize, &str)> = groups.iter().enumerate().map(|(gi, group)| (gi, group.as_str())).collect();
    let blocks = blocks_in_order(&source, &shown);
    let keys: Vec<String> = blocks.iter().map(|block| synth_fold::key(block).unwrap_or_default().to_owned()).collect();
    let blocks: Vec<Block> = blocks
        .into_iter()
        .zip(&keys)
        .map(|(block, key)| if folded.contains(key) { synth_fold::fold(block, s) } else { block })
        .collect();
    let sizes = sizes_of(&blocks);
    let rects = synth_rows::place(&sizes, layout.area, CARD_GAP * s);
    for (block, rect) in blocks.into_iter().zip(rects) {
        built.place(block, rect, s);
    }
    built.folds = keys;
    for (i, item) in built.items.iter_mut().enumerate() {
        item.skin = if i < bar_count { Skin::Metal } else { Skin::Card };
    }
    built
}

/// The family whose card `block` is, if it is one.
fn family_of_block(block: &Block) -> Option<Family> {
    let name = block.cards.first().map(|card| card.group.as_str())?;
    Family::ALL.into_iter().find(|family| family.name() == name)
}

/// The cards at the right edge of the first row, which keep their width.
const RIGHT_GROUPS: [&str; 3] = ["voice", "unison", "fm"];

/// The sizes the rows place `blocks` at: the scope square, as tall as the
/// tallest card of its row (the oscillators', the voice, the unison, FM); the
/// voice, the unison and FM at their own widths, which they keep.
fn sizes_of(blocks: &[Block]) -> Vec<Size> {
    let mut sizes: Vec<Size> = blocks.iter().map(|block| Size::from(block.size)).collect();
    let at = |group: &str| blocks.iter().position(|block| block.cards.first().is_some_and(|card| card.group == group));
    let right: Vec<usize> = RIGHT_GROUPS.into_iter().filter_map(at).collect();
    if let Some(scope) = at(model::SCOPE_GROUP) {
        let row = right.iter().copied().chain(at(Family::Oscillators.name()));
        let side = row.map(|i| sizes[i].h).fold(sizes[scope].h, i32::max);
        sizes[scope] = Size { w: side.max(sizes[scope].w), h: side, is_fixed: true };
    }
    for i in right {
        sizes[i].is_fixed = true;
    }
    sizes
}

/// Whether the card of `group` is bypassed.
pub(crate) fn is_bypassed(draft: &Object, group: &str) -> bool {
    model::has_power(group) && model::bypassed(draft, group)
}

/// The blocks of the `shown` groups (their index and key), in the order the
/// editor places them: each family's card where its first strip is, the
/// scope right of the oscillators' card, the second filter in the first's.
fn blocks_in_order(source: &Source<'_, impl Fn(&str) -> Option<f64>>, shown: &[(usize, &str)]) -> Vec<Block> {
    // Each family's card, in the place of its first strip.
    let mut families: Vec<(&str, Block)> = Family::ALL
        .into_iter()
        .filter_map(|family| {
            let strips: Vec<(&str, usize)> = family
                .groups()
                .iter()
                .filter_map(|g| shown.iter().find(|(_, group)| group == g).map(|&(gi, group)| (group, gi)))
                .collect();
            let first = strips.first()?.0;
            Some((first, family_block(source, family, &strips)))
        })
        .collect();
    let mut scope = shown
        .iter()
        .find(|(_, group)| *group == model::SCOPE_GROUP)
        .map(|&(gi, group)| scope_block(source, (group, gi)));
    let mut blocks = Vec::with_capacity(shown.len());
    for &(gi, group) in shown {
        let block = if Family::of(group).is_some() {
            let Some(at) = families.iter().position(|(first, _)| *first == group) else { continue };
            let block = families.swap_remove(at).1;
            // The scope right of the oscillators' card.
            if family_of_block(&block) == Some(Family::Oscillators) {
                blocks.push(block);
                blocks.extend(scope.take());
                continue;
            }
            block
        } else if group == model::SCOPE_GROUP || group == MERGED_GROUP {
            // Placed with the oscillators' card, and in the filter's.
            continue;
        } else if group == model::FILTER_GROUP {
            match shown.iter().find(|(_, g)| *g == MERGED_GROUP) {
                Some(&(f2i, _)) => filter_block(source, (gi, f2i)),
                None => card_block(source, (group, gi)),
            }
        } else if let Some(&(_, columns)) = COLUMN_GROUPS.iter().find(|(g, _)| *g == group) {
            column_block(source, (group, gi), columns)
        } else {
            card_block(source, (group, gi))
        };
        blocks.push(block);
    }
    blocks.extend(scope);
    blocks
}

/// The scope's card, right of the oscillators': its plot grows with it.
fn scope_block(source: &Source<'_, impl Fn(&str) -> Option<f64>>, (group, gi): (&str, usize)) -> Block {
    let s = source.s;
    let mut items = Vec::new();
    let (x, y) = (PAD_X * s, PAD_Y * s);
    let head_right = push_head(&mut items, source.draft, (group, gi), (x, y), s);
    let (w, h) = ((PLOT_W * s + 2 * x).max(head_right + x), (HEAD_H + SCOPE_H) * s + 2 * y);
    let plot = Rect::new(x, y + HEAD_H * s, w - 2 * x, SCOPE_H * s);
    Block::of_card(items, Card::framed(source.draft, group, (w, h), Some((Plot::Scope, plot))))
}

/// Card `group` (index `gi` of the groups): its head, then its plot left of
/// its controls in a row (the matrix: its lines).
fn card_block(source: &Source<'_, impl Fn(&str) -> Option<f64>>, (group, gi): (&str, usize)) -> Block {
    let s = source.s;
    let mut items = Vec::new();
    let (x, y) = (PAD_X * s, PAD_Y * s);
    let head_right = push_head(&mut items, source.draft, (group, gi), (x, y), s);
    let top = y + HEAD_H * s;
    let mut matrix = None;
    let plot = card_plot(group).map(|plot| (plot, Rect::new(x, top, PLOT_W * s, KNOB_H * s)));
    let mut controls = None;
    let (right, bottom) = if group == model::MATRIX_GROUP {
        let (right, bottom, list) =
            crate::synth_matrix::push_lines(&mut items, source.draft, source.fields, (x, top, source.matrix_first), s);
        matrix = Some(list);
        (right, bottom)
    } else {
        let left = plot.map_or(x, |(_, r)| r.right() + PLOT_GAP * s);
        controls = Some((left, top));
        let cells = field_cells(source.draft, group, source.fields, source.lfo);
        let bottom = if cells.is_empty() && plot.is_none() { top } else { top + KNOB_H * s };
        (push_row(&mut items, cells, (left, top), KNOB_H, s), bottom)
    };
    let (w, h) = (right.max(head_right) + PAD_X * s, bottom + PAD_Y * s);
    Block { matrix, controls, ..Block::of_card(items, Card::framed(source.draft, group, (w, h), plot)) }
}

/// The plot a card shows left of its controls, as high as a knob (the
/// scope's card: [`scope_block`]).
fn card_plot(group: &str) -> Option<Plot> {
    match group {
        model::FILTER_GROUP => Some(Plot::Filter),
        _ => None,
    }
}

/// The default preset, every field filled in: what the editor's tests draw.
#[cfg(test)]
pub(crate) fn test_draft() -> Object {
    let mut d = model::defaults();
    model::hydrate(&mut d);
    d
}

/// The editor of `draft` as wide as the smallest window leaves it, without
/// presets, for the tests.
#[cfg(test)]
pub(crate) fn test_build(draft: &Object) -> Built {
    build(draft, (&[], ""), &test_layout(), (0, &[]), &|_| None)
}

/// The editor's layout in the smallest window, for the tests.
#[cfg(test)]
pub(crate) fn test_layout() -> SynthLayout {
    SynthLayout::new(912, 680, Scale::ONE, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::{Id, Kind};
    use crate::synth_fields::field_item;
    use ordrumbox_core::json::Value;

    #[test]
    fn builds_every_card_and_names_fields_by_index() {
        let d = test_draft();
        let layout = SynthLayout::new(740, 680, Scale::ONE, 0);
        let fields = all_fields(&d);
        let names = ["a".to_owned(), "b".to_owned()];
        let mut knobs = 0;
        let built = build(&d, (&names, "b"), &layout, (0, &[]), &|_| None);
        for item in &built.items {
            if let (Some(Id::SynthField(fi)), Kind::Value { .. }) = (item.id, &item.kind) {
                let path = &fields[usize::from(fi)];
                // A knob is a numeric control, or a list on notches (the LFOs' sync).
                if model::choices(path).is_none() {
                    assert!(model::find_meta(path).is_some(), "{path}");
                    knobs += 1;
                }
            }
            assert!(item.rect.right() <= layout.area.right() + 1, "{item:?}");
        }
        // Every numeric control but the algorithm, the unison's layers and the
        // three octaves (spins) is a knob or a fader, greyed out where it does nothing (the
        // widths of sine waves, the clock of white noise, the balance of the
        // filters in series); the matrix lists its free line only.
        let inert = fields.iter().filter(|path| model::is_inert(&d, path)).count();
        assert_eq!(inert, 5);
        // The bar has no knob.
        assert_eq!(knobs, model::metas().count() - 5 - inert - (ordrumbox_dsp::synth::patch::MATRIX_SIZE - 1));
        assert!(matches!(built.items[0].kind, Kind::Select { selected: 1, .. }));
        // The cards in their one order: the oscillators' card, its strips
        // (vco2, vco3 off: gain 0) and the scope, the voice, the unison, FM
        // (its flag unset), the noise, the filter with the second filter beside
        // it (off until the preset has one), the envelopes' card (the three side
        // by side, the main envelope's curve after its own), the pitch envelope,
        // the LFOs' card (off: at 0 Hz), the matrix and the master.
        let groups: Vec<_> = built.cards.iter().map(|c| (c.group.as_str(), c.bypassed)).collect();
        assert_eq!(
            groups,
            [
                (Family::Oscillators.name(), false),
                ("vco1", false),
                ("vco2", true),
                ("vco3", true),
                ("scope", false),
                ("voice", false),
                ("unison", false),
                ("fm", false),
                ("noise", false),
                ("filter", false),
                ("filter2", true),
                ("filter", false),
                (Family::Envelopes.name(), false),
                ("envelope", false),
                ("filterEnv", false),
                ("modEnvelope", false),
                (Family::Envelopes.name(), false),
                ("pitchEnv", false),
                (Family::Lfos.name(), false),
                ("lfo", true),
                ("lfo2", true),
                ("matrix", false),
                ("master", false)
            ]
        );
        // The filter's plot left of its controls.
        let group = "filter";
        let frame = built.cards.iter().find(|c| c.group == group && c.framed).unwrap();
        let card = built.cards.iter().find(|c| c.group == group && c.plot.is_some()).unwrap();
        let (_, plot) = card.plot.unwrap();
        assert_eq!(frame.rect.h, (HEAD_H + KNOB_H + 2 * PAD_Y) * Scale::ONE, "{group}: one row");
        let inside =
            |r: Rect| r.x >= frame.rect.x && r.x < frame.rect.right() && r.y >= plot.y && r.y < frame.rect.bottom();
        let controls = built.items.iter().filter(|i| matches!(i.id, Some(Id::SynthField(_))) && inside(i.rect));
        assert!(controls.into_iter().all(|i| i.rect.x > plot.right()), "{group}");
    }

    #[test]
    fn the_first_row_holds_the_oscillators_a_square_scope_the_voice_the_unison_and_fm() {
        // The smallest window's editor.
        let layout = test_layout();
        let built = test_build(&test_draft());
        let card = |group: &str| {
            built.cards.iter().find(|c| c.framed && c.group == group).unwrap_or_else(|| panic!("{group}")).rect
        };
        let row = [Family::Oscillators.name(), "scope", "voice", "unison", "fm"].map(card);
        for pair in row.windows(2) {
            assert_eq!((pair[0].y, pair[0].h), (pair[1].y, pair[1].h), "one row: {pair:?}");
            assert_eq!(pair[0].x + pair[0].w + CARD_GAP, pair[1].x, "in this order: {pair:?}");
        }
        assert_eq!(row[0].x, layout.area.x);
        assert_eq!(row[4].x + row[4].w, layout.area.right(), "FM at the right edge");
        let scope = row[1];
        assert_eq!(scope.w, scope.h, "the scope's card is square");
        assert!(scope_card_has_title(&built), "with its title");
        let (_, plot) = built.cards.iter().find_map(|c| c.plot.filter(|(p, _)| *p == Plot::Scope)).expect("the scope");
        assert!(plot.x >= scope.x && plot.right() <= scope.right() && plot.bottom() <= scope.bottom());
        assert!(card("noise").y > row[0].y + row[0].h, "the next row under it");
    }

    #[test]
    fn the_master_ends_its_row_and_the_envelopes_faders_are_the_filters_height() {
        let d = test_draft();
        let layout = test_layout();
        let built = test_build(&d);
        let master = built.cards.iter().rev().find(|c| c.framed).expect("a card");
        assert_eq!(master.group, "master", "the last card: no emblem after it");
        assert_eq!(master.rect.right(), layout.area.right(), "the master takes the row's end");
        let fields = all_fields(&d);
        let height = |path: &str| field_item(&built.items, &fields, path).rect.h;
        for path in ["envelope.attack", "filterEnv.release", "filter.freq", "filter2.Q"] {
            assert_eq!(height(path), crate::synth_cells::ENVELOPE_H, "{path}");
        }
    }

    /// Whether an item says "Scope".
    fn scope_card_has_title(built: &Built) -> bool {
        built.items.iter().any(|i| matches!(&i.kind, Kind::Text { text, .. } if text == "Scope"))
    }

    #[test]
    fn the_filters_slope_is_under_its_type_and_its_knobs_are_faders() {
        let d = test_draft();
        let layout = SynthLayout::new(740, 680, Scale::ONE, 0);
        let built = build(&d, (&[], ""), &layout, (0, &[]), &|_| None);
        let fields = all_fields(&d);
        let rect = |path: &str| field_item(&built.items, &fields, path);
        let (kind, slope) = (rect("filter.type").rect, rect("filter.slope").rect);
        assert_eq!(kind.x, slope.x, "one column");
        assert!(slope.y >= kind.bottom(), "the slope under the type");
        let card = built.cards.iter().find(|c| c.group == "filter").unwrap().rect;
        assert!(slope.bottom() <= card.bottom());
        for (path, letter) in [("filter.freq", "F"), ("filter.Q", "Q"), ("filter.drive", "D")] {
            let item = rect(path);
            assert!(
                matches!(&item.kind, Kind::Value { spec, label: Some(l), .. }
                    if spec.style == crate::control::Style::Fader && l == letter),
                "{path}: {:?}",
                item.kind
            );
            assert!(item.rect.x > slope.right(), "{path}: right of the spins");
        }
    }

    #[test]
    fn the_matrix_lists_its_routes_and_a_free_line_and_scrolls_and_stays_put() {
        // As wide as the smallest window leaves the editor, and as high as it
        // leaves the cards (`CARDS_H`): every card on one screen.
        let layout = test_layout();
        let bottom = layout.area.y + CARDS_H * Scale::ONE;
        let names = ["presets".to_owned()];
        let built = |d: &Object, first: usize| build(d, (&names, "presets"), &layout, (first, &[]), &|_| None);
        let lines = |d: &Object, built: &Built| {
            let fields = all_fields(d);
            let paths: Vec<_> = built
                .items
                .iter()
                .filter_map(|i| match i.id {
                    Some(Id::SynthField(fi)) => {
                        fields[usize::from(fi)].strip_prefix("matrix.source").map(str::to_owned)
                    }
                    _ => None,
                })
                .collect();
            paths
        };
        let card = |built: &Built| built.cards.iter().find(|c| c.group == "matrix").expect("the matrix card").rect;
        let plain = test_draft();
        let few = built(&plain, 0);
        assert_eq!(lines(&plain, &few), ["1"], "the free line only");
        let list = few.matrix.unwrap();
        assert!(!list.scrolls());
        assert!(card(&few).y + card(&few).h <= bottom);
        let mut set = test_draft();
        for n in [2, 3, 4, 5, 7, 8, 9] {
            model::set(&mut set, &format!("matrix.source{n}"), Value::from("lfo1"));
        }
        let many = built(&set, 0);
        assert_eq!(lines(&set, &many), ["2", "3", "4", "5", "7", "8"]);
        assert_eq!(card(&many), card(&few), "the card stays put");
        assert_eq!(many.matrix.unwrap().bar(), list.bar(), "and so does its bar");
        assert!(many.matrix.unwrap().scrolls());
        // Scrolled to the end, held there: the last routes and the free line.
        let end = built(&set, 99);
        assert_eq!(lines(&set, &end), ["4", "5", "7", "8", "9", "1"]);
        assert_eq!(end.matrix.unwrap().first(), 2);
        let fields = all_fields(&set);
        let is_matrix =
            |i: &&Item| matches!(i.id, Some(Id::SynthField(fi)) if fields[usize::from(fi)].starts_with("matrix."));
        for item in end.items.iter().filter(is_matrix) {
            let (r, c) = (item.rect, card(&end));
            assert!(r.x >= c.x && r.right() <= c.right() && r.bottom() <= c.bottom(), "{item:?}");
        }
    }

    #[test]
    fn the_knobs_keep_their_value_to_their_tooltip_and_the_noise_mode_is_beside_its_filter_type() {
        let d = test_draft();
        let layout = test_layout();
        let built = build(&d, (&["p".to_owned()], "p"), &layout, (0, &[]), &|_| None);
        let fields = all_fields(&d);
        let item = |path: &str| field_item(&built.items, &fields, path);
        let text = |path: &str| match &item(path).kind {
            Kind::Value { text, .. } => text.clone(),
            other => panic!("{path}: {other:?}"),
        };
        for path in ["fm.amount", "unison.detune", "noise.mix", "lfo.freq", "vco1.detune", "masterVolume"] {
            assert_eq!(text(path), "", "{path}: continuous");
        }
        assert!(
            matches!(&item("unison.count").kind, Kind::Spin { labels, selected: 0, .. } if labels.first().is_some_and(|l| l == "1")),
            "the unison's layers on a spin"
        );
        assert_eq!(model::choice_value("unison.count", "3"), Value::from(3.0), "a number, as a preset holds it");
        let (kind, mode) = (item("noise.filterType").rect, item("noise.mode").rect);
        assert_eq!(mode.y, kind.y, "in its line");
        assert!(mode.x >= kind.right(), "beside it");
    }
}
