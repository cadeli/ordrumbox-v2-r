//! The hardware look of the synth editor, the mixer, the track editor and
//! the note editor, drawn flat: cards in the colour scheme's panel colour,
//! framed by a hairline and titled over a line, on a strip a step darker than
//! the window (the "metal", the name of its first, brushed look); knobs as a
//! ring lit up to their value, faders and sliders as a thin rail with a flat
//! cap, round LEDs, buttons of one colour (yellow when on) and screens in the
//! scheme's plot colour. Every colour comes from the scheme ([`Cards`]) or
//! from the accents of `theme.rs`: no gradient, no glint, nothing is an image.

use super::cartoon;
use super::shapes::{choice_room, draw_arrow, draw_label_in, draw_label_under, draw_wave};
use super::*;
use crate::canvas::Direction;
use crate::control::Style;
use crate::theme::{Look, WHITE};

mod rows;

/// What a screen shows, in every scheme: its text, a dimmed text, its grid.
pub(crate) const LCD_TEXT: Rgb = 0x00E4_E7F2;
pub(crate) const LCD_DIM: Rgb = 0x0078_7E96;
pub(crate) const LCD_GRID: Rgb = 0x0022_2638;
/// Text on a button that is on, yellow ([`theme::VALUE`]).
const BUTTON_ON_TEXT: Rgb = 0x001E_1E10;
/// The transport's button, a dark green while stopped, and its text.
const PLAY: Rgb = 0x0024_5A2A;
const PLAY_TEXT: Rgb = 0x00F2_FFEE;
/// Text on the transport's lit green ([`theme::LIVE`]), and on a trigger heard.
const PLAY_ON_TEXT: Rgb = 0x000C_2A08;
/// The segments of a knob's ring.
const RING_SEGMENTS: i32 = 48;
/// A card's corner radius, and a button's (at scale 1).
const CARD_RADIUS: i32 = 3;
const KEY_RADIUS: i32 = 2;
/// A card's and a screen's in the cartoon look, and how much ink the frame of a coloured card takes.
const CARTOON_CARD_RADIUS: i32 = 8;
const COLORED_EDGE: f64 = 0.18;
const CARTOON_SCREEN_RADIUS: i32 = 4;
/// The height, per scale unit, under which a knob or a fader keeps the flat look of a row.
const HARDWARE_MIN_HEIGHT: i32 = 40;
/// How much of a switched-off strip the card's off colour covers, out of 255.
const OFF_SHADE_ALPHA: u8 = 170;
/// A card's title line: how far it stops from the card's sides (at scale 1).
const HEAD_LINE_INSET: i32 = 6;
/// A card's title band (at scale 1).
pub(crate) const CARD_HEAD: i32 = 14;
/// The space between a card's title band and its controls (at scale 1).
pub(crate) const CARD_HEAD_GAP: i32 = 4;
/// The space inside a card around its controls (at scale 1).
pub(crate) const CARD_PAD: i32 = 6;

/// The width of a card's column for a control `min_w` wide at least (at
/// scale 1) and its `label`: the control's, or the label's when wider.
#[must_use]
pub(crate) fn column_width(min_w: i32, label: &str, s: Scale) -> i32 {
    (min_w * s).max(text_width(label, s) + 4 * s)
}

/// The top of the title of a card whose top is `card_top`: its text centred
/// in the title band.
#[must_use]
pub(crate) fn card_title_y(card_top: i32, s: Scale) -> i32 {
    card_top + (CARD_HEAD - crate::font::SIZE) * s / 2 + s.px()
}

/// Where the controls of a card whose top is `card_top` start: under its
/// title band and the gap after it.
#[must_use]
pub(crate) fn card_content_top(card_top: i32, s: Scale) -> i32 {
    card_top + (CARD_HEAD + CARD_HEAD_GAP) * s
}
/// Where a knob's travel starts, and how far it turns, in degrees.
const KNOB_START: f64 = 135.0;
const KNOB_SWEEP: f64 = 270.0;

/// The colours of the hardware look, from a colour scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cards {
    /// The strip under the cards, and its top line.
    metal: Rgb,
    metal_edge: Rgb,
    /// A card, a card switched off, and its frame (also the line under its title).
    body: Rgb,
    body_off: Rgb,
    edge: Rgb,
    /// Text on a card, and a label or a greyed-out text.
    label: Rgb,
    label_dim: Rgb,
    /// A button, and an active view, mode or tab button.
    key: Rgb,
    nav_on: Rgb,
    /// A knob's ring, a fader's or a slider's rail, and their lit part.
    rail: Rgb,
    lit: Rgb,
    /// A knob greyed out, and a LED that is off.
    knob_off: Rgb,
    led_off: Rgb,
    /// A screen's ground.
    screen: Rgb,
}

impl Cards {
    /// The cards of `scheme`: flat ones, or the cartoon's, whose strip is the
    /// view's own ground and whose frame is faint.
    #[must_use]
    pub(crate) fn from_scheme(scheme: &theme::Scheme) -> Self {
        let flat = Self::flat(scheme);
        match scheme.look {
            Look::Flat => flat,
            Look::Cartoon => Self {
                metal: scheme.bg,
                metal_edge: scheme.bg,
                body_off: theme::CARD_OFF,
                edge: scheme.cell_beat,
                led_off: WHITE,
                ..flat
            },
        }
    }

    fn flat(scheme: &theme::Scheme) -> Self {
        let key = theme::mix(scheme.panel_2, scheme.line, 0.45);
        Self {
            metal: theme::mix(scheme.bg, theme::BLACK, 0.3),
            metal_edge: theme::mix(scheme.line, scheme.bg, 0.5),
            body: scheme.panel,
            body_off: theme::mix(scheme.panel, scheme.bg, 0.6),
            edge: theme::mix(scheme.line, scheme.panel, 0.45),
            label: scheme.text,
            label_dim: scheme.muted,
            key,
            nav_on: scheme.highlight,
            rail: theme::mix(scheme.line, scheme.panel, 0.2),
            lit: scheme.control(),
            knob_off: theme::mix(key, scheme.bg, 0.4),
            led_off: scheme.line,
            screen: scheme.screen,
        }
    }

    /// The cards of the scheme in use, on the ground of the view drawn.
    fn current() -> Self {
        let cards = Self::from_scheme(theme::scheme());
        match theme::look() {
            Look::Flat => cards,
            Look::Cartoon => Self { metal: theme::bg(), metal_edge: theme::bg(), ..cards },
        }
    }
}

/// A card's corner radius in the look in use (at scale 1).
fn card_radius() -> i32 {
    match theme::look() {
        Look::Flat => CARD_RADIUS,
        Look::Cartoon => CARTOON_CARD_RADIUS,
    }
}

/// A screen's corner radius in the look in use (at scale 1).
fn screen_radius() -> i32 {
    match theme::look() {
        Look::Flat => KEY_RADIUS,
        Look::Cartoon => CARTOON_SCREEN_RADIUS,
    }
}

/// How far the ground of a label over a screen goes towards white, in the flat look.
const PLATE_LIGHT: f64 = 0.12;

/// Paint the metal over `r`: the window's ground a step darker, a line on top.
pub(crate) fn draw_metal(canvas: &mut Canvas, r: Rect) {
    let cards = Cards::current();
    canvas.fill_rect(r.x, r.y, r.w, r.h, cards.metal);
    canvas.fill_rect(r.x, r.y, r.w, 1, cards.metal_edge);
}

/// Paint a card over `r`: its frame and body (darker when `bypassed`) and,
/// `head_h` under its top, the line under its title.
pub(crate) fn draw_card(canvas: &mut Canvas, r: Rect, head_h: Option<i32>, bypassed: bool, s: Scale) {
    let cards = Cards::current();
    let body = if bypassed { cards.body_off } else { cards.body };
    paint_card(canvas, r, head_h, (body, cards.edge), s);
}

/// Paint a card over `r` as [`draw_card`] does, but in `color` in the
/// cartoon look.
pub(crate) fn draw_colored_card(
    canvas: &mut Canvas,
    r: Rect,
    color: Rgb,
    head_h: Option<i32>,
    bypassed: bool,
    s: Scale,
) {
    if theme::look() == Look::Flat || bypassed {
        draw_card(canvas, r, head_h, bypassed, s);
    } else {
        paint_card(canvas, r, head_h, (color, theme::mix(color, theme::ink(), COLORED_EDGE)), s);
    }
}

/// A card over `r` in `body`, its frame and the line `head_h` under its top in `edge`.
fn paint_card(canvas: &mut Canvas, r: Rect, head_h: Option<i32>, (body, edge): (Rgb, Rgb), s: Scale) {
    let (t, radius) = (s.px(), card_radius() * s);
    fill_framed(canvas, (r, edge, radius), t, (body, radius - t));
    if let Some(h) = head_h {
        let inset_x = HEAD_LINE_INSET * s;
        canvas.fill_rect(r.x + inset_x, r.y + t + h, r.w - 2 * inset_x, t, edge);
    }
}

/// Shade `r`, a strip of a card that is switched off.
pub(crate) fn shade_strip(canvas: &mut Canvas, r: Rect) {
    canvas.shade_rect(r.x, r.y, r.w, r.h, Cards::current().body_off, OFF_SHADE_ALPHA);
}

/// The ground of the screens.
pub(crate) fn screen_color() -> Rgb {
    Cards::current().screen
}

/// The ground of a small label over a screen (a player's name, the surface's
/// values), and the text on it: the screen's a step lighter, or white in the cartoon look.
pub(crate) fn plate_colors() -> (Rgb, Rgb) {
    match theme::look() {
        Look::Flat => (theme::mix(screen_color(), WHITE, PLATE_LIGHT), LCD_TEXT),
        Look::Cartoon => (WHITE, theme::ink()),
    }
}

/// Paint a screen's ground over `r`.
pub(crate) fn draw_screen(canvas: &mut Canvas, r: Rect, s: Scale) {
    fill_rounded(canvas, r, screen_color(), screen_radius() * s);
}

/// The part of screen `r` its picture fills, inside its frame: what is drawn
/// there and what the pointer reads there.
pub(crate) const fn screen_inside(r: Rect, s: Scale) -> Rect {
    r.inset(2 * s.px())
}

/// Draw `item` in its hardware skin; false for a kind the skin leaves to
/// the flat look.
pub(super) fn draw_item(canvas: &mut Canvas, item: &Item, s: Scale) -> bool {
    if theme::look() == Look::Cartoon && cartoon::frame::draw_item(canvas, item, s) {
        return true;
    }
    let (r, cards) = (item.rect, Cards::current());
    match &item.kind {
        Kind::Panel if item.skin == Skin::Metal => draw_metal(canvas, r),
        Kind::Text { text, .. } => {
            // Drawn whole: a label is never cut, even past its rect.
            canvas.text(r.x, r.y, text, s, cards.label_dim);
        }
        Kind::Card if item.skin == Skin::Card => draw_card(canvas, r, Some(CARD_HEAD * s), false, s),
        Kind::Cartridge { on } => draw_card(canvas, r, None, !on, s),
        Kind::Value { spec, value, label, text, lfo } => {
            let (fraction, label) = (spec.fraction(*value), label.as_deref());
            match spec.style {
                // A row knob or fader keeps the flat look.
                Style::Knob | Style::Fader if r.h < HARDWARE_MIN_HEIGHT * s => return false,
                Style::Knob => draw_knob(canvas, r, (fraction, *lfo), (label, text), s),
                Style::Fader => draw_fader(canvas, r, (fraction, *lfo), label, s),
                Style::Slider => rows::draw_slider(canvas, r, (fraction, *lfo), (label, text), s),
                Style::Stepper => {
                    rows::draw_stepper(canvas, r, (*value > spec.min, *value < spec.max), (label, text), s);
                }
            }
        }
        Kind::Disabled { label, style } if r.h >= HARDWARE_MIN_HEIGHT * s => match style {
            Style::Fader => draw_fader_off(canvas, r, label, s),
            _ => draw_knob_off(canvas, r, label, s),
        },
        Kind::Spin { labels, selected, curve, .. } => draw_spin(canvas, r, (labels, *selected), curve, s),
        Kind::TwoState { labels, selected, .. } => rows::draw_two_state(canvas, r, labels, *selected, s),
        Kind::Screen { labels, selected, lit, .. } => rows::draw_line_screen(canvas, r, (labels, *selected), *lit, s),
        Kind::Envelope { points, overlay } => rows::draw_waveform(canvas, r, points, overlay.as_ref(), s),
        Kind::Tab { label, active } | Kind::MainTab { label, active } | Kind::Nav { label, active } => {
            draw_nav(canvas, r, label, *active, s);
        }
        Kind::Toggle { on } => draw_button(canvas, r, if *on { "ON" } else { "OFF" }, *on, s),
        Kind::Button { label, on } => draw_button(canvas, r, label, *on, s),
        Kind::Trigger { label, color, light } => draw_trigger(canvas, r, (label, *color), *light, s),
        Kind::Transport { playing } => {
            let colors = if *playing { (theme::LIVE, PLAY_ON_TEXT) } else { play_colors() };
            draw_key(canvas, r, transport_label(*playing), colors, s);
        }
        Kind::Led { on } => draw_led(canvas, r, *on, s),
        Kind::Select { labels, selected, .. } => {
            draw_select(canvas, r, labels.get(*selected).map_or("", String::as_str), s);
        }
        _ => return false,
    }
    true
}

/// A Perform trigger in `r`, its `label` in the track's `color` in the cartoon look.
fn draw_trigger(canvas: &mut Canvas, r: Rect, (label, color): (&str, Rgb), light: TriggerLight, s: Scale) {
    if theme::look() == Look::Cartoon {
        cartoon::draw_trigger(canvas, r, (label, color), light, s);
        return;
    }
    let cards = Cards::current();
    let colors = match light {
        TriggerLight::Off => (cards.key, cards.label),
        // Hollow, in the armed colour: it waits, and sounds nothing yet.
        TriggerLight::Armed => (cards.key, theme::ARMED),
        // The transport's green: the move is heard, as PLAY plays.
        TriggerLight::Heard => (theme::LIVE, PLAY_ON_TEXT),
    };
    draw_key(canvas, r, label, colors, s);
    if light == TriggerLight::Armed {
        stroke(canvas, r, 2 * s.px(), theme::ARMED);
    }
}

/// A list's choice, `label`, on a screen in `r`, with the mark of a list.
fn draw_select(canvas: &mut Canvas, r: Rect, label: &str, s: Scale) {
    if theme::look() == Look::Cartoon {
        cartoon::draw_select(canvas, r, label, s);
        return;
    }
    draw_screen(canvas, r, s);
    let ty = r.text_top(s);
    canvas.text(r.x + 4 * s, ty, &fit(label, choice_room(r, s), s), s, LCD_TEXT);
    canvas.text(r.right() - 10 * s, ty, MENU_MARK, s, LCD_DIM);
}

/// The point at `fraction` of a knob's travel, `radius` from `(cx, cy)`.
fn knob_point((cx, cy): (f64, f64), radius: f64, fraction: f64) -> (i32, i32) {
    let a = (KNOB_START + KNOB_SWEEP * fraction).to_radians();
    // Pixels: rounding to the nearest is meant.
    ((cx + a.cos() * radius).round() as i32, (cy + a.sin() * radius).round() as i32)
}

/// A knob's ring lit up to `fraction` in `lit`, round a flat body with its pointer.
fn draw_dial(canvas: &mut Canvas, centre: (f64, f64), size: i32, fraction: f64, lit: Rgb, s: Scale) {
    let cards = Cards::current();
    let ring = f64::from(size) / 2.0 - f64::from(2 * s);
    for i in 0..RING_SEGMENTS {
        let (from, to) = (f64::from(i) / f64::from(RING_SEGMENTS), f64::from(i + 1) / f64::from(RING_SEGMENTS));
        let color = if to <= fraction { lit } else { cards.rail };
        canvas.line(knob_point(centre, ring, from), knob_point(centre, ring, to), 2 * s.px(), color);
    }
    let body = ring - f64::from(4 * s);
    canvas.fill_disc(centre, body, (cards.key, cards.key));
    let (a, b) = (knob_point(centre, body * 0.25, fraction), knob_point(centre, body * 0.9, fraction));
    canvas.line(a, b, 2 * s.px(), cards.label);
}

/// A knob at the top of `r`, its label under it, then its value `text` when
/// it has one (the kit editor's knobs do, the synth editor's say it in their
/// tooltip): a ring lit up to `fraction` (in the LFO's colour when `lfo`
/// moves it) around a flat body with its pointer.
fn draw_knob(
    canvas: &mut Canvas,
    r: Rect,
    (fraction, lfo): (f64, bool),
    (label, text): (Option<&str>, &str),
    s: Scale,
) {
    let (size, cards) = (knob_size(r, s), Cards::current());
    let centre = knob_centre(r, size);
    match theme::look() {
        Look::Flat => {
            let lit = if lfo { theme::CHANCE } else { theme::knob_arc(label.unwrap_or("")) };
            draw_dial(canvas, centre, size, fraction, lit, s);
        }
        Look::Cartoon => {
            let cap = theme::knob_arc(label.unwrap_or(""));
            cartoon::draw_knob(canvas, centre, size, fraction, (cap, if lfo { theme::CHANCE } else { cap }));
        }
    }
    let mut y = r.y + size + 3 * s;
    if let Some(label) = label {
        draw_label_under(canvas, r, y, label, cards.label_dim, s);
        y += 10 * s;
    }
    if !text.is_empty() {
        draw_label_under(canvas, r, y, text, cards.label, s);
    }
}

/// The centre of the knob of `size` pixels at the top of `r`.
fn knob_centre(r: Rect, size: i32) -> (f64, f64) {
    (r.exact_center().0, f64::from(r.y) + f64::from(size) / 2.0)
}

/// A knob greyed out: its body without a ring or a pointer, its label dimmed.
fn draw_knob_off(canvas: &mut Canvas, r: Rect, label: &str, s: Scale) {
    let (size, cards) = (knob_size(r, s), Cards::current());
    let centre = knob_centre(r, size);
    let body = f64::from(size) / 2.0 - f64::from(6 * s);
    canvas.fill_disc(centre, body, (cards.knob_off, cards.knob_off));
    draw_label_under(canvas, r, r.y + size + 3 * s, label, cards.label_dim, s);
}

/// The rail of a fader in `r` (`top`, `height`), centred, in `color`.
fn draw_fader_rail(canvas: &mut Canvas, r: Rect, (top, height): (i32, i32), color: Rgb, s: Scale) {
    let t = s.px();
    canvas.fill_rect(r.x + r.w / 2 - t, top, 2 * t, height, color);
}

/// A fader greyed out: its rail, dim and without a cap, its label dim under it.
fn draw_fader_off(canvas: &mut Canvas, r: Rect, label: &str, s: Scale) {
    let ((top, height), cards) = (fader_bar(r, s), Cards::current());
    match theme::look() {
        Look::Flat => draw_fader_rail(canvas, r, (top, height), cards.knob_off, s),
        Look::Cartoon => cartoon::draw_fader_off(canvas, r.x + r.w / 2, (top, height), cards.knob_off, s),
    }
    draw_label_under(canvas, r, top + height + 8 * s, label, cards.label_dim, s);
}

/// A fader: a rail, lit under its cap, the cap at `fraction`, its label under it.
fn draw_fader(canvas: &mut Canvas, r: Rect, (fraction, lfo): (f64, bool), label: Option<&str>, s: Scale) {
    let ((top, height), cards) = (fader_bar(r, s), Cards::current());
    if theme::look() == Look::Cartoon {
        let lit = if lfo { theme::CHANCE } else { theme::hue(label.unwrap_or("")) };
        cartoon::draw_fader(canvas, (r.x + r.w / 2, r.w), (top, height), fraction, lit, s);
        if let Some(label) = label {
            draw_label_under(canvas, r, top + height + 8 * s, label, cards.label_dim, s);
        }
        return;
    }
    draw_fader_rail(canvas, r, (top, height), cards.rail, s);
    // The value's place on the rail: truncating to a pixel is meant.
    let filled = (fraction * f64::from(height)) as i32;
    let lit = if lfo { theme::CHANCE } else { cards.lit };
    draw_fader_rail(canvas, r, (top + height - filled, filled), lit, s);
    let (cap_w, cap_h) = ((r.w - 4 * s).min(14 * s), 4 * s);
    let cap_y = top + height - filled - cap_h / 2;
    canvas.fill_rect(r.x + r.w / 2 - cap_w / 2, cap_y, cap_w, cap_h, cards.label);
    if let Some(label) = label {
        draw_label_under(canvas, r, top + height + 8 * s, label, cards.label_dim, s);
    }
}

/// A spin: its screen (option `selected` of `labels`, or the wave of
/// `curve`), its ▲ over its ▼, each dimmed at its end of the list.
fn draw_spin(canvas: &mut Canvas, r: Rect, (labels, selected): (&[String], usize), curve: &[f64], s: Scale) {
    let (t, cards) = (s.px(), Cards::current());
    let [down, screen, up] = spin_parts(r, s);
    draw_screen(canvas, screen, s);
    let inside = screen.inset(2 * t);
    if curve.is_empty() {
        let label = labels.get(selected).map_or("", String::as_str);
        draw_label_under(canvas, inside, inside.y + (inside.h - crate::font::SIZE * s) / 2, label, LCD_TEXT, s);
    } else {
        draw_wave(canvas, inside, curve, t, LCD_TEXT);
    }
    let live = [(up, Direction::Up, selected + 1 < labels.len()), (down, Direction::Down, selected > 0)];
    for (button, direction, live) in live {
        let b = Rect::new(button.x + t, button.y + t, button.w - t, button.h - 2 * t);
        fill_rounded(canvas, b, cards.key, t);
        draw_arrow(canvas, b, direction, if live { cards.label } else { cards.label_dim }, s);
    }
}

/// A button (or a switch) with `label`: plain, yellow when `on`.
fn draw_button(canvas: &mut Canvas, r: Rect, label: &str, on: bool, s: Scale) {
    let cards = Cards::current();
    let colors = if on { (theme::VALUE, BUTTON_ON_TEXT) } else { (cards.key, cards.label) };
    draw_key(canvas, r, label, colors, s);
}

/// A view, mode or tab button with `label`: its label dimmed, or, when
/// `active`, on the highlight colour and underlined in the accent.
fn draw_nav(canvas: &mut Canvas, r: Rect, label: &str, active: bool, s: Scale) {
    let cards = Cards::current();
    let colors = if active { (cards.nav_on, cards.label) } else { (cards.key, cards.label_dim) };
    draw_key(canvas, r, label, colors, s);
    if active {
        let (t, inset_x) = (s.px(), 3 * s);
        canvas.fill_rect(r.x + inset_x, r.bottom() - 2 * t, r.w - 2 * inset_x, 2 * t, theme::on_ground(theme::ACCENT));
    }
}

/// A button's body in `fill`, `label` on it in `text`.
fn draw_key(canvas: &mut Canvas, r: Rect, label: &str, (fill, text): (Rgb, Rgb), s: Scale) {
    match theme::look() {
        Look::Flat => fill_rounded(canvas, r, fill, KEY_RADIUS * s),
        Look::Cartoon => cartoon::draw_key(canvas, r, fill, s),
    }
    draw_label_in(canvas, r, label, text, s);
}

/// The transport's button while stopped, and its text.
fn play_colors() -> (Rgb, Rgb) {
    match theme::look() {
        Look::Flat => (PLAY, PLAY_TEXT),
        Look::Cartoon => (theme::GREEN, theme::ink()),
    }
}

/// A round LED in the middle of `r`: green when `on`.
fn draw_led(canvas: &mut Canvas, r: Rect, on: bool, s: Scale) {
    let radius = f64::from(r.w.min(r.h).min(8 * s)) / 2.0;
    let centre = r.exact_center();
    let color = if on { theme::LIVE } else { Cards::current().led_off };
    let inside = match theme::look() {
        Look::Flat => radius,
        Look::Cartoon => {
            canvas.fill_disc(centre, radius, (theme::ink(), theme::ink()));
            radius - f64::from(s.px())
        }
    };
    canvas.fill_disc(centre, inside, (color, color));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cards_take_the_schemes_colours_and_their_labels_read_on_them() {
        let all: Vec<Cards> = theme::SCHEMES.iter().map(Cards::from_scheme).collect();
        for (scheme, cards) in theme::SCHEMES.iter().zip(&all) {
            for ground in [cards.body, cards.key, cards.nav_on, cards.metal] {
                assert!(theme::contrast(cards.label, ground) >= 4.5, "{}: text on {ground:06X}", scheme.name);
            }
            assert!(theme::contrast(cards.label_dim, cards.body) >= 3.0, "{}: labels", scheme.name);
            assert!(theme::contrast(cards.key, cards.body) >= 1.25, "{}: a button on its card", scheme.name);
            assert!(theme::contrast(LCD_TEXT, cards.screen) >= 7.0, "{}: a screen", scheme.name);
        }
        assert!(all.windows(2).all(|pair| pair[0].body != pair[1].body), "one look per scheme");
    }
}
