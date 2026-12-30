//! The kit editor in the cartoon look: each sample a card of its colour with
//! its instrument's character, the selected one's portrait under its
//! measurements, and its waveform in rounded bars.

use super::{KIT_ROW, KitLayout, KitView};
use crate::canvas::Canvas;
use crate::character::{Character, Mood, outline_width};
use crate::panel::fill_rounded;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, Rgb, TrackColor};

/// The corner radius of a sample's card (at scale 1).
const CARD_RADIUS: i32 = 4;
/// A bar of the waveform and the gap after it (at scale 1).
const BAR: i32 = 4;
const BAR_GAP: i32 = 2;
/// The level from which a sample's character opens its eyes, and what its
/// portrait jumps, as a share of its size.
const HEARD: f32 = 0.05;
const JUMP: f64 = 0.12;
/// The smallest and the largest portrait (at scale 1).
const MIN_PORTRAIT: i32 = 24;
const MAX_PORTRAIT: i32 = 84;

/// The colours of the first track that plays sample `i`, as in every view.
fn track_colors(kit: &KitView, i: usize) -> Option<TrackColor> {
    kit.users.get(i)?.first().map(|name| TrackColor::of(name))
}

/// The colour of sample `i`: that of the track that plays it, else a neutral one.
fn color_of(kit: &KitView, i: usize) -> Rgb {
    track_colors(kit, i).map_or_else(theme::line, TrackColor::color)
}

/// The colour of its character on its row.
fn face_of(kit: &KitView, i: usize) -> Rgb {
    track_colors(kit, i).map_or(theme::WHITE, |colors| colors.face(colors.color()))
}

/// The mood of sample `i`: awake while a track plays it.
fn mood(kit: &KitView, i: usize) -> Mood {
    if kit.levels.get(i).is_some_and(|&level| level > HEARD) { Mood::Playing } else { Mood::Idle }
}

/// The card of sample `i` of the table, its row's top at `y`: ringed when
/// selected, its character after its number.
pub(super) fn draw_row(canvas: &mut Canvas, kit: &KitView, layout: &KitLayout, (i, y): (usize, i32)) {
    let (s, t) = (layout.scale, layout.scale.px());
    let right = layout.text_right(kit.samples.len());
    let card = Rect::new(layout.left - 3 * s, y, right - layout.left + 5 * s, layout.row - t);
    let (radius, color) = (CARD_RADIUS * s, color_of(kit, i));
    let body = if i == kit.selected { card.inset(t) } else { card };
    fill_rounded(canvas, card, theme::ink(), radius);
    fill_rounded(canvas, body, color, radius);
    let half = f64::from(card.h) / 2.0 - f64::from(t);
    let center = (f64::from(layout.name_x) - f64::from(KIT_ROW * s) / 2.0 - f64::from(2 * t), card.exact_center().1);
    let character = Character::of(kit.instruments.get(i).copied().unwrap_or_default());
    character.draw_face(canvas, center, half - outline_width(half), face_of(kit, i), mood(kit, i));
}

/// The selected sample's character, as large as the room under its
/// measurements: it jumps when the sample is heard.
pub(super) fn draw_portrait(canvas: &mut Canvas, kit: &KitView, layout: &KitLayout) {
    let Some(&instrument) = kit.instruments.get(kit.selected) else { return };
    let (s, screen) = (layout.scale, layout.facts_screen());
    let (top, foot) = (screen.bottom() + 6 * s, layout.band_bottom - 6 * s);
    let side = (foot - top).min(screen.w).min(MAX_PORTRAIT * s);
    if side < MIN_PORTRAIT * s {
        return;
    }
    let mood = mood(kit, kit.selected);
    let half = f64::from(side) / (2.0 + 2.0 * JUMP);
    let jump = if mood == Mood::Playing { half * 2.0 * JUMP } else { 0.0 };
    let middle = f64::from(top) + f64::from(foot - top + side) / 2.0 - half - jump;
    let center = (screen.exact_center().0, middle);
    Character::of(instrument).draw_face(canvas, center, half - outline_width(half), color_of(kit, kit.selected), mood);
}

/// The waveform of the selected sample in `r`: a rounded bar per few pixels,
/// in the sample's colour, as high as the loudest slice under it.
pub(super) fn draw_waveform(canvas: &mut Canvas, kit: &KitView, r: Rect, s: Scale) {
    let (step, color, count) = ((BAR + BAR_GAP) * s, color_of(kit, kit.selected), kit.envelope.len());
    let slice = |x: i32| usize::try_from(i64::from(x) * count as i64 / i64::from(r.w.max(1))).unwrap_or(0).min(count);
    for x in (0..r.w - BAR * s).step_by(usize::try_from(step).unwrap_or(1).max(1)) {
        let (from, to) = (slice(x), slice(x + step));
        let peak = kit.envelope[from..to.max(from + 1).min(count)].iter().fold(0.0, |peak: f64, v| peak.max(v.abs()));
        let height = ((peak.min(1.0) * f64::from(r.h)).round() as i32).max(s.px());
        let radius = BAR * s / 2;
        canvas.fill_rounded_gradient(r.x + x, r.bottom() - height, BAR * s, height, (color, color), radius);
    }
}
