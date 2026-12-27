//! JAM, the stage's drawer to play live: under the scene, in the place of the
//! editors and of the live bar, large pads for Perform's moves and stutters,
//! and a surface for the filter and the echo of the whole mix. This file
//! places them; `jam_view/` paints them.

use ordrumbox_core::{Stutter, Trigger};

use crate::frame::{self, LINE_HEIGHT, body_top, info_line};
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
/// The chips of the surface.
const CHIP: (i32, i32) = (92, 16);
/// The word over the stutters.
const STUTTER_LABEL_H: i32 = 12;

/// The scene's part of the height, and the pads' of the width.
const SCENE_SHARE: f64 = 0.5;
const PADS_SHARE: f64 = 0.66;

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

/// Where the scene and the parts of JAM are.
#[derive(Debug, Clone, PartialEq)]
pub struct JamLayout {
    scale: Scale,
    /// What is left to the stage.
    pub scene: Rect,
    pub pads: [Rect; PADS.len()],
    stutter_label: Rect,
    pub stutters: [Rect; Stutter::ALL.len()],
    pub surface: SurfaceLayout,
}

impl JamLayout {
    /// JAM in a window of `width` × `height`, over `status_count` lines of
    /// problems.
    #[must_use]
    pub fn new((width, height): (i32, i32), scale: Scale, status_count: usize) -> Self {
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
        Self {
            scale,
            scene,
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

#[cfg(test)]
mod tests;
