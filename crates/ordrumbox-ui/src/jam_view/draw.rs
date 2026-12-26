//! Painting JAM: the scene with its musician and the tracks' characters, the
//! places of the loop; the pads and the surface have files of their own.

use ordrumbox_core::Stutter;
use ordrumbox_engine::Surface;

use super::{CHARACTERS_TOP, JamLayout, PADS, PLACE_COUNT, PadState, Performer, pads, surface};
use crate::canvas::{Canvas, fit_small, small_char_width};
use crate::character::{Character, Mood};
use crate::image::ScaledCache;
use crate::panel::{Rect, fill_rounded, hardware};
use crate::theme::{self, Rgb, WHITE, cartoon};
use crate::track_list::mood;

/// What JAM shows.
#[derive(Debug)]
pub struct JamView<'a> {
    /// Each track: its name, whether it is not to be heard, and its level.
    pub names: &'a [&'a str],
    pub silent: &'a [bool],
    pub levels: &'a [f32],
    pub performer: Performer,
    /// The musician's pose, while something plays.
    pub pose: Option<usize>,
    /// Perform mode plays by itself.
    pub is_auto: bool,
    /// How far the loop has played, from 0 to 1, while it plays.
    pub played: Option<f64>,
    /// The tick that plays, for what falls while a move is heard.
    pub tick: u64,
    pub is_confetti: bool,
    pub triggers: [PadState; PADS.len()],
    pub stutters: [PadState; Stutter::ALL.len()],
    pub surface: Surface,
    pub is_surface_held: bool,
    pub images: &'a ScaledCache,
}

/// The beams of light: how far from the middle each is, in parts of the
/// scene's width, how wide at the top and at the foot, and its colour.
const BEAMS: [(f64, f64, f64, Rgb); 3] =
    [(-0.34, 0.02, 0.13, cartoon::YELLOW), (0.0, 0.03, 0.2, cartoon::PINK), (0.34, 0.02, 0.13, cartoon::CYAN)];
const BEAM_OPACITY: u8 = 60;
/// The steps of the floor, from the back: where each starts, in parts of the
/// scene's height, and how far it goes towards white.
const FLOOR: [(f64, f64); 3] = [(0.52, 0.1), (0.68, 0.35), (0.84, 0.6)];
/// How much further down a step is at the sides, in parts of the scene's height.
const FLOOR_BOW: f64 = 0.2;
/// How high a character jumps at full level, in its radius.
const JUMP: f64 = 0.45;
/// How much of its colour a silent character keeps.
const SILENT: f64 = 0.35;
const CONFETTI_COUNT: u64 = 60;
/// The ticks a piece of confetti takes to fall.
const FALL_TICKS: u64 = 2 * ordrumbox_core::steps::TICK as u64;

/// Paint JAM, under the controls of its strip.
pub fn draw(canvas: &mut Canvas, view: &JamView, layout: &JamLayout) {
    let s = layout.scale;
    hardware::draw_screen(canvas, layout.scene, s);
    let inside = layout.scene.inset(2 * s);
    draw_floor(canvas, inside);
    draw_beams(canvas, inside);
    if view.is_confetti {
        draw_confetti(canvas, inside, view.tick, s.px());
    }
    draw_rails(canvas, layout);
    draw_performer(canvas, view, layout);
    for t in 0..layout.characters.len() {
        draw_character(canvas, view, layout, t);
    }
    draw_bubble(canvas, view.is_auto, layout);
    draw_places(canvas, view.played, layout);
    let plate = layout.strip.variation_plate;
    fill_rounded(canvas, plate, WHITE, 6 * s);
    canvas.text(plate.x + 6 * s, plate.text_top(s), "VAR", s, theme::ink());
    pads::draw(canvas, layout, &view.triggers, &view.stutters);
    surface::draw(canvas, &layout.surface, view.surface, view.is_surface_held, s);
}

/// The floor, in steps that go down from the middle to the sides.
fn draw_floor(canvas: &mut Canvas, scene: Rect) {
    let (h, half) = (f64::from(scene.h), f64::from(scene.w) / 2.0);
    for (from, white) in FLOOR {
        let color = theme::mix(cartoon::VIOLET, WHITE, white);
        for column in 0..scene.w {
            let pan = (f64::from(column) + 0.5 - half) / half;
            let edge = f64::from(scene.y) + h * (from + FLOOR_BOW * pan * pan);
            let top = edge.ceil() as i32;
            let x = scene.x + column;
            canvas.fill_rect(x, top, 1, (scene.bottom() - top).max(0), color);
            // The edge smoothed: the part of its pixel under it.
            if (scene.y..scene.bottom()).contains(&(top - 1)) {
                canvas.shade_rect(x, top - 1, 1, 1, color, ((f64::from(top) - edge) * 255.0) as u8);
            }
        }
    }
}

fn draw_beams(canvas: &mut Canvas, scene: Rect) {
    let (w, h) = (f64::from(scene.w), f64::from(scene.h));
    let middle = f64::from(scene.x) + w / 2.0;
    for (across, top, foot, color) in BEAMS {
        for row in 0..scene.h {
            let half = w * (top + (foot - top) * f64::from(row) / h) / 2.0;
            let left = (middle + w * across - half) as i32;
            canvas.shade_rect(left, scene.y + row, (2.0 * half) as i32, 1, color, BEAM_OPACITY);
        }
    }
}

/// Pieces of paper that fall as the ticks go by, each at a place of its own.
fn draw_confetti(canvas: &mut Canvas, scene: Rect, tick: u64, unit: i32) {
    let (width, height) = ((scene.w - 4 * unit).max(1) as u64, (scene.h - 6 * unit).max(1) as u64);
    for i in 0..CONFETTI_COUNT {
        // Two primes scatter them, the same at every frame.
        let (across, start) = (i * 7919 % width, i * 104_729 % FALL_TICKS);
        let down = (tick + start) % FALL_TICKS * height / FALL_TICKS;
        let color = cartoon::HUES[i as usize % cartoon::HUES.len()];
        // Inside the scene: both are under its sizes, which are `i32`s.
        canvas.fill_rect(scene.x + across as i32, scene.y + down as i32, 4 * unit, 5 * unit, color);
    }
}

/// The rail each character climbs, from silence to full volume.
fn draw_rails(canvas: &mut Canvas, layout: &JamLayout) {
    let s = layout.scale;
    let top = layout.scene.y + CHARACTERS_TOP * s;
    for place in &layout.characters {
        let (x, radius) = (place.x + place.w / 2, place.w / 2);
        // White beside dark: seen on the night and on the floor.
        canvas.shade_rect(x - s.px(), top + radius, s.px(), layout.climb, WHITE, 110);
        canvas.shade_rect(x, top + radius, s.px(), layout.climb, theme::ink(), 110);
        for (y, w) in [(top + radius, 12), (top + radius + layout.climb, 12)] {
            canvas.shade_rect(x - w * s / 2, y - s.px(), w * s, s.px(), WHITE, 110);
            canvas.shade_rect(x - w * s / 2, y, w * s, s.px(), theme::ink(), 110);
        }
    }
}

fn draw_performer(canvas: &mut Canvas, view: &JamView, layout: &JamLayout) {
    let place = layout.performer;
    let image = view.images.image(&view.performer.image(view.pose), place.h);
    canvas.draw_scaled(place.x, place.y, &image, u8::MAX);
}

/// The character of track `t` with its name: it jumps as it sounds, and sleeps when it is silent.
fn draw_character(canvas: &mut Canvas, view: &JamView, layout: &JamLayout, t: usize) {
    let (Some(&place), Some(&name)) = (layout.characters.get(t), view.names.get(t)) else { return };
    let s = layout.scale;
    let is_silent = view.silent.get(t).copied().unwrap_or(false);
    let level = view.levels.get(t).copied().unwrap_or(0.0).clamp(0.0, 1.0);
    let radius = f64::from(place.w) / 2.0;
    let (x, y) = (f64::from(place.x) + radius, f64::from(place.y) + radius);
    let foot = y + radius;
    canvas.shade_rect(place.x + place.w / 5, foot as i32 - s.px(), place.w * 3 / 5, 3 * s.px(), theme::ink(), 70);
    let mood = mood(is_silent, level);
    let jump = if mood == Mood::Asleep { 0.0 } else { f64::from(level) * JUMP * radius };
    let color = if is_silent { theme::mix(theme::muted(), theme::track(t), SILENT) } else { theme::track(t) };
    Character::of(name).draw_face(canvas, (x, y - jump), radius * 0.9, color, mood);
    if mood == Mood::Asleep {
        let top = place.y - 2 * s;
        canvas.text(place.right() - 6 * s, top, "z", s, WHITE);
        canvas.small_text(place.right() + 2 * s, top - 7 * s, "z", s, WHITE);
    }
    let name = fit_small(name, place.w + 8 * s, s);
    let w = name.chars().count() as i32 * small_char_width(s);
    let plate = Rect::new(x as i32 - w / 2 - 3 * s, foot as i32 + 2 * s, w + 6 * s, 10 * s);
    fill_rounded(canvas, plate, theme::ink(), 4 * s);
    canvas.small_text(plate.x + 3 * s, plate.text_top(s), &name, s, WHITE);
}

/// What the musician says: AUTO, its light lit while Perform mode plays by itself.
fn draw_bubble(canvas: &mut Canvas, is_auto: bool, layout: &JamLayout) {
    let (r, s) = (layout.bubble, layout.scale);
    let unit = f64::from(s.px());
    let (x, bottom) = (f64::from(r.x), f64::from(r.bottom()));
    let tail =
        [(x + 6.0 * unit, bottom - 6.0 * unit), (x + 18.0 * unit, bottom - 2.0 * unit), (x, bottom + 7.0 * unit)];
    canvas.fill_polygon(&tail, 0.0, WHITE);
    fill_rounded(canvas, r, WHITE, 8 * s);
    let light = if is_auto { theme::LIVE } else { theme::mix(WHITE, theme::ink(), 0.25) };
    let center = (x + 13.0 * unit, f64::from(r.y) + f64::from(r.h) / 2.0);
    canvas.fill_disc(center, 6.0 * unit, (theme::ink(), theme::ink()));
    canvas.fill_disc(center, 4.5 * unit, (light, light));
    canvas.text(r.x + 25 * s, r.text_top(s), "AUTO", s, theme::ink());
}

/// The places of the loop, a disc each: those played, the one playing, those to come.
fn draw_places(canvas: &mut Canvas, played: Option<f64>, layout: &JamLayout) {
    let (r, s) = (layout.strip.places, layout.scale);
    fill_rounded(canvas, r, theme::ink(), 6 * s);
    fill_rounded(canvas, r.inset(s.px()), WHITE, 5 * s);
    // Whole places: rounding down is meant.
    let at = played.map(|played| (played * PLACE_COUNT as f64) as usize);
    let each = f64::from(r.w - 8 * s) / PLACE_COUNT as f64;
    for i in 0..PLACE_COUNT {
        let color = match at {
            Some(at) if i == at => cartoon::RED,
            Some(at) if i < at => cartoon::VIOLET,
            _ => WHITE,
        };
        let x = f64::from(r.x + 4 * s) + each * (i as f64 + 0.5);
        let center = (x, f64::from(r.y) + f64::from(r.h) / 2.0);
        let radius = if at == Some(i) { each * 0.42 } else { each * 0.34 };
        canvas.fill_disc(center, radius, (theme::ink(), theme::ink()));
        canvas.fill_disc(center, radius - 1.5 * f64::from(s.px()), (color, color));
    }
}
