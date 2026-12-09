//! Where the live bar's controls sit: a strip of metal across the window's
//! foot, right above the info line, holding one card in the header's look
//! with one row of controls. Over a pattern: Perform's LED before LIVE, the
//! twelve triggers, the variation macro, and Evolve's LED at the card's
//! right end; in the song view, the arrangement's buttons after its title.
//! The card keeps its place and its size whatever it shows.

use super::header::{CARD_PAD, CONTROL_GAP, METAL_PAD, SONG_BADGE, after_badge};
use crate::canvas::text_width;
use crate::frame::{LIVE_BAR_HEIGHT, live_bar_top, margin};
use crate::panel::Rect;
use crate::scale::Scale;
use crate::song_button::SongButton;
use ordrumbox_core::Trigger;

/// The card's title over a pattern, right of Perform's LED.
pub const LIVE_TITLE: &str = "LIVE";
/// The label right of Evolve's LED.
pub const EVOLVE_LABEL: &str = "EVOLVE";
/// The card's title in the song view, after the SONG badge.
pub const ARRANGE_TITLE: &str = "ARRANGE";

/// Perform's triggers in three groups of four: those with a key first
/// (Shift+F5–F9), then the moves over the notes.
pub const TRIGGER_GROUPS: [[Trigger; 4]; 3] = [
    [Trigger::Fill, Trigger::Drop, Trigger::Sweep, Trigger::Echo],
    [Trigger::Swap, Trigger::Repeat, Trigger::Half, Trigger::Percs],
    [Trigger::Octave, Trigger::Double, Trigger::Shuffle, Trigger::Reverse],
];

/// An LED's size and the space before its label (at scale 1).
const LED_SIZE: i32 = 10;
const LED_GAP: i32 = 4;
/// A trigger's or a button's height, and the room around its label (at
/// scale 1).
const BUTTON_H: i32 = 14;
const BUTTON_PAD: i32 = 10;
/// The space between two groups of buttons and between the parts of the
/// row (at scale 1).
const GROUP_GAP: i32 = 12;
/// The variation slider's width, its label beside it (at scale 1).
const SLIDER_W: i32 = 140;

/// Where the live bar's controls are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveBar {
    /// The metal across the window, under the main editor and the panels.
    pub metal: Rect,
    /// The card on the metal.
    pub card: Rect,
    /// Where the card's texts (title, labels) are drawn.
    pub text_y: i32,
    /// The title's left edge: right of Perform's LED, in every view.
    pub title_x: i32,
    /// Perform's LED, left of LIVE: the pattern plays its moves by itself.
    pub perform: Rect,
    /// Perform's triggers, as [`TRIGGER_GROUPS`] lists them.
    pub triggers: [[Rect; 4]; 3],
    /// The variation macro's slider, its label left of it at `variation_label_x`.
    pub variation: Rect,
    pub variation_label_x: i32,
    /// Evolve's LED at the card's right end, its label right of it.
    pub evolve: Rect,
    /// The arrangement's buttons in the song view, as
    /// [`SongButton::ARRANGE`] lists them.
    pub arrange: [[Rect; 4]; 3],
}

/// Lays out groups of buttons left to right on one row.
struct Row {
    s: Scale,
    x: i32,
    y: i32,
}

impl Row {
    /// Groups of buttons, each `widths` wide, the groups [`GROUP_GAP`] apart.
    fn groups(&mut self, widths: [[i32; 4]; 3]) -> [[Rect; 4]; 3] {
        let s = self.s;
        widths.map(|group| {
            let rects = group.map(|w| {
                let rect = Rect::new(self.x, self.y, w, BUTTON_H * s);
                self.x += w + CONTROL_GAP * s;
                rect
            });
            self.x += (GROUP_GAP - CONTROL_GAP) * s;
            rects
        })
    }
}

/// Where the label of the LED `led` starts.
#[must_use]
pub fn led_label_x(led: Rect, s: Scale) -> i32 {
    led.x + led.w + LED_GAP * s
}

/// The live bar of a window `width` × `height` at `scale`.
#[must_use]
pub fn live_bar(width: i32, height: i32, scale: Scale) -> LiveBar {
    let s = scale;
    let top = live_bar_top(height, s);
    let metal_h = LIVE_BAR_HEIGHT * s - s.px();
    let card_x = margin(s) + METAL_PAD * s;
    let (card_y, card_h) = (top + METAL_PAD * s, metal_h - 2 * METAL_PAD * s);
    let led_y = card_y + (card_h - LED_SIZE * s) / 2;
    let perform = Rect::new(card_x + CARD_PAD * s, led_y, LED_SIZE * s, LED_SIZE * s);
    let title_x = led_label_x(perform, s);
    let button_y = card_y + (card_h - BUTTON_H * s) / 2;

    let label_width = |label: &str| text_width(label, s) + BUTTON_PAD * s;
    let mut row = Row { s, x: title_x + text_width(LIVE_TITLE, s) + GROUP_GAP * s, y: button_y };
    let triggers = row.groups(TRIGGER_GROUPS.map(|group| group.map(|t| label_width(t.label()))));
    let variation_label_x = row.x;
    let [_, _, (_, variation_label)] = super::MACROS;
    let slider_x = variation_label_x + text_width(variation_label, s) + CONTROL_GAP * s;
    let variation = Rect::new(slider_x, button_y, SLIDER_W * s, BUTTON_H * s);
    let evolve_w = (LED_SIZE + LED_GAP) * s + text_width(EVOLVE_LABEL, s);
    let pattern_right = variation.x + variation.w + GROUP_GAP * s + evolve_w;

    let arrange_x = after_badge(title_x, SONG_BADGE, s) + text_width(ARRANGE_TITLE, s) + GROUP_GAP * s;
    let widest = SongButton::ARRANGE.as_flattened().iter().map(|b| label_width(b.label())).max().unwrap_or(0);
    let mut row = Row { s, x: arrange_x, y: button_y };
    let arrange = row.groups([[widest; 4]; 3]);
    // The row ends a group gap past its last button.
    let song_right = row.x - GROUP_GAP * s;

    let card_right = pattern_right.max(song_right) + CARD_PAD * s;
    let card = Rect::new(card_x, card_y, card_right - card_x, card_h);
    let evolve = Rect::new(card_right - CARD_PAD * s - evolve_w, led_y, LED_SIZE * s, LED_SIZE * s);
    let metal_w = width.max(card_right + METAL_PAD * s + margin(s));
    LiveBar {
        metal: Rect::new(0, top, metal_w, metal_h),
        card,
        text_y: card_y + (card_h - 8 * s) / 2,
        title_x,
        perform,
        triggers,
        variation,
        variation_label_x,
        evolve,
        arrange,
    }
}

impl LiveBar {
    /// The window's width the live bar needs: up to its card, the metal's
    /// padding and the margin.
    #[must_use]
    pub fn width(&self, scale: Scale) -> i32 {
        self.card.x + self.card.w + METAL_PAD * scale + margin(scale)
    }
}
