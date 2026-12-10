//! Where the live bar's controls sit: a strip of metal across the window's
//! foot, right above the info line, as high as the header and holding two
//! cards in its look, laid out by the header's [`Cards`]. First the
//! pattern's generation, in every view: style, ♫, the drum, bass and chord
//! lines, scale and key, quantize and clear, groove, energy and complexity.
//! Then, over a pattern, what plays live: Perform's LED before LIVE and
//! Evolve's at the band's right end, the thirteen triggers on two rows, the
//! stutters after the first, GATE and the variation macro after the second; in the song view, the arrangement's buttons instead.
//! The cards keep their place and their size whatever they show. Right of
//! the live card, the orDrumbox logo, when the window leaves room for it.

use super::header::{
    CONTROL_GAP, Cards, GROOVE_AMOUNT_LABEL, MACRO_KNOB_W, MACROS, METAL_PAD, ROW_H, SONG_BADGE, after_badge,
};
use crate::canvas::text_width;
use crate::frame::{LIVE_BAR_HEIGHT, live_bar_top, margin};
use crate::image::LOGO;
use crate::panel::Rect;
use crate::panel::hardware::{CARD_HEAD, CARD_PAD, card_title_y};
use crate::scale::Scale;
use crate::song_button::SongButton;
use ordrumbox_core::{Stutter, Trigger};

/// The generation card's title.
pub const GENERATE_TITLE: &str = "GENERATE";
/// The live card's title over a pattern, right of Perform's LED.
pub const LIVE_TITLE: &str = "LIVE";
/// The label right of Evolve's LED.
pub const EVOLVE_LABEL: &str = "EVOLVE";
/// The live card's title in the song view, after the SONG badge.
pub const ARRANGE_TITLE: &str = "ARRANGE";
/// The label over the stutters' buttons, in the live card's band.
pub const STUTTER_LABEL: &str = "STUTTER";

/// Perform's triggers in three groups of four: those with a key first
/// (Shift+F5–F9), then the moves over the notes. The first two groups make
/// the first row, the third starts the second, [`GATE`] after it.
pub const TRIGGER_GROUPS: [[Trigger; 4]; 3] = [
    [Trigger::Fill, Trigger::Drop, Trigger::Sweep, Trigger::Echo],
    [Trigger::Swap, Trigger::Repeat, Trigger::Half, Trigger::Percs],
    [Trigger::Octave, Trigger::Double, Trigger::Shuffle, Trigger::Reverse],
];

/// The trigger alone after the second row's group: it cuts the strips, as
/// those of the first group do, but has no key.
pub const GATE: Trigger = Trigger::Gate;

/// An LED's size and the space before its label (at scale 1).
const LED_SIZE: i32 = 10;
const LED_GAP: i32 = 4;
/// The room around a trigger's or a button's label (at scale 1).
const BUTTON_PAD: i32 = 10;
/// The space between two groups of buttons and between the parts of a row
/// (at scale 1).
const GROUP_GAP: i32 = 12;
/// The variation slider's width, its label beside it (at scale 1).
const SLIDER_W: i32 = 140;
/// The logo's height and its space after the live card (at scale 1).
const LOGO_HEIGHT: i32 = 44;
const LOGO_GAP: i32 = 12;

/// Where the generation card's controls are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GenerateControls {
    /// The style list and ♫ (a new pattern in that style).
    pub style: Rect,
    pub generate: Rect,
    /// New drum, bass and chord lines, once.
    pub parts: [Rect; 3],
    /// The scale and the key.
    pub scale: Rect,
    pub key: Rect,
    /// Quantize over clear (humanize and compact are in the Edit menu).
    pub edit_buttons: [Rect; 2],
    /// The pattern's groove list and its amount knob.
    pub groove: Rect,
    pub groove_amount: Rect,
    /// Energy and complexity: the first two of [`MACROS`].
    pub macros: [Rect; 2],
}

/// Where the live bar's controls are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveBar {
    /// The metal across the window, under the main editor and the panels.
    pub metal: Rect,
    /// The generation card, left.
    pub generate_card: Rect,
    pub generate: GenerateControls,
    /// The live card, right of it: LIVE, or ARRANGE in the song view.
    pub card: Rect,
    /// Where the cards' titles and labels in their bands are drawn.
    pub text_y: i32,
    /// The live card's title's left edge: right of Perform's LED, in every view.
    pub title_x: i32,
    /// Perform's LED, left of LIVE: the pattern plays its moves by itself.
    pub perform: Rect,
    /// Perform's triggers, as [`TRIGGER_GROUPS`] lists them, and [`GATE`]'s.
    pub triggers: [[Rect; 4]; 3],
    pub gate: Rect,
    /// The stutters' buttons, as [`Stutter::ALL`] lists them, right of the
    /// triggers' first row; their label over them, in the card's band.
    pub stutters: [Rect; 4],
    /// The variation macro's slider, its label left of it at
    /// (`variation_label_x`, `variation_text_y`).
    pub variation: Rect,
    pub variation_label_x: i32,
    pub variation_text_y: i32,
    /// Evolve's LED at the band's right end, its label right of it.
    pub evolve: Rect,
    /// The arrangement's buttons in the song view, as
    /// [`SongButton::ARRANGE`] lists them.
    pub arrange: [[Rect; 4]; 3],
    /// The orDrumbox logo, right of the live card and centred on it; none
    /// when the window is too narrow for it.
    pub logo: Option<Rect>,
}

/// Where the label of the LED `led` starts.
#[must_use]
pub fn led_label_x(led: Rect, s: Scale) -> i32 {
    led.x + led.w + LED_GAP * s
}

/// The generation card's columns, in the card `c` has opened.
fn generate_controls(c: &mut Cards) -> GenerateControls {
    let ([style, generate], parts) = c.rows([124, 20], [46, 46, 48]);
    let ([scale], [key]) = c.rows([86], [86]);
    let ([quantize], [clear]) = c.rows([48], [48]);
    // The groove list over nothing: its knob is beside it, as the macros'.
    let ([groove], []) = c.rows([86], []);
    let groove_amount = c.knob(GROOVE_AMOUNT_LABEL, MACRO_KNOB_W);
    let [(_, energy), (_, complexity), _] = MACROS;
    let (energy, complexity) = (c.knob(energy, MACRO_KNOB_W), c.knob(complexity, MACRO_KNOB_W));
    GenerateControls {
        style,
        generate,
        parts,
        scale,
        key,
        edit_buttons: [quantize, clear],
        groove,
        groove_amount,
        macros: [energy, complexity],
    }
}

/// Buttons `widths` wide left to right from `x` at `y`, `ROW_H` high; the
/// groups [`GROUP_GAP`] apart. Returns them and where the row ends.
fn groups<const N: usize, const G: usize>(x: i32, y: i32, widths: [[i32; N]; G], s: Scale) -> ([[Rect; N]; G], i32) {
    let mut x = x;
    let rects = widths.map(|group| {
        let rects = group.map(|w| {
            let rect = Rect::new(x, y, w, ROW_H * s);
            x += w + CONTROL_GAP * s;
            rect
        });
        x += (GROUP_GAP - CONTROL_GAP) * s;
        rects
    });
    (rects, x - GROUP_GAP * s)
}

/// The live bar of a window `width` × `height` at `scale`.
#[must_use]
pub fn live_bar(width: i32, height: i32, scale: Scale) -> LiveBar {
    let s = scale;
    let top = live_bar_top(height, s);
    let metal_h = LIVE_BAR_HEIGHT * s - s.px();
    let mut c = Cards::new(s, margin(s) + METAL_PAD * s, top + METAL_PAD * s);

    c.open();
    let generate = generate_controls(&mut c);
    c.close();

    c.open();
    let left = c.x();
    let (row_0, row_1) = (c.row_y(0), c.row_y(1));
    let label_width = |label: &str| text_width(label, s) + BUTTON_PAD * s;
    let [first, second, third] = TRIGGER_GROUPS.map(|group| group.map(|t| label_width(t.label())));
    let ([first, second], first_end) = groups(left, row_0, [first, second], s);
    let ([third], third_end) = groups(left, row_1, [third], s);
    let ([[gate]], gate_end) = groups(third_end + GROUP_GAP * s, row_1, [[label_width(GATE.label())]], s);
    // One segmented control: its buttons side by side, no gap between them.
    let mut stutters_end = first_end + GROUP_GAP * s;
    let stutters = Stutter::ALL.map(|t| {
        let rect = Rect::new(stutters_end, row_0, label_width(t.label()), ROW_H * s);
        stutters_end += rect.w;
        rect
    });
    let variation_label_x = gate_end + GROUP_GAP * s;
    let [_, _, (_, variation_label)] = MACROS;
    let slider_x = variation_label_x + text_width(variation_label, s) + CONTROL_GAP * s;
    let variation = Rect::new(slider_x, row_1, SLIDER_W * s, ROW_H * s);

    let widest = SongButton::ARRANGE.as_flattened().iter().map(|b| label_width(b.label())).max().unwrap_or(0);
    let ([arrange_0, arrange_1], arrange_end) = groups(left, row_0, [[widest; 4]; 2], s);
    let ([arrange_2], _) = groups(left, row_1, [[widest; 4]], s);

    // The band: Perform's LED and the title, Evolve's LED and its label at
    // the right end; the card is as wide as its widest row or its band.
    let card_y = top + METAL_PAD * s;
    let led_y = card_y + (CARD_HEAD - LED_SIZE) / 2 * s;
    let perform = Rect::new(left, led_y, LED_SIZE * s, LED_SIZE * s);
    let title_x = led_label_x(perform, s);
    let evolve_w = (LED_SIZE + LED_GAP) * s + text_width(EVOLVE_LABEL, s);
    let band_end = after_badge(title_x, SONG_BADGE, s) + text_width(ARRANGE_TITLE, s) + GROUP_GAP * s + evolve_w;
    let right = [stutters_end, variation.x + variation.w, arrange_end, band_end].into_iter().max().unwrap_or(left);
    c.end_column(right);
    c.close();

    let [generate_card, card] = [0, 1].map(|i| c.cards().get(i).copied().unwrap_or_default());
    let evolve = Rect::new(card.x + card.w - CARD_PAD * s - evolve_w, led_y, LED_SIZE * s, LED_SIZE * s);
    let metal_w = width.max(card.x + card.w + METAL_PAD * s + margin(s));
    let logo = logo_rect(card, width, s);
    LiveBar {
        metal: Rect::new(0, top, metal_w, metal_h),
        generate_card,
        generate,
        card,
        text_y: card_title_y(card_y, s),
        title_x,
        perform,
        triggers: [first, second, third],
        gate,
        stutters,
        variation,
        variation_label_x,
        variation_text_y: variation.y + (variation.h - 8 * s) / 2,
        evolve,
        arrange: [arrange_0, arrange_1, arrange_2],
        logo,
    }
}

/// The logo's place right of the live `card`, in a window `width` wide: it
/// depends only on the card, so it never moves; none when it does not fit
/// before the metal's padding and the margin.
fn logo_rect(card: Rect, width: i32, s: Scale) -> Option<Rect> {
    let h = (LOGO_HEIGHT * s).min(card.h);
    let w = LOGO.width_for(h);
    let x = card.x + card.w + LOGO_GAP * s;
    let rect = Rect::new(x, card.y + (card.h - h) / 2, w, h);
    (x + w <= width - METAL_PAD * s - margin(s)).then_some(rect)
}

impl LiveBar {
    /// The window's width the live bar needs: up to its last card, the
    /// metal's padding and the margin.
    #[must_use]
    pub fn width(&self, scale: Scale) -> i32 {
        self.card.x + self.card.w + METAL_PAD * scale + margin(scale)
    }
}
