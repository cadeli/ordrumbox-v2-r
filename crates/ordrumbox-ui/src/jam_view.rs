//! JAM, the stage to play live on, under the header: a musician at a time with
//! the tracks' characters round it, what a set needs in a strip over them, large pads for Perform's
//! moves and stutters, and a surface for the filter and the echo of the
//! whole mix. This file places them; `jam_view/` paints them.

use ordrumbox_core::{Stutter, Trigger};

use crate::frame::{self, LINE_HEIGHT, body_top, info_line};
use crate::image::{self, Image, Musician};
use crate::panel::Rect;
use crate::scale::Scale;

mod draw;
mod icons;
mod pads;
mod surface;
pub use draw::{JamView, draw};
pub use pads::PadState;

/// The pads with the triggers, row by row; the stutters end the second one.
pub const PADS: [Trigger; Trigger::ALL.len()] = [
    Trigger::Fill,
    Trigger::Drop,
    Trigger::Sweep,
    Trigger::Echo,
    Trigger::Swap,
    Trigger::Repeat,
    Trigger::Half,
    Trigger::Octave,
    Trigger::Double,
    Trigger::Shuffle,
    Trigger::Reverse,
    Trigger::Percs,
    Trigger::Gate,
];
/// The pads of a row.
pub const PAD_COLUMNS: usize = 7;

// Sizes, at scale 1.
const GAP: i32 = 8;
const PAD_GAP: i32 = 6;
/// The strip over the scene: its height, and the widths of its controls,
/// the MIX | JAM switch first.
const STRIP_H: i32 = 16;
const SWITCH_W: i32 = 84;
const PLACES_W: i32 = 112;
const EVOLVE_W: i32 = 58;
const VARIATION_LABEL_W: i32 = 30;
const VARIATION_W: i32 = 124;
const LEARN_W: i32 = 42;
/// AUTO, in the musician's bubble.
const BUBBLE: (i32, i32) = (62, 22);
/// How far across the musician's place his bubble starts, beside his head.
const BUBBLE_ACROSS: f64 = 0.8;
/// The room over the characters (the strip's), and under each (its name's).
const CHARACTERS_TOP: i32 = 28;
const NAME_H: i32 = 12;
/// The chips of the surface.
const CHIP: (i32, i32) = (92, 16);
/// The word over the stutters.
const STUTTER_LABEL_H: i32 = 12;

/// The scene's part of the height, the pads' of the width, and the musician's of the scene.
const SCENE_SHARE: f64 = 0.5;
const PADS_SHARE: f64 = 0.66;
const PERFORMER_SHARE: f64 = 0.94;
/// A character's radius, in its column's width and in the height it climbs.
const CHARACTER_RADIUS: (f64, f64) = (0.38, 0.2);
/// The largest radius of a character (at scale 1).
const MOST_RADIUS: i32 = 40;
/// How many places of the loop the strip shows.
pub const PLACE_COUNT: usize = 8;

/// Who plays on the scene: one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Performer {
    Dj,
    Drummer,
    Guitarist,
}

impl Performer {
    /// The one of turn `turn`, each in its turn.
    #[must_use]
    pub const fn of_turn(turn: u64) -> Self {
        match turn % 3 {
            0 => Self::Dj,
            1 => Self::Drummer,
            _ => Self::Guitarist,
        }
    }

    /// Its image in `pose`; at rest when there is none.
    fn image(self, pose: Option<usize>) -> Image {
        match self {
            Self::Dj => image::dj(pose.unwrap_or(image::DJ_REST)),
            Self::Drummer => Musician::Drummer.image(pose.unwrap_or(image::MUSICIAN_REST)),
            Self::Guitarist => Musician::Guitarist.image(pose.unwrap_or(image::MUSICIAN_REST)),
        }
    }
}

/// The controls over the scene, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strip {
    pub switch: Rect,
    pub places: Rect,
    pub evolve: Rect,
    /// The plate under the variation: its word and its slider.
    pub variation_plate: Rect,
    pub variation: Rect,
    pub learn: Rect,
}

impl Strip {
    /// The strip at the top of `scene`: the loop at the left of the musician, what changes it at his right.
    fn new(scene: Rect, s: Scale) -> Self {
        let place = |x: i32, w: i32| Rect::new(x, scene.y + GAP * s, w * s, STRIP_H * s);
        let switch = place(scene.x + GAP * s, SWITCH_W);
        let places = place(switch.right() + GAP * s, PLACES_W);
        let evolve = place(places.right() + GAP * s, EVOLVE_W);
        let learn = place(scene.right() - (GAP + LEARN_W) * s, LEARN_W);
        let plate_w = VARIATION_LABEL_W + VARIATION_W;
        let variation_plate = place(learn.x - (GAP + plate_w) * s, plate_w);
        let variation = place(variation_plate.x + VARIATION_LABEL_W * s, VARIATION_W);
        Self { switch, places, evolve, variation_plate, variation, learn }
    }
}

/// The surface: where it is played, and the chips that say its two values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceLayout {
    pub area: Rect,
    /// Where the point goes: the filter across, the echo up.
    field: Rect,
    pub filter: Rect,
    pub echo: Rect,
}

impl SurfaceLayout {
    fn new(area: Rect, s: Scale) -> Self {
        let inset = area.inset(GAP * s);
        let (w, h) = ((CHIP.0 * s).min(inset.w / 2), CHIP.1 * s);
        let top = inset.y + h + GAP * s;
        // Under the field, the words of its ends.
        let field = Rect::new(inset.x + GAP * s, top, inset.w - 2 * GAP * s, inset.bottom() - top - (GAP + 10) * s);
        Self {
            area,
            field: Rect::new(field.x, field.y, field.w.max(1), field.h.max(1)),
            filter: Rect::new(inset.x, inset.y, w, h),
            echo: Rect::new(inset.x + w, inset.y, w, h),
        }
    }

    /// The filter and the echo (0 to 1) of a press at `(x, y)`, on the field or past its edge.
    #[must_use]
    pub fn value_at(&self, (x, y): (i32, i32)) -> (f32, f32) {
        let share = |at: i32, length: i32| (at as f32 / length as f32).clamp(0.0, 1.0);
        (share(x - self.field.x, self.field.w), share(self.field.bottom() - y, self.field.h))
    }

    /// Where the point of `(filter, echo)` is.
    #[must_use]
    pub fn point(&self, (filter, echo): (f32, f32)) -> (f64, f64) {
        let along = |from: i32, length: i32, share: f32| f64::from(from) + f64::from(length) * f64::from(share);
        (along(self.field.x, self.field.w, filter), along(self.field.y, self.field.h, 1.0 - echo))
    }
}

/// Where the parts of JAM are.
#[derive(Debug, Clone, PartialEq)]
pub struct JamLayout {
    scale: Scale,
    pub strip: Strip,
    pub scene: Rect,
    pub performer: Rect,
    pub bubble: Rect,
    /// A place per track, its name's included.
    pub characters: Vec<Rect>,
    /// How far a character climbs from silence to full volume.
    pub climb: i32,
    pub pads: [Rect; PADS.len()],
    stutter_label: Rect,
    pub stutters: [Rect; Stutter::ALL.len()],
    pub surface: SurfaceLayout,
}

impl JamLayout {
    /// JAM in a window of `width` × `height`, over `status_count` lines of
    /// problems, with a character per track, as high as its volume (0 to 1).
    #[must_use]
    pub fn new((width, height): (i32, i32), scale: Scale, status_count: usize, volumes: &[f64]) -> Self {
        let s = scale;
        let margin = frame::margin(s);
        let (top, inner_w) = (body_top(s), width - 2 * margin);
        let bottom = bands_top(height, s, status_count) - GAP * s;
        let scene_h = (f64::from(bottom - top) * SCENE_SHARE) as i32;
        let scene = Rect::new(margin, top, inner_w, scene_h.max(1));
        let desk_top = scene.bottom() + GAP * s;
        let desk = Rect::new(margin, desk_top, inner_w, (bottom - desk_top).max(1));
        let pads_w = (f64::from(desk.w) * PADS_SHARE) as i32;
        let cells = pad_cells(Rect::new(desk.x, desk.y, pads_w, desk.h), s);
        let surface_x = desk.x + pads_w + GAP * s;
        let surface = Rect::new(surface_x, desk.y, desk.right() - surface_x, desk.h);
        let (stutter_label, stutters) = stutter_cells(cells[PADS.len()], s);
        let performer = performer_place(scene);
        let bubble_x = performer.x + (f64::from(performer.w) * BUBBLE_ACROSS) as i32;
        let bubble = Rect::new(bubble_x, scene.y + GAP * s, BUBBLE.0 * s, BUBBLE.1 * s);
        let sides = (performer.x, bubble.right().max(performer.right()));
        let (characters, climb) = character_places(scene, sides, volumes, s);
        Self {
            scale,
            strip: Strip::new(scene, s),
            scene,
            performer,
            bubble,
            characters,
            climb,
            pads: std::array::from_fn(|i| cells[i]),
            stutter_label,
            stutters,
            surface: SurfaceLayout::new(surface, s),
        }
    }
}

/// The top of the problems' bands, right over the info line: JAM has no live bar.
#[must_use]
pub fn bands_top(height: i32, scale: Scale, status_count: usize) -> i32 {
    let count = i32::try_from(status_count).unwrap_or(i32::MAX);
    info_line(height, scale) - count.saturating_mul(LINE_HEIGHT * scale)
}

/// The musician's place, in the middle of `scene`.
fn performer_place(scene: Rect) -> Rect {
    let h = (f64::from(scene.h) * PERFORMER_SHARE) as i32;
    let w = image::dj(image::DJ_REST).width_for(h);
    Rect::new(scene.x + (scene.w - w) / 2, scene.bottom() - h, w, h)
}

/// The places of the pads in `r`, row by row: the triggers', then the stutters'.
fn pad_cells(r: Rect, s: Scale) -> [Rect; 2 * PAD_COLUMNS] {
    let gap = PAD_GAP * s;
    let columns = PAD_COLUMNS as i32;
    let (w, h) = ((r.w - (columns - 1) * gap) / columns, (r.h - gap) / 2);
    std::array::from_fn(|i| {
        let (column, row) = ((i % PAD_COLUMNS) as i32, (i / PAD_COLUMNS) as i32);
        Rect::new(r.x + column * (w + gap), r.y + row * (h + gap), w, h)
    })
}

/// The stutters' word at the top of `cell`, and their four pads under it.
fn stutter_cells(cell: Rect, s: Scale) -> (Rect, [Rect; Stutter::ALL.len()]) {
    let (label_h, gap) = (STUTTER_LABEL_H * s, 3 * s);
    let label = Rect::new(cell.x, cell.y, cell.w, label_h);
    let (w, h) = ((cell.w - gap) / 2, (cell.h - label_h - gap) / 2);
    let pads = std::array::from_fn(|i| {
        let (column, row) = ((i % 2) as i32, (i / 2) as i32);
        Rect::new(cell.x + column * (w + gap), label.bottom() + row * (h + gap), w, h)
    });
    (label, pads)
}

/// The places of the characters in `scene`, and how far they climb: each has
/// a column, the first half at the left of the musician, who takes the scene
/// from `from` to `to`, the others at his right; it stands as high as its volume.
fn character_places(scene: Rect, (from, to): (i32, i32), volumes: &[f64], s: Scale) -> (Vec<Rect>, i32) {
    let top = scene.y + CHARACTERS_TOP * s;
    let side_h = scene.bottom() - GAP * s - top;
    let (left_x, right_x) = (scene.x + GAP * s, to + GAP * s);
    let side_w = (from - GAP * s - left_x).min(scene.right() - GAP * s - right_x);
    // As many columns on both sides: the characters are all of one size.
    let columns = volumes.len().div_ceil(2).max(1);
    let column_w = f64::from(side_w) / columns as f64;
    let radius = (column_w * CHARACTER_RADIUS.0).min(f64::from(side_h) * CHARACTER_RADIUS.1);
    let radius = radius.min(f64::from(MOST_RADIUS * s)).max(1.0) as i32;
    let h = 2 * radius + NAME_H * s;
    let climb = (side_h - h).max(1);
    let place = |(t, volume): (usize, &f64)| {
        let side_x = if t < columns { left_x } else { right_x };
        let center_x = side_x + (((t % columns) as f64 + 0.5) * column_w) as i32;
        let down = f64::from(climb) * (1.0 - volume.clamp(0.0, 1.0));
        Rect::new(center_x - radius, top + down.round() as i32, 2 * radius, h)
    };
    (volumes.iter().enumerate().map(place).collect(), climb)
}

#[cfg(test)]
mod tests;
