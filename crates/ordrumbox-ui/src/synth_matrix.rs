//! The synth editor's Matrix card: a line per route in use and one free
//! line to start a new one, each a source and a target (spins) and an
//! amount, fields of the preset's `matrix` group; [`LINES_SHOWN`] of them
//! at once, the others along a scroll bar.

use ordrumbox_core::json::Object;
use ordrumbox_engine::synth_model as model;
use ordrumbox_engine::synth_preset::{MATRIX_SOURCES, MATRIX_TARGET_OFF, MatrixField};

use crate::control::{Format, Spec};
use crate::panel::scroll_thumb;
use crate::panel::{Item, Kind};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::synth_control::field_id;

/// Widths of a line's source and target lists and of its amount, scale units.
const SOURCE_W: i32 = 62;
const TARGET_W: i32 = 120;
const AMOUNT_W: i32 = 96;
const LINE_GAP: i32 = 4;
/// A line's height, with the space under it.
const LINE_H: i32 = 18;
/// The height of a line's controls.
const SLOT_H: i32 = 13;

/// The sources named on their spin, to fit it: those whose code is not their name.
const SOURCE_LABELS: [(&str, &str); 7] = [
    ("lfo1", "LFO1"),
    ("lfo2", "LFO2"),
    ("env", "Env"),
    ("modEnv", "Mod env"),
    ("velocity", "Vel"),
    ("key", "Key"),
    ("random", "Random"),
];

/// The spin of list field `path`: its options as (value, label), no target shown as "off".
fn spin(draft: &Object, path: &str, options: &[&str]) -> Kind {
    let label = |option: &str| {
        let named = SOURCE_LABELS.iter().find(|(code, _)| *code == option).map(|(_, label)| *label);
        if option == MATRIX_TARGET_OFF { "off".to_owned() } else { named.unwrap_or(option).to_owned() }
    };
    Kind::spin(
        options.iter().map(|&option| option.to_owned()).collect(),
        options.iter().map(|&option| label(option)).collect(),
        model::chosen_index(draft, path, options.iter().copied()),
    )
}

/// The lines the card shows at once; more scroll, along a bar beside them.
pub const LINES_SHOWN: usize = 6;
/// [`LINES_SHOWN`] in pixels' type (a small constant: nothing is lost).
const LINES_SHOWN_I32: i32 = LINES_SHOWN as i32;
/// The scroll bar's width and the space left of it (scale units), its shortest thumb.
const BAR_W: i32 = 6;
const BAR_GAP: i32 = 4;
const MIN_THUMB: i32 = 10;

/// The lines of the matrix listed (those in use, then a free one), from
/// the first one scrolled to, and the scroll bar beside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixList {
    /// The scroll bar, its room kept whether it scrolls or not.
    bar: Rect,
    /// The first line listed that is shown.
    first: usize,
    /// How many lines are listed.
    total: usize,
    scale: Scale,
}

impl MatrixList {
    /// The scroll bar, its room kept whether it scrolls or not.
    #[must_use]
    pub const fn bar(&self) -> Rect {
        self.bar
    }

    /// The first line listed that is shown.
    #[must_use]
    pub const fn first(&self) -> usize {
        self.first
    }

    /// How many lines are listed.
    #[cfg(test)]
    #[must_use]
    pub const fn total(&self) -> usize {
        self.total
    }

    /// More lines are listed than shown: the scroll bar is there.
    #[must_use]
    pub const fn scrolls(&self) -> bool {
        self.total > LINES_SHOWN
    }

    /// The furthest the list scrolls to.
    #[must_use]
    pub const fn last_first(&self) -> usize {
        self.total.saturating_sub(LINES_SHOWN)
    }

    /// Start and length of the thumb, down the bar.
    #[must_use]
    pub fn thumb(&self) -> (i32, i32) {
        scroll_thumb::thumb((self.bar.y, self.bar.h), self.first, LINES_SHOWN, self.total, MIN_THUMB * self.scale)
    }

    /// The first line that puts the thumb centred on `y`.
    #[must_use]
    pub fn first_at(&self, y: i32) -> usize {
        scroll_thumb::first_at((self.bar.y, self.bar.h), y, LINES_SHOWN, self.total, MIN_THUMB * self.scale)
    }

    /// The same, moved by `(x, y)`.
    #[must_use]
    pub const fn moved(self, x: i32, y: i32) -> Self {
        Self { bar: self.bar.moved(x, y), ..self }
    }
}

/// Push the lines of the matrix listed from `(x, y)`, from line `first` of
/// them (kept in range); the x right of the card's content, the y under it
/// (the same whatever is listed), and the list.
/// `fields` is [`super::synth_fields::all_fields`], where a field's place is its id.
pub(super) fn push_lines(
    items: &mut Vec<Item>,
    draft: &Object,
    fields: &[String],
    (x, y, first): (i32, i32, usize),
    s: Scale,
) -> (i32, i32, MatrixList) {
    let targets = model::matrix_targets();
    let listed = model::matrix_lines_listed(draft);
    let first = first.min(listed.len().saturating_sub(LINES_SHOWN));
    let amount_x = x + (SOURCE_W + TARGET_W + 2 * LINE_GAP) * s;
    let spec = Spec::slider(-1.0, 1.0, 0.01, 0.0).percent();
    for (slot, &n) in (0..).zip(listed.iter().skip(first).take(LINES_SHOWN)) {
        let top = y + slot * LINE_H * s;
        let [source_path, target_path, amount_path] =
            [MatrixField::Source, MatrixField::Target, MatrixField::Amount].map(|field| field.path(n));
        let source = Rect::new(x, top, SOURCE_W * s, SLOT_H * s);
        let target = Rect::new(x + (SOURCE_W + LINE_GAP) * s, top, TARGET_W * s, SLOT_H * s);
        let amount = Rect::new(amount_x, top, AMOUNT_W * s, SLOT_H * s);
        items.push(Item::new(field_id(fields, &source_path), source, spin(draft, &source_path, &MATRIX_SOURCES)));
        items.push(Item::new(field_id(fields, &target_path), target, spin(draft, &target_path, &targets)));
        let value = model::number(draft, &amount_path).unwrap_or(0.0).clamp(spec.min, spec.max);
        let text = Format::Percent.value(value, "");
        items.push(Item::new(
            field_id(fields, &amount_path),
            amount,
            Kind::Value { spec, value, label: None, text, lfo: false },
        ));
    }
    let lines_h = LINES_SHOWN_I32 * LINE_H * s;
    let bar = Rect::new(amount_x + (AMOUNT_W + BAR_GAP) * s, y, BAR_W * s, lines_h - (LINE_H - SLOT_H) * s);
    let list = MatrixList { bar, first, total: listed.len(), scale: s };
    (bar.right(), y + lines_h, list)
}
