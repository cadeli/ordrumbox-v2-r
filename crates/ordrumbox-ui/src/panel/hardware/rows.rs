//! The hardware look of the controls that sit in a row (the track editor's):
//! sliders, steppers, two-state buttons, tabs, one-line screens and a
//! sample's waveform, in the parts of the knobs' and the buttons' look.

use super::*;

/// A slider's cap: its width and its height at most (at scale 1).
const SLIDER_CAP_W: i32 = 7;
const SLIDER_CAP_H: i32 = 11;

/// A slider: its label in the label column, a dark slot lit up to `fraction`
/// (in the LFO's colour when `lfo` moves it), a light cap there, its value.
pub(super) fn draw_slider(
    canvas: &mut Canvas,
    r: Rect,
    (fraction, lfo): (f64, bool),
    (label, text): (Option<&str>, &str),
    s: Scale,
) {
    let (t, cards) = (s.px(), Cards::current());
    let ty = r.y + (r.h - 8 * s) / 2;
    if let Some(label) = label {
        canvas.text(r.x, ty, &fit(label, label_width(s) - 4 * s, s), s, cards.label);
    }
    let (left, width) = slider_bar(r, label.is_some(), !text.is_empty(), s);
    let slot_h = 4 * s;
    let mid = r.y + r.h / 2;
    canvas.fill_rounded_gradient(left, mid - slot_h / 2, width, slot_h, (cards.slot, cards.slot), slot_h / 2);
    // The value's place along the slot: truncating to a pixel is meant.
    let filled = (fraction * f64::from(width)) as i32;
    let lit = if lfo { theme::CHANCE } else { cards.slot_lit };
    canvas.fill_rect(left, mid - t, filled, 2 * t, lit);
    let (cap_w, cap_h) = (SLIDER_CAP_W * s, (SLIDER_CAP_H * s).min(r.h));
    let cap = Rect::new(left + filled - cap_w / 2, mid - cap_h / 2, cap_w, cap_h);
    canvas.fill_rounded_gradient(cap.x, cap.y, cap.w, cap.h, (BUTTON_EDGE, BUTTON_EDGE), 2 * s);
    canvas.fill_rounded_gradient(cap.x + t, cap.y + t, cap.w - 2 * t, cap.h - 2 * t, CAP, t);
    canvas.fill_rect(cap.x + cap.w / 2, cap.y + 2 * t, t, cap.h - 4 * t, CAP_LINE);
    let x = left + width + 6 * s;
    canvas.text(x, ty, &fit(text, r.x + r.w - x, s), s, cards.label);
}

/// A stepper: its label, then − and + buttons around its value on a screen;
/// a button is dimmed at its end of the range (`room`: down, up).
pub(super) fn draw_stepper(
    canvas: &mut Canvas,
    r: Rect,
    (down_room, up_room): (bool, bool),
    (label, text): (Option<&str>, &str),
    s: Scale,
) {
    let cards = Cards::current();
    if let Some(label) = label {
        let ty = r.y + (r.h - 8 * s) / 2;
        canvas.text(r.x, ty, &fit(label, label_width(s) - 4 * s, s), s, cards.label);
    }
    let [down, field, up] = stepper_parts(r, label.is_some(), s);
    for (button, glyph, live) in [(down, "-", down_room), (up, "+", up_room)] {
        let text = if live { BUTTON_TEXT } else { cards.label_dim };
        draw_key(canvas, button, glyph, (BUTTON, text), s);
    }
    let screen = Rect::new(field.x + s.px(), field.y, field.w - 2 * s.px(), field.h);
    draw_screen(canvas, screen, s);
    let text = fit(text, screen.w - 4 * s, s);
    canvas.text(
        screen.x + (screen.w - text_width(&text, s)) / 2,
        screen.y + (screen.h - 8 * s) / 2,
        &text,
        s,
        LCD_TEXT,
    );
}

/// A two-state button: its two options side by side as buttons, the
/// selected one lit (yellow).
pub(super) fn draw_two_state(canvas: &mut Canvas, r: Rect, labels: &[String; 2], selected: usize, s: Scale) {
    for (i, (half, label)) in two_state_halves(r).into_iter().zip(labels).enumerate() {
        draw_button(canvas, half, label, i == selected, s);
    }
}

/// A one-line screen showing option `selected` of `labels`, lit or dimmed.
pub(super) fn draw_line_screen(
    canvas: &mut Canvas,
    r: Rect,
    (labels, selected): (&[String], usize),
    lit: bool,
    s: Scale,
) {
    draw_screen(canvas, r, s);
    let label = labels.get(selected).map_or("", String::as_str);
    let ty = r.y + (r.h - 8 * s) / 2;
    canvas.text(r.x + 4 * s, ty, &fit(label, r.w - 8 * s, s), s, if lit { LCD_TEXT } else { LCD_DIM });
}

/// A sample's waveform on a screen, mirrored around its middle and scaled
/// to its own peak, how it plays drawn over it.
pub(super) fn draw_waveform(canvas: &mut Canvas, r: Rect, points: &[f64], overlay: Option<&Overlay>, s: Scale) {
    draw_screen(canvas, r, s);
    let t = s.px();
    let inside = Rect::new(r.x + 2 * t, r.y + 2 * t, r.w - 4 * t, r.h - 4 * t);
    let peak = points.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let gain = if peak > 0.0 { 1.0 / peak } else { 0.0 };
    let mid = inside.y + inside.h / 2;
    canvas.fill_rect(inside.x, mid, inside.w, t, LCD_GRID);
    for direction in [Direction::Up, Direction::Down] {
        canvas.draw_profile((inside.x, mid, inside.w), inside.h / 2, (points, gain), direction, LCD_TEXT);
    }
    if let Some(overlay) = overlay {
        overlay.draw(canvas, (inside.x, inside.y, inside.w, inside.h), s);
    }
}
