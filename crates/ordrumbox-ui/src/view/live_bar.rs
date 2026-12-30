//! Where the live bar's controls sit: a strip of metal across the window's
//! foot, right above the info line, as high as the header and holding three
//! cards in its look, laid out by the header's [`Cards`]. First the
//! pattern's generation, in every view: style, ♫, the drum, bass and chord
//! lines, scale and key, groove, energy and complexity, then quantize and
//! clear, which edit the notes there are.
//! Then, over a pattern, what plays live: Perform's LED before its title and
//! Evolve's after it, the triggers on two rows, the stutters
//! after the first, GATE and the variation macro after the second; in the
//! song view, the arrangement's buttons instead. Last, the pattern's tries,
//! on two rows, KEEP in the last place.
//! The cards keep their place and their size whatever they show.

use super::header::{
    CONTROL_GAP, Cards, GROOVE_AMOUNT_LABEL, MACRO_KNOB_W, MACROS, METAL_PAD, ROW_H, SONG_BADGE, after_badge,
    metal_right,
};
use crate::canvas::text_width;
use crate::frame::{LIVE_BAR_HEIGHT, live_bar_top, margin};
use crate::image::{self, DJ_REST};
use crate::panel::hardware::{CARD_HEAD, card_title_y};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::song_button::SongButton;
use crate::theme::{self, Look};
use ordrumbox_core::{Stutter, Trigger};
use ordrumbox_logic::tries::TRY_COUNT;

/// The generation card's title.
const GENERATE_TITLE: &str = "GENERATE";
/// Its title in the cartoon look, beside the DJ.
const DJ_TITLE: &str = "ASK THE DJ";
/// What Perform is called on a control: the live card's title over a pattern,
/// right of its LED, and the musician's bubble in JAM.
pub const PERFORM_LABEL: &str = "PERFORM";
/// The label right of Evolve's LED.
pub const EVOLVE_LABEL: &str = "EVOLVE";
/// How many buttons [`SongButton::arrange`] lists.
const ARRANGE_COUNT: usize = 16;
/// The live card's title in the song view, after the SONG badge.
pub const ARRANGE_TITLE: &str = "ARRANGE";
/// The label over the stutters' buttons, in the live card's band.
pub const STUTTER_LABEL: &str = "STUTTER";

/// The title of the tries' card, and its button.
pub const TRIES_TITLE: &str = "YOUR TRIES";
pub const KEEP_LABEL: &str = "KEEP";
/// The width of a try's picture (at scale 1).
const TRY_W: i32 = 30;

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
const BUTTON_PAD: i32 = 8;
/// The space between two groups of buttons and between the parts of a row
/// (at scale 1).
const GROUP_GAP: i32 = 12;
/// The variation slider's width, its label beside it (at scale 1).
const SLIDER_W: i32 = 104;
/// The space between the DJ and the first card (at scale 1).
const DJ_GAP: i32 = 6;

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

/// Where the tries' card and its controls are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TryControls {
    pub card: Rect,
    /// The places of the tries, KEEP after them.
    pub places: [Rect; TRY_COUNT],
    pub keep: Rect,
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
    /// Evolve's LED after Perform's title, its label right of it.
    pub evolve: Rect,
    /// The arrangement's buttons in the song view, as
    /// [`SongButton::arrange`] lists them.
    pub arrange: [Rect; ARRANGE_COUNT],
    /// The pattern's tries, after the live card.
    pub tries: TryControls,
    /// The DJ of the cartoon look, before the cards; none in another look or
    /// in a window with no room for him.
    pub dj: Option<Rect>,
}

/// Where the label of the LED `led` starts.
#[must_use]
pub fn led_label_x(led: Rect, s: Scale) -> i32 {
    led.right() + LED_GAP * s
}

/// The generation card's columns, in the card `c` has opened.
fn generate_controls(c: &mut Cards) -> GenerateControls {
    let ([style, generate], parts) = c.rows([100, 44], [46, 46, 48]);
    let ([scale], [key]) = c.rows([86], [86]);
    // The groove list over nothing: its knob is beside it, as the macros'.
    let ([groove], []) = c.rows([86], []);
    let groove_amount = c.knob(GROOVE_AMOUNT_LABEL, MACRO_KNOB_W);
    let [(_, energy), (_, complexity), _] = MACROS;
    let (energy, complexity) = (c.knob(energy, MACRO_KNOB_W), c.knob(complexity, MACRO_KNOB_W));
    let ([quantize], [clear]) = c.rows([44], [44]);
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

/// The generation card's title in the look in use.
#[must_use]
pub fn generate_title() -> &'static str {
    match theme::look() {
        Look::Flat => GENERATE_TITLE,
        Look::Cartoon => DJ_TITLE,
    }
}

/// The live bar of a window `width` × `height` at `scale`. In the cartoon
/// look the DJ stands at its left end and the cards start after him, when the
/// window has room for him: only its width tells, so nothing moves in it.
#[must_use]
pub fn live_bar(width: i32, height: i32, scale: Scale) -> LiveBar {
    let bar = lay_out(width, height, scale, 0);
    if theme::look() == Look::Flat {
        return bar;
    }
    let (left, h) = (bar.generate_card.x, bar.generate_card.h);
    let dj = Rect::new(left, bar.generate_card.y, image::dj(DJ_REST).width_for(h), h);
    let room = dj.w + DJ_GAP * scale;
    if bar.width(scale) + room > width {
        return bar;
    }
    LiveBar { dj: Some(dj), ..lay_out(width, height, scale, room) }
}

/// The places of the arrangement's buttons from `left`, on the rows at
/// `row_0` and `row_1`, all as wide as the widest, and where they end.
fn arrange_places(left: i32, (row_0, row_1): (i32, i32), s: Scale) -> ([Rect; 16], i32) {
    let widest = SongButton::arrange().map(|b| text_width(b.label(), s) + BUTTON_PAD * s).max().unwrap_or(0);
    let ([[a0, a1, a2, a3], [a4, a5, a6, a7]], first_row_end) = groups(left, row_0, [[widest; 4]; 2], s);
    let ([[a8, a9, a10]], exports_end) = groups(left, row_1, [[widest; 3]], s);
    let ([[a11, a12]], measures_end) = groups(exports_end + GROUP_GAP * s, row_1, [[widest; 2]], s);
    let ([[a13, a14, a15]], second_row_end) = groups(measures_end + GROUP_GAP * s, row_1, [[widest; 3]], s);
    let places = [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15];
    (places, first_row_end.max(second_row_end))
}

/// The live bar with its first card `shift` pixels from the left end.
fn lay_out(width: i32, height: i32, scale: Scale, shift: i32) -> LiveBar {
    let s = scale;
    let top = live_bar_top(height, s);
    let metal_h = LIVE_BAR_HEIGHT * s - s.px();
    let mut c = Cards::new(s, margin(s) + METAL_PAD * s + shift, top + METAL_PAD * s);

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

    let (arrange, arrange_end) = arrange_places(left, (row_0, row_1), s);

    // The band: Perform's LED and the title, Evolve's LED and its label after
    // it, or the arrangement's badge and title; the card is as wide as its widest row or its band.
    let card_y = top + METAL_PAD * s;
    let led_y = card_y + (CARD_HEAD - LED_SIZE) / 2 * s;
    let perform = Rect::new(left, led_y, LED_SIZE * s, LED_SIZE * s);
    let title_x = led_label_x(perform, s);
    let evolve_x = title_x + text_width(PERFORM_LABEL, s) + GROUP_GAP * s;
    let evolve = Rect::new(evolve_x, led_y, LED_SIZE * s, LED_SIZE * s);
    let band_end = after_badge(title_x, SONG_BADGE, s) + text_width(ARRANGE_TITLE, s);
    let right = [stutters_end, variation.right(), arrange_end, band_end].into_iter().max().unwrap_or(left);
    c.end_column(right);
    c.close();

    c.open();
    let ([p0, p1, p2, p3], [p4, p5, p6, keep]) = c.rows([TRY_W; 4], [TRY_W; 4]);
    c.close();

    let [generate_card, card, tries_card] = c.finish();
    let metal_w = width.max(metal_right(tries_card, s) + margin(s));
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
        variation_text_y: variation.text_top(s),
        evolve,
        arrange,
        tries: TryControls { card: tries_card, places: [p0, p1, p2, p3, p4, p5, p6], keep },
        dj: None,
    }
}

impl LiveBar {
    /// The window's width the live bar needs: up to its last card, the
    /// metal's padding and the margin.
    #[must_use]
    pub fn width(&self, scale: Scale) -> i32 {
        metal_right(self.tries.card, scale) + margin(scale)
    }
}
