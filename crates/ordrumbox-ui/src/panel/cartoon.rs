//! The cartoon look of the controls (`theme::Look::Cartoon`), of the size and
//! in the place of the flat ones: thick outlines, knobs with a coloured cap
//! in a white ring, a record for a slider's cap, the DJ's beanie for a
//! fader's, buttons that stand on a shadow.

pub(super) mod frame;
mod icons;

use super::shapes::draw_label_in;
use super::{Rect, TriggerLight};
use crate::canvas::{Canvas, Rgb, fit};
use crate::scale::Scale;
use crate::theme::{self, BLACK, WHITE};

/// The records that slide, and their label.
const RECORD: Rgb = 0x001E_9BFF;
/// The DJ's beanie.
const BEANIE: Rgb = 0x00B2_1FC4;
/// Where a knob's travel starts, and how far it turns, in degrees.
const KNOB_START: f64 = 135.0;
const KNOB_SWEEP: f64 = 270.0;
/// How far a knob's outline goes past the ends of its ring, in degrees.
const KNOB_OUTLINE: f64 = 7.0;
/// Half the thickness of a rail inside its outline (at scale 1).
const RAIL: i32 = 2;
/// A slider's record: its radius at most (at scale 1).
const RECORD_RADIUS: i32 = 5;
/// A fader's beanie: its size without the pompom (at scale 1).
const BEANIE_W: i32 = 14;
const BEANIE_H: i32 = 9;
/// A button's corner radius, and the height from which it has a shadow (at scale 1).
const KEY_RADIUS: i32 = 5;
const SHADOW_MIN_HEIGHT: i32 = 15;

/// The corner radius of what is drawn over the window (at scale 1).
const BUBBLE_RADIUS: i32 = 10;

/// A colour a step lighter, for what shines on it.
fn shine(color: Rgb) -> Rgb {
    theme::mix(color, WHITE, 0.55)
}

/// `r` filled in `color`, its corners rounded by `radius`.
fn fill_rounded(canvas: &mut Canvas, r: Rect, color: Rgb, radius: i32) {
    canvas.fill_rounded_gradient(r.x, r.y, r.w, r.h, (color, color), radius);
}

/// A knob `size` pixels across: a white ring filled in `lit` up to `fraction`,
/// round a cap in `cap` with its pointer.
pub(super) fn draw_knob(canvas: &mut Canvas, centre: (f64, f64), size: i32, fraction: f64, (cap, lit): (Rgb, Rgb)) {
    let (radius, ink) = (f64::from(size) / 2.0, theme::ink());
    let outline = (KNOB_START - KNOB_OUTLINE, KNOB_SWEEP + 2.0 * KNOB_OUTLINE);
    canvas.fill_arc(centre, (radius * 0.6, radius), outline, ink);
    let ring = (radius * 0.72, radius * 0.92);
    canvas.fill_arc(centre, ring, (KNOB_START, KNOB_SWEEP), WHITE);
    canvas.fill_arc(centre, ring, (KNOB_START, KNOB_SWEEP * fraction), lit);
    canvas.fill_disc(centre, radius * 0.64, (ink, ink));
    canvas.fill_disc(centre, radius * 0.52, (cap, cap));
    let at = |degrees: f64, distance: f64| {
        let a = degrees.to_radians();
        (centre.0 + a.cos() * radius * distance, centre.1 + a.sin() * radius * distance)
    };
    canvas.fill_capsule(at(215.0, 0.34), at(240.0, 0.34), radius * 0.07, shine(cap));
    let turned = KNOB_START + KNOB_SWEEP * fraction;
    canvas.fill_capsule(at(turned, 0.12), at(turned, 0.5), radius * 0.15, ink);
    canvas.fill_capsule(at(turned, 0.12), at(turned, 0.48), radius * 0.08, WHITE);
}

/// A rail from `from` to `to`, outlined, lit in `lit` from `from` to `value`.
fn draw_rail(canvas: &mut Canvas, (from, value, to): ((f64, f64), (f64, f64), (f64, f64)), lit: Rgb, s: Scale) {
    let radius = f64::from(RAIL * s);
    canvas.fill_capsule(from, to, radius + f64::from(s.px()), theme::ink());
    canvas.fill_capsule(from, to, radius, WHITE);
    canvas.fill_capsule(from, value, radius, lit);
}

/// A slider in `r` along the bar at `left`, `width` long: a rail lit in `lit`
/// up to `fraction`, a record there.
pub(super) fn draw_slider(canvas: &mut Canvas, r: Rect, (left, width): (i32, i32), fraction: f64, lit: Rgb, s: Scale) {
    let mid = f64::from(r.y) + f64::from(r.h) / 2.0;
    let x = |fraction: f64| f64::from(left) + fraction * f64::from(width);
    draw_rail(canvas, ((x(0.0), mid), (x(fraction), mid), (x(1.0), mid)), lit, s);
    let (centre, radius) = ((x(fraction), mid), f64::from((RECORD_RADIUS * s).min(r.h / 2)));
    let groove = theme::mix(RECORD, BLACK, 0.3);
    for (share, color) in [(1.0, theme::ink()), (0.8, RECORD), (0.58, groove), (0.46, RECORD), (0.28, WHITE)] {
        canvas.fill_disc(centre, radius * share, (color, color));
    }
}

/// The rail of a fader greyed out, its middle at `cx`.
pub(super) fn draw_fader_off(canvas: &mut Canvas, cx: i32, (top, height): (i32, i32), color: Rgb, s: Scale) {
    let ends = [top, top + height].map(|y| (f64::from(cx), f64::from(y)));
    canvas.fill_capsule(ends[0], ends[1], f64::from(RAIL * s), color);
}

/// A fader `w` wide at most, its middle at `cx`: a rail lit in `lit` from its
/// foot up to `fraction`, the beanie there.
pub(super) fn draw_fader(
    canvas: &mut Canvas,
    (cx, w): (i32, i32),
    (top, height): (i32, i32),
    fraction: f64,
    lit: Rgb,
    s: Scale,
) {
    let at = |fraction: f64| (f64::from(cx), f64::from(top + height) - fraction * f64::from(height));
    draw_rail(canvas, (at(0.0), at(fraction), at(1.0)), lit, s);
    let (t, ink) = (s.px(), theme::ink());
    let (w, h) = ((BEANIE_W * s).min(w), BEANIE_H * s);
    // The value's place on the rail: truncating to a pixel is meant.
    let hat = Rect::new(cx - w / 2, at(fraction).1 as i32 - h / 2, w, h);
    let pompom = (f64::from(hat.x) + f64::from(hat.w) / 2.0, f64::from(hat.y));
    canvas.fill_disc(pompom, f64::from(3 * s), (ink, ink));
    canvas.fill_disc(pompom, f64::from(3 * s - t), (BEANIE, BEANIE));
    let dome = Rect::new(hat.x + s.px(), hat.y, hat.w - 2 * s.px(), hat.h);
    fill_rounded(canvas, dome, ink, dome.w / 2);
    fill_rounded(canvas, dome.inset(t), BEANIE, dome.w / 2 - t);
    let band = Rect::new(hat.x, hat.bottom() - 5 * s, hat.w, 5 * s);
    fill_rounded(canvas, band, ink, 2 * s);
    fill_rounded(canvas, band.inset(t), WHITE, 2 * s - t);
}

/// A button's body in `fill`: outlined, a shadow under it when it is high
/// enough for its label to stay clear of it.
pub(super) fn draw_key(canvas: &mut Canvas, r: Rect, fill: Rgb, s: Scale) {
    let (t, radius) = (s.px(), (KEY_RADIUS * s).min(r.h / 3));
    let shadow = if r.h >= SHADOW_MIN_HEIGHT * s { 2 * t } else { 0 };
    fill_rounded(canvas, r, theme::ink(), radius);
    fill_rounded(canvas, Rect::new(r.x + t, r.y + t, r.w - 2 * t, r.h - 2 * t - shadow), fill, radius - t);
}

/// A Perform trigger with `label`: in its own colour, framed in orange while
/// it waits, green framed in white once heard.
pub(super) fn draw_trigger(canvas: &mut Canvas, r: Rect, label: &str, light: TriggerLight, s: Scale) {
    let (fill, frame) = match light {
        TriggerLight::Off => (theme::hue(label), None),
        TriggerLight::Armed => (theme::ink(), Some(theme::ARMED)),
        TriggerLight::Heard => (theme::LIVE, Some(WHITE)),
    };
    match frame {
        None => draw_key(canvas, r, fill, s),
        Some(frame) => {
            let radius = (KEY_RADIUS * s).min(r.h / 3);
            fill_rounded(canvas, r, frame, radius);
            fill_rounded(canvas, r.inset(2 * s.px()), fill, radius - s.px());
        }
    }
    draw_label_in(canvas, r, label, if light == TriggerLight::Armed { theme::ARMED } else { theme::ink() }, s);
}

/// A list closed on its choice `label`: a pale pill with its triangle.
pub(super) fn draw_select(canvas: &mut Canvas, r: Rect, label: &str, s: Scale) {
    let radius = (r.h / 2).min(8 * s);
    fill_rounded(canvas, r, theme::ink(), radius);
    fill_rounded(canvas, r.inset(s.px()), theme::cell(), radius - s.px());
    canvas.text(r.x + 5 * s, r.text_top(s), &fit(label, r.w - 18 * s, s), s, theme::ink());
    let (x, y) = (f64::from(r.right() - 8 * s), r.exact_center().1);
    let half = f64::from(3 * s);
    let triangle = [(x - half, y - half * 0.6), (x + half, y - half * 0.6), (x, y + half * 0.8)];
    canvas.fill_polygon(&triangle, half * 0.25, theme::ink());
}

/// A bubble over the window in `r`: white, outlined in ink.
pub fn draw_bubble(canvas: &mut Canvas, r: Rect, s: Scale) {
    draw_frame(canvas, r, BUBBLE_RADIUS * s, s);
}

/// An open list in `r`: a bubble whose corners stay clear of its rows.
pub(super) fn draw_list(canvas: &mut Canvas, r: Rect, s: Scale) {
    draw_frame(canvas, r.inset(-2 * s.px()), 3 * s, s);
}

/// A white frame outlined in ink, its corners rounded by `radius`.
fn draw_frame(canvas: &mut Canvas, r: Rect, radius: i32, s: Scale) {
    let t = 2 * s.px();
    fill_rounded(canvas, r, theme::ink(), radius);
    fill_rounded(canvas, r.inset(t), theme::panel(), radius - t);
}

/// What the DJ says, in `r`: a bubble whose tail, `tail` pixels high, points
/// to him, down to its left.
pub fn draw_speech(canvas: &mut Canvas, r: Rect, tail: i32, s: Scale) {
    draw_bubble(canvas, r, s);
    let (t, x, foot) = (f64::from(2 * s.px()), f64::from(r.x + 2 * BUBBLE_RADIUS * s), f64::from(r.bottom()));
    let (width, tail) = (f64::from(14 * s), f64::from(tail));
    canvas.fill_polygon(&[(x, foot - t), (x + width, foot - t), (x - width / 2.0, foot + tail)], 0.0, theme::ink());
    // Its inside, open to the bubble's.
    let inside =
        [(x + t, foot - t), (x + width - 2.0 * t, foot - t), (x - width / 2.0 + 2.0 * t, foot + tail - 1.5 * t)];
    canvas.fill_polygon(&inside, 0.0, theme::panel());
}

/// A plate without an outline over `r`: a badge's chip, a button greyed out.
pub(super) fn draw_plate(canvas: &mut Canvas, r: Rect, color: Rgb, s: Scale) {
    fill_rounded(canvas, r, color, (KEY_RADIUS * s).min(r.h.min(r.w) / 2));
}
