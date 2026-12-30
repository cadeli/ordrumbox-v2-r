//! Drawing the items of a panel.

use super::cartoon;
use super::shapes::{caption_room, choice_room, draw_arrow, draw_label_in, draw_mirrored, draw_wave};
use super::*;
use crate::canvas::Direction;
use crate::theme::Look;

/// Dots of a knob's arc per pixel of its radius, and the fewest.
const KNOB_DOTS_PER_RADIUS: f64 = 6.0;
const KNOB_MIN_DOTS: i32 = 24;
/// A knob's inner disc, as a fraction of its radius.
const KNOB_DISC: f64 = 0.62;

/// A disc of radius `r` centred on `(cx, cy)`, filled with `color`.
fn fill_circle(canvas: &mut Canvas, cx: i32, cy: i32, r: i32, color: Rgb) {
    for dy in -r..=r {
        let half = f64::from(r * r - dy * dy).sqrt() as i32;
        canvas.fill_rect(cx - half, cy + dy, 2 * half + 1, 1, color);
    }
}

/// `r` filled with `color`.
fn fill(canvas: &mut Canvas, r: Rect, color: Rgb) {
    canvas.fill_rect(r.x, r.y, r.w, r.h, color);
}

/// `r` in a frame of the line's colour, `t` thick, filled with `inside`.
fn framed(canvas: &mut Canvas, r: Rect, t: i32, inside: Rgb) {
    fill(canvas, r, theme::line());
    fill(canvas, r.inset(t), inside);
}

/// A knob: a 270° arc from bottom left, lit up to `fraction`, a disc and its pointer.
fn draw_knob(canvas: &mut Canvas, (cx, cy): (i32, i32), size: i32, fraction: f64, color: Rgb, scale: Scale) {
    if theme::look() == Look::Cartoon {
        cartoon::draw_knob(canvas, (f64::from(cx), f64::from(cy)), size, fraction, (color, color));
        return;
    }
    let r = f64::from(size) / 2.0;
    let dot = scale.px() * if size >= 20 * scale { 2 } else { 1 };
    let start = 135f64.to_radians();
    let sweep = 270f64.to_radians();
    // Enough dots that the arc shows no gap at any size (truncated: a count).
    let steps = (r * KNOB_DOTS_PER_RADIUS) as i32 + KNOB_MIN_DOTS;
    for i in 0..=steps {
        let f = f64::from(i) / f64::from(steps);
        let a = start + sweep * f;
        let x = cx + (a.cos() * (r - f64::from(dot))) as i32;
        let y = cy + (a.sin() * (r - f64::from(dot))) as i32;
        canvas.fill_rect(x - dot / 2, y - dot / 2, dot, dot, if f <= fraction { color } else { theme::line() });
    }
    let disc = (r * KNOB_DISC) as i32;
    fill_circle(canvas, cx, cy, disc, theme::panel_2());
    let a = start + sweep * fraction;
    for k in 0..=disc {
        let x = cx + (a.cos() * f64::from(k)) as i32;
        let y = cy + (a.sin() * f64::from(k)) as i32;
        canvas.fill_rect(x - scale.px() / 2, y - scale.px() / 2, scale.px(), scale.px(), theme::text());
    }
}

/// Draw `items`; `focus` gets an outline.
pub fn draw(canvas: &mut Canvas, items: &[Item], focus: Option<Id>, scale: Scale) {
    let t = scale.px();
    for item in items {
        let r = item.rect;
        draw_item(canvas, item, scale);
        if item.id.is_some() && item.id == focus {
            stroke(
                canvas,
                Rect::new(r.x - 2 * t, r.y - 2 * t, r.w + 4 * t, r.h + 4 * t),
                t,
                theme::on_ground(theme::FOCUS),
            );
        }
    }
}

/// One item, by what it is.
fn draw_item(canvas: &mut Canvas, item: &Item, scale: Scale) {
    if item.skin != Skin::Flat && super::hardware::draw_item(canvas, item, scale) {
        return;
    }
    let t = scale.px();
    let r = item.rect;
    match &item.kind {
        Kind::Highlight => canvas.fill_rect(r.x, r.y, r.w, r.h, theme::selected_row()),
        Kind::Panel => {
            canvas.fill_rect(r.x, r.y, r.w, r.h, theme::bg());
            canvas.fill_rect(r.x, r.y, 2 * t, r.h, theme::ACCENT);
        }
        Kind::Card | Kind::Cartridge { .. } => framed(canvas, r, t, theme::panel()),
        Kind::Drawn => {}
        Kind::Mark { color } if theme::look() == Look::Cartoon => cartoon::draw_plate(canvas, r, *color, scale),
        Kind::Mark { color } => canvas.fill_rect(r.x, r.y, r.w, r.h, *color),
        Kind::Swing { path, from, to } => lfo::draw_swing(canvas, r, *path, (*from, *to), scale),
        Kind::LfoTag => lfo::draw_lfo_tag(canvas, r, scale),
        Kind::Curve { points, playhead, lit } => lfo::draw_curve(canvas, r, points, *playhead, *lit, scale),
        Kind::Popup => super::draw_popup_frame(canvas, r, scale),
        Kind::Field { text, is_typed: true } => super::draw_field(canvas, r, text, true, scale),
        Kind::Field { text, is_typed: false } => {
            fill(canvas, r, theme::cell());
            let ground = Rect::new(r.x + 2 * scale, r.y + 2 * t, text_width(text, scale) + 4 * scale, r.h - 4 * t);
            fill(canvas, ground, theme::selected_row());
            canvas.text(r.x + 4 * scale, r.text_top(scale), text, scale, theme::text());
        }
        Kind::Text { text, color } => {
            // Drawn whole: a label is never cut, even past its rect.
            canvas.text(r.x, r.y, text, scale, *color);
        }
        Kind::Value { spec, value, label, text, lfo } => {
            draw_value_item(canvas, r, (spec, *value, *lfo), (label.as_deref(), text), scale);
        }
        Kind::Select { labels, selected, .. } => draw_select_item(canvas, r, labels, *selected, scale),
        Kind::TwoState { labels, selected, .. } => draw_two_state(canvas, r, labels, *selected, scale),
        Kind::Screen { labels, selected, lit, .. } => draw_screen(canvas, r, labels, *selected, *lit, scale),
        Kind::Spin { labels, selected, curve, .. } => draw_spin_item(canvas, r, (labels, *selected), curve, scale),
        Kind::Toggle { on } => draw_toggle(canvas, r, *on, scale),
        Kind::Led { on } => {
            let s = 6 * scale;
            let (x, y) = (r.x + (r.w - s) / 2, r.y + (r.h - s) / 2);
            canvas.fill_rect(x, y, s, s, if *on { ON } else { theme::line() });
        }
        Kind::Tab { .. }
        | Kind::MainTab { .. }
        | Kind::Nav { .. }
        | Kind::Button { .. }
        | Kind::Trigger { .. }
        | Kind::Transport { .. } => draw_button_item(canvas, r, &item.kind, scale),
        Kind::Disabled { label, .. } => {
            match theme::look() {
                Look::Flat => fill(canvas, r, theme::cell()),
                Look::Cartoon => cartoon::draw_plate(canvas, r, theme::cell(), scale),
            }
            draw_label_in(canvas, r, label, theme::disabled(), scale);
        }
        Kind::Envelope { points, overlay } => draw_envelope_item(canvas, r, points, overlay.as_ref(), scale),
    }
}

/// A switch that says ON or OFF, lit when it `is_on`.
fn draw_toggle(canvas: &mut Canvas, r: Rect, is_on: bool, scale: Scale) {
    let (text, ground, color) =
        if is_on { ("ON", ON, theme::on_accent(theme::panel())) } else { ("OFF", theme::cell(), theme::muted()) };
    canvas.fill_rect(r.x, r.y, r.w, r.h, ground);
    canvas.text(r.x + (r.w - text_width(text, scale)) / 2, r.text_top(scale), text, scale, color);
}

/// A two-state switch: its two halves, `selected` lit.
fn draw_two_state(canvas: &mut Canvas, r: Rect, labels: &[String; 2], selected: usize, scale: Scale) {
    for (i, (half, label)) in two_state_halves(r).into_iter().zip(labels).enumerate() {
        let (fill, color) =
            if i == selected { (ACTIVE, theme::on_accent(theme::panel())) } else { (theme::cell(), theme::muted()) };
        canvas.fill_rect(half.x, half.y, half.w, half.h, fill);
        draw_label_in(canvas, half, label, color, scale);
    }
}

/// A choice spin: its ▲ and ▼ (each where there is a choice that way) and its
/// screen, with the `selected` of its `labels`, or its `curve` when it has one.
fn draw_spin_item(canvas: &mut Canvas, r: Rect, (labels, selected): (&[String], usize), curve: &[f64], scale: Scale) {
    let room = StepperRoom { down: selected > 0, up: selected + 1 < labels.len() };
    let screen = draw_spin(canvas, r, room, scale);
    if curve.is_empty() {
        let label = labels.get(selected).map_or("", String::as_str);
        draw_label_in(canvas, screen, label, ON, scale);
    } else {
        draw_wave(canvas, screen, curve, scale.px(), ON);
    }
}

/// A button of the flat skin: a tab, a navigation or main tab, a button, a
/// Perform trigger, the transport.
fn draw_button_item(canvas: &mut Canvas, r: Rect, kind: &Kind, scale: Scale) {
    let t = scale.px();
    match kind {
        Kind::Tab { label, active } => {
            if *active {
                stroke(canvas, r, 2 * t, NAV_FRAME);
            }
            let color = if *active { theme::text() } else { theme::muted() };
            draw_label_in(canvas, r, label, color, scale);
        }
        Kind::MainTab { label, active } | Kind::Nav { label, active } => {
            canvas.fill_rect(r.x, r.y, r.w, r.h, if *active { theme::selected_row() } else { theme::cell() });
            if *active {
                stroke(canvas, r, 2 * t, NAV_FRAME);
            }
            draw_label_in(canvas, r, label, theme::text(), scale);
        }
        Kind::Button { label, on } => {
            canvas.fill_rect(r.x, r.y, r.w, r.h, if *on { ACTIVE } else { theme::cell() });
            let color = if *on { theme::on_accent(theme::panel()) } else { theme::text() };
            draw_label_in(canvas, r, label, color, scale);
        }
        Kind::Trigger { label, light, .. } => {
            let (fill, color) = match light {
                TriggerLight::Off => (theme::cell(), theme::text()),
                // Hollow: it waits, and sounds nothing yet.
                TriggerLight::Armed => (theme::cell(), theme::on_ground(theme::ARMED)),
                TriggerLight::Heard => (theme::LIVE, theme::on_accent(theme::panel())),
            };
            canvas.fill_rect(r.x, r.y, r.w, r.h, fill);
            if *light == TriggerLight::Armed {
                stroke(canvas, r, 2 * t, theme::ARMED);
            }
            draw_label_in(canvas, r, label, color, scale);
        }
        Kind::Transport { playing } => {
            canvas.fill_rect(r.x, r.y, r.w, r.h, if *playing { theme::LIVE } else { theme::cell() });
            let color = if *playing { theme::on_accent(theme::panel()) } else { theme::on_ground(theme::LIVE) };
            draw_label_in(canvas, r, transport_label(*playing), color, scale);
        }
        // The other kinds are no buttons: `draw_item` draws them.
        _ => {}
    }
}

/// A knob, slider, stepper or fader (by the style of `spec`) at `value`, in
/// the LFO's color when `lfo` drives it, with its `label` and `text`.
fn draw_value_item(
    canvas: &mut Canvas,
    r: Rect,
    (spec, value, lfo): (&Spec, f64, bool),
    (label, text): (Option<&str>, &str),
    scale: Scale,
) {
    let fraction = spec.fraction(value);
    let color = match theme::look() {
        _ if lfo => LFO,
        Look::Flat if spec.style == Style::Knob => theme::knob_arc(label.unwrap_or("")),
        Look::Flat => theme::control(),
        Look::Cartoon => theme::hue(label.unwrap_or("")),
    };
    match spec.style {
        Style::Knob => draw_knob_item(canvas, r, fraction, color, (label, text), scale),
        Style::Slider => draw_slider_item(canvas, r, fraction, color, (label, text), scale),
        Style::Stepper => {
            let room = StepperRoom { down: value > spec.min, up: value < spec.max };
            draw_stepper_item(canvas, r, room, label, text, scale);
        }
        Style::Fader => draw_fader_item(canvas, r, fraction, color, (label, text), scale),
    }
}

/// A drop-down list showing the label of option `selected`, and its mark.
fn draw_select_item(canvas: &mut Canvas, r: Rect, labels: &[String], selected: usize, scale: Scale) {
    canvas.fill_rect(r.x, r.y, r.w, r.h, theme::cell());
    let label = labels.get(selected).map_or("", String::as_str);
    let ty = r.text_top(scale);
    canvas.text(r.x + 4 * scale, ty, &fit(label, choice_room(r, scale), scale), scale, theme::text());
    canvas.text(r.right() - 10 * scale, ty, MENU_MARK, scale, theme::muted());
}

/// A one-line screen: dark glass in a frame, the label of `selected` lit or dimmed.
fn draw_screen(canvas: &mut Canvas, r: Rect, labels: &[String], selected: usize, lit: bool, scale: Scale) {
    let t = scale.px();
    framed(canvas, r, t, theme::screen());
    let label = labels.get(selected).map_or("", String::as_str);
    let color = if lit { ON } else { theme::muted() };
    let ty = r.text_top(scale);
    canvas.text(r.x + 3 * scale, ty, &fit(label, r.w - 6 * scale, scale), scale, color);
}

/// A knob with its value: under it in a tall item, beside it in a short one.
fn draw_knob_item(
    canvas: &mut Canvas,
    r: Rect,
    fraction: f64,
    color: Rgb,
    (label, text): (Option<&str>, &str),
    scale: Scale,
) {
    let size = knob_size(r, scale);
    if r.h < 40 * scale {
        draw_knob(canvas, (r.x + size / 2, r.y + r.h / 2), size, fraction, color, scale);
        let x = r.x + size + 6 * scale;
        canvas.text(x, r.text_top(scale), &fit(text, r.right() - x, scale), scale, theme::text());
        return;
    }
    let cx = r.x + r.w / 2;
    draw_knob(canvas, (cx, r.y + size / 2), size, fraction, color, scale);
    let mut y = r.y + size + 3 * scale;
    if let Some(label) = label {
        let label = fit(label, caption_room(r, scale), scale);
        canvas.text(cx - text_width(&label, scale) / 2, y, &label, scale, theme::muted());
        y += 10 * scale;
    }
    let text = fit(text, caption_room(r, scale), scale);
    canvas.text(cx - text_width(&text, scale) / 2, y, &text, scale, theme::text());
}

/// A slider: a thin line lit up to the value, a square handle, the value text.
fn draw_slider_item(
    canvas: &mut Canvas,
    r: Rect,
    fraction: f64,
    color: Rgb,
    (label, text): (Option<&str>, &str),
    scale: Scale,
) {
    let t = scale.px();
    let ty = r.text_top(scale);
    if let Some(label) = label {
        canvas.text(r.x, ty, &fit(label, label_width(scale) - 4 * scale, scale), scale, theme::muted());
    }
    let (left, width) = slider_bar(r, label.is_some(), !text.is_empty(), scale);
    if theme::look() == Look::Cartoon {
        cartoon::draw_slider(canvas, r, (left, width), fraction, color, scale);
    } else {
        // The bar, 2 * t high, centred on the handle as the hardware slider draws it.
        let bar_y = r.y + r.h / 2 - t;
        canvas.fill_rect(left, bar_y, width, 2 * t, theme::line());
        let filled = (fraction * f64::from(width)) as i32;
        canvas.fill_rect(left, bar_y, filled, 2 * t, color);
        let thumb = left + filled - 4 * scale;
        canvas.fill_rect(thumb, r.y + r.h / 2 - 4 * scale, 8 * scale, 8 * scale, theme::text());
    }
    let x = left + width + 6 * scale;
    canvas.text(x, ty, &fit(text, r.right() - x, scale), scale, theme::text());
}

/// A fader: a groove lit from the foot up to the value, a wide handle, the
/// value text under it (with none, its label).
fn draw_fader_item(
    canvas: &mut Canvas,
    r: Rect,
    fraction: f64,
    color: Rgb,
    (label, text): (Option<&str>, &str),
    scale: Scale,
) {
    let t = scale.px();
    let (top, height) = fader_bar(r, scale);
    let cx = r.x + r.w / 2;
    if theme::look() == Look::Cartoon {
        cartoon::draw_fader(canvas, (cx, r.w), (top, height), fraction, color, scale);
    } else {
        canvas.fill_rect(cx - t, top, 2 * t, height, theme::line());
        let filled = (fraction * f64::from(height)) as i32;
        canvas.fill_rect(cx - t, top + height - filled, 2 * t, filled, color);
        let (handle_w, handle_h) = ((r.w - 4 * scale).min(24 * scale), 8 * scale);
        canvas.fill_rect(cx - handle_w / 2, top + height - filled - handle_h / 2, handle_w, handle_h, theme::text());
    }
    let (text, text_color) = match label {
        Some(label) if text.is_empty() => (label, theme::muted()),
        _ => (text, theme::text()),
    };
    let text = fit(text, caption_room(r, scale), scale);
    canvas.text(cx - text_width(&text, scale) / 2, top + height + 8 * scale, &text, scale, text_color);
}

/// Which buttons of a stepper can still move its value: the minus, the plus.
#[derive(Debug, Clone, Copy)]
struct StepperRoom {
    down: bool,
    up: bool,
}

/// A stepper: minus and plus buttons around the value; a button is greyed
/// out at its end of the range.
fn draw_stepper_item(canvas: &mut Canvas, r: Rect, room: StepperRoom, label: Option<&str>, text: &str, scale: Scale) {
    let t = scale.px();
    let ty = r.text_top(scale);
    if let Some(label) = label {
        canvas.text(r.x, ty, &fit(label, label_width(scale) - 4 * scale, scale), scale, theme::muted());
    }
    let [down, field, up] = stepper_parts(r, label.is_some(), scale);
    for (button, glyph, live) in [(down, "-", room.down), (up, "+", room.up)] {
        fill(canvas, button.inset(t), theme::cell());
        let x = button.x + (button.w - text_width(glyph, scale)) / 2;
        canvas.text(x, ty, glyph, scale, if live { theme::text() } else { theme::muted() });
    }
    let text = fit(text, field.w, scale);
    canvas.text(field.x + (field.w - text_width(&text, scale)) / 2, ty, &text, scale, theme::text());
}

/// A spin's frame: its screen (dark glass), its ▲ over its ▼, a button
/// greyed out at its end of the range; the screen, to write on.
fn draw_spin(canvas: &mut Canvas, r: Rect, room: StepperRoom, scale: Scale) -> Rect {
    let t = scale.px();
    let [down, screen, up] = spin_parts(r, scale);
    framed(canvas, screen, t, theme::screen());
    for (button, direction, live) in [(up, Direction::Up, room.up), (down, Direction::Down, room.down)] {
        fill(canvas, button.inset(t), theme::cell());
        draw_arrow(canvas, button, direction, if live { theme::text() } else { theme::muted() }, scale);
    }
    screen.inset(2 * t)
}

/// A sample's waveform, mirrored around the middle, and how it plays drawn over it.
fn draw_envelope_item(canvas: &mut Canvas, r: Rect, points: &[f64], overlay: Option<&Overlay>, scale: Scale) {
    canvas.fill_rect(r.x, r.y, r.w, r.h, theme::cell());
    draw_mirrored(
        canvas,
        r,
        points,
        (theme::mix(theme::cell(), ENVELOPE, 0.4), theme::on_ground(ENVELOPE)),
        scale.px(),
    );
    if let Some(overlay) = overlay {
        overlay.draw(canvas, (r.x, r.y, r.w, r.h), scale);
    }
}
