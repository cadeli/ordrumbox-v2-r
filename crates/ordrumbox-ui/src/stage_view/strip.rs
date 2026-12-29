//! The strip at the top of the stage: its buttons and, over the pads, what a
//! set needs: the places of the loop, Evolve, the variation, and Perform in the
//! musician's bubble.

use super::{StageLayout, TEXT_LINE};
use crate::canvas::Canvas;
use crate::panel::{Rect, fill_rounded, hardware};
use crate::scale::Scale;
use crate::theme::{self, Look, cartoon};
use crate::view::PERFORM_LABEL;

// Sizes, at scale 1.
const GAP: i32 = 6;
pub(super) const STRIP_H: i32 = 16;
const PADS_W: i32 = 44;
const LIST_W: i32 = 40;
const BINAURAL_W: i32 = 66;
const PEDALS_W: i32 = 56;
const LEARN_W: i32 = 42;
const PLACES_W: i32 = 112;
const EVOLVE_W: i32 = 58;
const VARIATION_LABEL_W: i32 = 66;
const VARIATION_W: i32 = 100;
const VARIATION_LABEL: &str = "VARIATION";
/// PERFORM, in the musician's bubble.
const BUBBLE: (i32, i32) = (76, 20);
/// How far across the musician's place his bubble starts, beside his head.
const BUBBLE_ACROSS: f64 = 0.9;
/// How many places of the loop the strip shows.
const PLACE_COUNT: usize = 8;

/// The controls over the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strip {
    /// The buttons of the drawer of pads, of the list, of the binaural sound and of MIDI.
    pub pads: Rect,
    pub list: Rect,
    pub binaural: Rect,
    /// The button of the pedals, in the stage's place.
    pub pedals: Rect,
    pub learn: Rect,
    /// What is there while the pads take the live bar's place.
    pub live: Option<LiveStrip>,
}

/// What the live bar has and the pads have not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveStrip {
    pub places: Rect,
    pub evolve: Rect,
    /// The plate under the variation: its word and its slider.
    pub variation_plate: Rect,
    pub variation: Rect,
    pub bubble: Rect,
}

/// How the live part of the strip is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveState {
    /// How far the loop has played, from 0 to 1, while it plays.
    pub played: Option<f64>,
    /// Perform mode plays by itself.
    pub is_auto: bool,
    /// The song plays, not a pattern: only the loop's places are shown.
    pub is_song: bool,
}

impl Strip {
    /// The strip at the top of `stage`, under its line of text, round the `musician`.
    pub(super) fn new(stage: Rect, musician: Rect, has_pads: bool, s: Scale) -> Self {
        let place = |x: i32, w: i32| Rect::new(x, stage.y + TEXT_LINE * s, w * s, STRIP_H * s);
        let after = |rect: Rect, w: i32| place(rect.right() + GAP * s, w);
        let pads = place(stage.x + GAP * s, PADS_W);
        let list = after(pads, LIST_W);
        let binaural = after(list, BINAURAL_W);
        let pedals = after(binaural, PEDALS_W);
        let learn = place(stage.right() - (GAP + LEARN_W) * s, LEARN_W);
        let live = has_pads.then(|| {
            let places = after(pedals, PLACES_W);
            let plate_w = VARIATION_LABEL_W + VARIATION_W;
            let variation_plate = place(learn.x - (GAP + plate_w) * s, plate_w);
            let bubble_x = musician.x + (f64::from(musician.w) * BUBBLE_ACROSS) as i32;
            LiveStrip {
                places,
                evolve: after(places, EVOLVE_W),
                variation_plate,
                variation: place(variation_plate.x + VARIATION_LABEL_W * s, VARIATION_W),
                bubble: Rect::new(bubble_x, places.y, BUBBLE.0 * s, BUBBLE.1 * s),
            }
        });
        Self { pads, list, binaural, pedals, learn, live }
    }
}

/// Paint what of the strip is no control of the panel's.
pub(super) fn draw(canvas: &mut Canvas, layout: &StageLayout, state: LiveState) {
    let Some(live) = layout.strip.live else { return };
    let s = layout.scale;
    draw_places(canvas, state.played, live.places, s);
    if state.is_song {
        return;
    }
    draw_bubble(canvas, state.is_auto, live.bubble, s);
    let plate = live.variation_plate;
    // The slider writes its value in the scheme's own text colour.
    let (ground, text) = hardware::plate_colors();
    fill_rounded(canvas, plate, ground, 6 * s);
    canvas.text(plate.x + 6 * s, plate.text_top(s), VARIATION_LABEL, s, text);
}

/// What the musician says: PERFORM, its light lit while Perform mode plays by itself.
fn draw_bubble(canvas: &mut Canvas, is_auto: bool, r: Rect, s: Scale) {
    let unit = f64::from(s.px());
    let (ground, text) = hardware::plate_colors();
    let (x, bottom) = (f64::from(r.x), f64::from(r.bottom()));
    let tail =
        [(x + 6.0 * unit, bottom - 6.0 * unit), (x + 18.0 * unit, bottom - 2.0 * unit), (x, bottom + 7.0 * unit)];
    canvas.fill_polygon(&tail, 0.0, ground);
    fill_rounded(canvas, r, ground, 8 * s);
    let light = if is_auto { theme::LIVE } else { theme::mix(ground, text, 0.25) };
    let center = (x + 13.0 * unit, f64::from(r.y) + f64::from(r.h) / 2.0);
    canvas.fill_disc(center, 6.0 * unit, (theme::ink(), theme::ink()));
    canvas.fill_disc(center, 4.5 * unit, (light, light));
    canvas.text(r.x + 25 * s, r.text_top(s), PERFORM_LABEL, s, text);
}

/// The places of the loop, a disc each: those played, the one playing, those to come.
fn draw_places(canvas: &mut Canvas, played: Option<f64>, r: Rect, s: Scale) {
    fill_rounded(canvas, r, theme::ink(), 6 * s);
    let (ground, text) = hardware::plate_colors();
    fill_rounded(canvas, r.inset(s.px()), ground, 5 * s);
    let (playing, past) = match theme::look() {
        Look::Flat => (theme::LIVE, theme::control()),
        Look::Cartoon => (cartoon::RED, cartoon::VIOLET),
    };
    // Whole places: rounding down is meant.
    let at = played.map(|played| (played * PLACE_COUNT as f64) as usize);
    let each = f64::from(r.w - 8 * s) / PLACE_COUNT as f64;
    for i in 0..PLACE_COUNT {
        let color = match at {
            Some(at) if i == at => playing,
            Some(at) if i < at => past,
            _ => ground,
        };
        let x = f64::from(r.x + 4 * s) + each * (i as f64 + 0.5);
        let center = (x, f64::from(r.y) + f64::from(r.h) / 2.0);
        let radius = if at == Some(i) { each * 0.42 } else { each * 0.34 };
        canvas.fill_disc(center, radius, (text, text));
        canvas.fill_disc(center, radius - 1.5 * f64::from(s.px()), (color, color));
    }
}
