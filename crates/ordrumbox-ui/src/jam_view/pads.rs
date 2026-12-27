//! Painting the pads: each in its colour with its icon, its name and its
//! key, pressed in while its move is heard, framed while it waits.

use ordrumbox_core::{Stutter, Trigger};

use super::{JamLayout, JamView, PAD_COLUMNS, PADS, icons};
use crate::canvas::{Canvas, small_char_width, text_width};
use crate::font;
use crate::panel::{Rect, TriggerLight, fill_rounded, hardware};
use crate::scale::Scale;
use crate::theme::{self, Look, Rgb, WHITE, cartoon};
use crate::view::STUTTER_LABEL;

/// How a pad is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadState {
    pub light: TriggerLight,
    /// What is left of its move, from 1 to 0, while it is heard.
    pub left: f64,
    /// Perform mode plays it by itself.
    pub is_automatic: bool,
}

/// How thick a pad is under its face, and its corners (at scale 1).
const DEPTH: i32 = 5;
const RADIUS: i32 = 8;
/// The line round a pad (at scale 1).
const EDGE: i32 = 2;
/// The bar of the time left, over the pad's foot (at scale 1).
const LEFT_BAR: i32 = 4;
/// How much of its colour a pad greyed out keeps.
const GREYED: f64 = 0.25;
/// The keys of the pads and of the stutters, as they are written on them.
const PAD_KEYS: [&str; PADS.len()] = ["1", "2", "3", "4", "5", "6", "7", "Q", "W", "E", "R", "T", "Y"];
const STUTTER_KEYS: [&str; Stutter::ALL.len()] = ["U", "I", "O", "P"];
/// The word on a pad that Perform mode plays by itself, and on one that waits.
const AUTOMATIC: &str = "DJ";
const WAITS: &str = "next beat";

/// The colour of a trigger's pad: a colour per kind of move.
const fn color_of(trigger: Trigger) -> Rgb {
    match trigger {
        Trigger::Fill | Trigger::Swap | Trigger::Shuffle => cartoon::YELLOW,
        Trigger::Drop => cartoon::RED,
        Trigger::Sweep => cartoon::BLUE,
        Trigger::Echo | Trigger::Repeat | Trigger::Reverse => cartoon::ORANGE,
        Trigger::Half | Trigger::Double => cartoon::PINK,
        Trigger::Octave => cartoon::GREEN,
        Trigger::Percs => cartoon::VIOLET,
        Trigger::Gate => cartoon::CYAN,
    }
}

const STUTTER_COLORS: [Rgb; Stutter::ALL.len()] = [cartoon::RED, cartoon::YELLOW, cartoon::CYAN, cartoon::ORANGE];

/// How far a pad's face goes towards its colour in the flat look, and its edge.
const FLAT_FACE: f64 = 0.14;
const FLAT_EDGE: f64 = 0.6;

/// The colours of a pad as it is now.
#[derive(Debug, Clone, Copy)]
struct Paint {
    edge: Rgb,
    face: Rgb,
    icon: Rgb,
    text: Rgb,
}

impl Paint {
    /// A pad of `color`: full of it and its icon in ink, white while it is
    /// heard; in the flat look dark and its icon in the colour, which fills it
    /// while it is heard.
    fn new(color: Rgb, light: TriggerLight) -> Self {
        let ink = theme::ink();
        match (theme::look(), light) {
            (Look::Flat, TriggerLight::Heard) => Self { edge: color, face: color, icon: ink, text: ink },
            (Look::Flat, _) => {
                let tinted = |share| theme::mix(theme::panel(), color, share);
                Self { edge: tinted(FLAT_EDGE), face: tinted(FLAT_FACE), icon: color, text: theme::text() }
            }
            // Yellow does not read on white.
            (Look::Cartoon, TriggerLight::Heard) if color == cartoon::YELLOW => {
                Self { edge: color, face: WHITE, icon: ink, text: ink }
            }
            (Look::Cartoon, TriggerLight::Heard) => Self { edge: color, face: WHITE, icon: color, text: ink },
            (Look::Cartoon, _) => Self { edge: ink, face: color, icon: ink, text: ink },
        }
    }
}

/// Paint every pad as `view` says: the triggers', then the stutters'.
pub fn draw(canvas: &mut Canvas, layout: &JamLayout, view: &JamView) {
    let s = layout.scale;
    let shade = |color: Rgb| if view.is_greyed { theme::mix(theme::muted(), color, GREYED) } else { color };
    for (i, (&trigger, &rect)) in PADS.iter().zip(&layout.pads).enumerate() {
        let state = view.triggers[i];
        let paint = Paint::new(shade(color_of(trigger)), state.light);
        let face = draw_block(canvas, rect, paint, state.light, s);
        draw_face(canvas, face, trigger, paint, s);
        draw_key(canvas, face, PAD_KEYS[i], s);
        draw_state(canvas, face, state, paint, s);
    }
    let label = layout.stutter_label;
    let x = label.x + (label.w - text_width(STUTTER_LABEL, s)) / 2;
    canvas.text(x, label.y, STUTTER_LABEL, s, theme::text());
    for (i, (stutter, &rect)) in Stutter::ALL.iter().zip(&layout.stutters).enumerate() {
        let light = view.stutters[i].light;
        let paint = Paint::new(shade(STUTTER_COLORS[i]), light);
        let face = draw_block(canvas, rect, paint, light, s);
        let text = stutter.label();
        canvas.text(face.x + (face.w - text_width(text, s)) / 2, face.text_top(s), text, s, paint.text);
        canvas.small_text(face.x + 6 * s, face.y + 5 * s, STUTTER_KEYS[i], s, paint.text);
    }
}

/// A pad over `r`, lower while it is heard, framed while it waits (in white,
/// or as the live bar marks it in the flat look); its face.
fn draw_block(canvas: &mut Canvas, r: Rect, paint: Paint, light: TriggerLight, s: Scale) -> Rect {
    let (edge, depth, radius) = (EDGE * s, DEPTH * s, RADIUS * s);
    let is_heard = light == TriggerLight::Heard;
    let down = if is_heard { depth - 2 * s } else { 0 };
    let block = Rect::new(r.x, r.y + down, r.w, r.h - down);
    let face = Rect::new(r.x, r.y + down, r.w, r.h - depth);
    fill_rounded(canvas, block, theme::ink(), radius);
    if is_heard {
        fill_rounded(canvas, face.inset(edge / 2), paint.edge, radius - edge / 2);
        fill_rounded(canvas, face.inset(2 * edge), paint.face, radius - 2 * edge);
    } else {
        fill_rounded(canvas, face.inset(edge / 2), paint.edge, radius - edge / 2);
        fill_rounded(canvas, face.inset(edge), paint.face, radius - edge);
    }
    if light == TriggerLight::Armed {
        let frame = match theme::look() {
            Look::Flat => theme::ARMED,
            Look::Cartoon => WHITE,
        };
        fill_rounded(canvas, face.inset(2 * edge), frame, radius - 2 * edge);
        fill_rounded(canvas, face.inset(3 * edge), paint.face, radius - 3 * edge);
    }
    face
}

/// The icon of `trigger` on `face`, and its name under it.
fn draw_face(canvas: &mut Canvas, face: Rect, trigger: Trigger, paint: Paint, s: Scale) {
    let label = trigger.label();
    let large = name_scale(face, label, s);
    let text_y = face.bottom() - font::SIZE * large - 18 * s;
    let (top, bottom) = (face.y + 14 * s, text_y - 6 * s);
    let size = f64::from((bottom - top).min(face.w - 24 * s)) / 2.0;
    let center = (f64::from(face.x) + f64::from(face.w) / 2.0, f64::from(top + bottom) / 2.0);
    if size > 0.0 {
        icons::draw(canvas, trigger, center, size, paint.icon);
    }
    canvas.text(face.x + (face.w - text_width(label, large)) / 2, text_y, label, large, paint.text);
}

/// The scale of `label` on `face`: half as large again as the bar's texts, where it fits.
fn name_scale(face: Rect, label: &str, s: Scale) -> Scale {
    let large = Scale::from_quarters(s.quarters() * 3 / 2);
    if text_width(label, large) <= face.w - 8 * s { large } else { s }
}

/// The key of a pad, on a cap at its top left.
fn draw_key(canvas: &mut Canvas, face: Rect, key: &str, s: Scale) {
    let cap = Rect::new(face.x + 5 * s, face.y + 5 * s, 14 * s, 13 * s);
    fill_rounded(canvas, cap, theme::ink(), 6 * s);
    let (ground, text) = hardware::plate_colors();
    fill_rounded(canvas, cap.inset(s.px()), ground, 5 * s);
    canvas.text(cap.x + (cap.w - text_width(key, s)) / 2, cap.text_top(s), key, s, text);
}

/// What `state` adds to a pad: who plays it, the time left, that it waits.
fn draw_state(canvas: &mut Canvas, face: Rect, state: PadState, paint: Paint, s: Scale) {
    let small_width = |text: &str| text.chars().count() as i32 * small_char_width(s);
    if state.is_automatic {
        let w = small_width(AUTOMATIC) + 8 * s;
        let tag = Rect::new(face.right() - w - 5 * s, face.y + 5 * s, w, 13 * s);
        fill_rounded(canvas, tag, theme::ink(), 5 * s);
        canvas.small_text(tag.x + 4 * s, tag.text_top(s), AUTOMATIC, s, WHITE);
    }
    match state.light {
        TriggerLight::Heard => {
            let track = Rect::new(face.x + 14 * s, face.bottom() - 13 * s, face.w - 28 * s, LEFT_BAR * s);
            fill_rounded(canvas, track, theme::mix(paint.face, theme::ink(), 0.2), 2 * s);
            // Whole pixels: rounding down is meant.
            let left = (f64::from(track.w) * state.left.clamp(0.0, 1.0)) as i32;
            let color = match theme::look() {
                Look::Flat => paint.text,
                Look::Cartoon => cartoon::RED,
            };
            fill_rounded(canvas, Rect::new(track.x, track.y, left, track.h), color, 2 * s);
        }
        TriggerLight::Armed => {
            let x = face.x + (face.w - small_width(WAITS)) / 2;
            canvas.small_text(x, face.bottom() - 15 * s, WAITS, s, paint.text);
        }
        TriggerLight::Off => {}
    }
}

const _: () = assert!(PADS.len() < 2 * PAD_COLUMNS, "a place is left for the stutters");
