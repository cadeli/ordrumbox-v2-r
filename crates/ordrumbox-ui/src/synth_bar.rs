//! The synth editor's preset bar, above the cards: the preset list, its
//! buttons (delete, new, duplicate, revert, tags, export, import), the
//! list of the cards to fold or unfold, and the family of the preset.

use crate::control::Style;
use crate::editors::Choice;
use crate::panel::{Id, Item, Kind, Rect};
use crate::scale::Scale;

/// A button of the synth editor's head: those of the preset bar, and the
/// one that gives the preset to the track edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SynthButton {
    Delete,
    New,
    Duplicate,
    Revert,
    Tags,
    Export,
    Import,
    /// Opens the list of the cards, to fold or unfold one.
    Cards,
    /// Shows the preset's children in the place of the cards, to breed a sound.
    Breed,
    /// Puts the track editor's track on the preset shown.
    Use,
}

/// The bar's buttons: id, label, width (scale units).
pub const BUTTONS: [(SynthButton, &str, i32); 9] = [
    (SynthButton::Delete, "x", 20),
    (SynthButton::New, "+", 20),
    (SynthButton::Duplicate, "Duplicate", 60),
    (SynthButton::Revert, "Revert", 56),
    (SynthButton::Tags, "Tags", 44),
    (SynthButton::Export, "Export", 56),
    (SynthButton::Import, "Import", 56),
    (SynthButton::Cards, "Cards", 50),
    (SynthButton::Breed, "Breed", 50),
];

/// The heights of the bar's controls, the width of the preset list, and the
/// space between two of them (at scale 1).
const BAR_H: i32 = 14;
const PRESET_W: i32 = 180;
const GAP: i32 = 4;

/// Where the bar's controls are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub preset: Rect,
    pub buttons: [Rect; BUTTONS.len()],
}

impl Bar {
    /// The bar from `(x, top)`.
    #[must_use]
    pub fn new(x: i32, top: i32, s: Scale) -> Self {
        let preset = Rect::new(x, top, PRESET_W * s, BAR_H * s);
        let mut x = preset.right() + 2 * GAP * s;
        let buttons = BUTTONS.map(|(_, _, w)| {
            let r = Rect::new(x, top, w * s, BAR_H * s);
            x += (w + GAP) * s;
            r
        });
        Self { preset, buttons }
    }
}

/// The bar's items for preset `current` of `presets`; while it `is_breeding`,
/// its button is lit and there is no card to fold.
pub fn push_bar(items: &mut Vec<Item>, (presets, current): (&[String], &str), bar: &Bar, is_breeding: bool) {
    let preset = Choice::select(presets.to_vec(), current).kind();
    items.push(Item::new(Some(Id::SynthPreset), bar.preset, preset));
    for ((id, label, _), rect) in BUTTONS.iter().zip(bar.buttons) {
        let kind = match id {
            SynthButton::Cards if is_breeding => Kind::Disabled { label: (*label).into(), style: Style::Stepper },
            _ => Kind::Button { label: (*label).into(), on: is_breeding && *id == SynthButton::Breed },
        };
        items.push(Item::new(Some(Id::SynthButton(*id)), rect, kind));
    }
}
