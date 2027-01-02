//! The pedals, the track editor's FX tab in large: the effects of the track
//! edited as pedals on a board, in the order its sound goes through them, asleep while
//! they are off; over them the two tanks of the echo and the reverb every
//! track shares, and at the end of the cable the speaker of its volume and
//! its pan. [`PedalLayout`] places them; `pedal_view/draw.rs` paints what is
//! no control of the panel's.

use crate::editors::FX_COUNT;
use crate::output;
use crate::panel::KNOB_SIZE;
use crate::rect::Rect;
use crate::scale::Scale;

mod draw;
pub use draw::{PedalView, Player, draw};

// Sizes, at scale 1.
/// The row of the tracks, over the floor.
const HEAD_H: i32 = 20;
const HEAD_GAP: i32 = 6;
/// A track's place in the row at most, and the gap between two.
const TRACK_W: i32 = 92;
const TRACK_GAP: i32 = 3;
/// The room of the words left of the tanks, and of the player and the speaker beside the board.
const SIDE: i32 = 118;
const TANK_TOP: i32 = 10;
const TANK_H: i32 = 122;
const TANK_GAP: i32 = 20;
/// A tank's part of the floor's width.
const TANK_SHARE: f64 = 0.31;
const TANK_KNOB_W: i32 = 58;
const TANK_KNOBS_TOP: i32 = 24;
const TANK_PAD: i32 = 8;
/// The plate of a send, over the foot of its tank.
const SEND_W: i32 = 200;
const SEND_H: i32 = 24;
const SEND_FACE_W: i32 = 28;
/// The room under the tanks, over the board.
const BOARD_GAP: i32 = 34;
/// The room under the pedals: their names and the board's edge.
const BOARD_FOOT: i32 = 30;
const PEDAL_GAP: i32 = 8;
const PEDAL_PAD: i32 = 7;
const PEDAL_H: i32 = 312;
/// The widths of the pedals, in parts of the board: as many as their columns of knobs, in halves.
const PEDAL_PARTS: [i32; FX_COUNT] = [4, 4, 4, 6, 3, 4, 4];
/// The rows of knobs a pedal has room for: the saturation's.
const KNOB_ROWS: i32 = 3;
const KNOB_ROW_H: i32 = 50;
const FACE_H: i32 = 76;
const SCREEN_H: i32 = 16;
const SWITCH_H: i32 = 34;
/// The speaker's cabinet.
const SPEAKER_W: i32 = 92;
const SPEAKER_H: i32 = 164;
/// The player whose pedals they are.
const PLAYER_RADIUS: i32 = 36;
const PLATE_H: i32 = 16;
/// Its solo button, under its name.
const SOLO_W: i32 = 48;
const SOLO_H: i32 = 18;
const SOLO_GAP: i32 = 6;

/// Where the parts of a pedal are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pedal {
    pub body: Rect,
    /// Its rows of knobs.
    pub knobs: Rect,
    pub(crate) face: Rect,
    /// Its type.
    pub screen: Rect,
    /// Its footswitch, with its light and its word.
    pub switch: Rect,
}

impl Pedal {
    fn new(body: Rect, s: Scale) -> Self {
        let pad = PEDAL_PAD * s;
        let across = |y: i32, h: i32| Rect::new(body.x + pad, y, body.w - 2 * pad, h);
        let knobs = across(body.y + pad + 2 * s, KNOB_ROWS * KNOB_ROW_H * s);
        let switch = across(body.bottom() - pad - SWITCH_H * s, SWITCH_H * s);
        let screen = across(switch.y - (SCREEN_H + 6) * s, SCREEN_H * s);
        let face_h = (screen.y - knobs.bottom()).clamp(0, FACE_H * s);
        let face = across(screen.y - face_h, face_h);
        Self { body, knobs, face, screen, switch }
    }
}

/// Where the parts of a shared effect's tank are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tank {
    pub(crate) area: Rect,
    /// Its settings' knobs, in the order of `output::return_controls`, its level aside.
    pub knobs: Vec<Rect>,
    /// What the track sends there, on its plate.
    pub(crate) plate: Rect,
    pub send: Rect,
}

impl Tank {
    fn new(area: Rect, knob_count: usize, s: Scale) -> Self {
        let count = i32::try_from(knob_count).unwrap_or(i32::MAX);
        let (each, first) = (TANK_KNOB_W * s, area.right() - TANK_PAD * s - count * TANK_KNOB_W * s);
        let knobs = (0..count).map(|i| Rect::new(first + i * each, area.y + TANK_KNOBS_TOP * s, each, KNOB_ROW_H * s));
        let plate_x = area.x + (area.w - SEND_W * s) / 2;
        let plate = Rect::new(plate_x, area.bottom() - SEND_H * s / 2, SEND_W * s, SEND_H * s);
        let send_x = plate.x + SEND_FACE_W * s;
        let send = Rect::new(send_x, plate.y + 4 * s, plate.right() - 4 * s - send_x, plate.h - 8 * s);
        Self { area, knobs: knobs.collect(), plate, send }
    }

    /// Where the tracks that send to it swim.
    fn water(&self, s: Scale) -> Rect {
        let left = self.area.x + TANK_PAD * s;
        let right = self.knobs.first().map_or(self.area.right(), |knob| knob.x) - TANK_PAD * s;
        let top = self.area.y + TANK_KNOBS_TOP * s;
        Rect::new(left, top, (right - left).max(1), (self.plate.y - 4 * s - top).max(1))
    }
}

/// Where everything is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedalLayout {
    pub(crate) scale: Scale,
    /// The button back to the FX tab.
    pub back: Rect,
    /// A place per track of the pattern.
    pub tracks: Vec<Rect>,
    pub(crate) floor: Rect,
    /// The echo's, then the reverb's.
    pub tanks: [Tank; 2],
    pub(crate) board: Rect,
    /// In the order of `editors::FX_DEFS`.
    pub pedals: [Pedal; FX_COUNT],
    /// The name of the track edited, under its player.
    pub plate: Rect,
    /// The solo button of that track, under its name.
    pub solo: Rect,
    pub(crate) speaker: Rect,
    /// The knobs of its volume and of its pan.
    pub speaker_knobs: [Rect; 2],
}

impl PedalLayout {
    /// The pedals in `area`, over a row of `track_count` tracks and the
    /// button back, from `back_x` to the row's end.
    #[must_use]
    pub fn new(area: Rect, back_x: i32, track_count: usize, s: Scale) -> Self {
        let back = Rect::new(back_x, area.y, area.right() - back_x, HEAD_H * s);
        let tracks = Rect::new(area.x, area.y, back.x - 8 * s - area.x, HEAD_H * s);
        let floor_top = tracks.bottom() + HEAD_GAP * s;
        let floor = Rect::new(area.x, floor_top, area.w, (area.bottom() - floor_top).max(1));
        let tank_w = (f64::from(floor.w) * TANK_SHARE) as i32;
        let controls = output::return_controls();
        let tanks = std::array::from_fn(|i| {
            let x = floor.x + SIDE * s + i as i32 * (tank_w + TANK_GAP * s);
            let knob_count = controls[i].len().saturating_sub(1);
            Tank::new(Rect::new(x, floor.y + TANK_TOP * s, tank_w, TANK_H * s), knob_count, s)
        });
        let tanks_bottom = floor.y + (TANK_TOP + TANK_H) * s;
        let room_top = tanks_bottom + BOARD_GAP * s;
        let room_h = floor.bottom() - room_top - BOARD_FOOT * s;
        let pedal_h = room_h.min(PEDAL_H * s).max(1);
        let pedal_y = room_top + (room_h - pedal_h).max(0) / 2;
        let row = Rect::new(floor.x + SIDE * s, pedal_y, floor.w - 2 * SIDE * s, pedal_h);
        let middle = row.y + row.h / 2;
        let player_x = floor.x + (SIDE / 2 - 4) * s;
        let plate_w = (SIDE - 30) * s;
        let plate = Rect::new(player_x - plate_w / 2, middle + (PLAYER_RADIUS + 6) * s, plate_w, PLATE_H * s);
        let solo = Rect::new(player_x - SOLO_W * s / 2, plate.bottom() + SOLO_GAP * s, SOLO_W * s, SOLO_H * s);
        let speaker_x = floor.right() - (SIDE + SPEAKER_W) * s / 2 + 4 * s;
        let speaker = Rect::new(speaker_x, middle - SPEAKER_H * s / 2, SPEAKER_W * s, SPEAKER_H * s);
        let knob_w = (speaker.w - 8 * s) / 2;
        Self {
            scale: s,
            back,
            tracks: track_places(tracks, track_count, s),
            floor,
            tanks,
            board: Rect::new(row.x - 8 * s, row.y - 12 * s, row.w + 16 * s, row.h + 34 * s),
            pedals: pedal_places(row, s).map(|body| Pedal::new(body, s)),
            plate,
            solo,
            speaker,
            speaker_knobs: [0, 1]
                .map(|i| Rect::new(speaker.x + 4 * s + i * knob_w, speaker.y + 8 * s, knob_w, KNOB_ROW_H * s)),
        }
    }

    /// The middle of the player whose pedals they are, and its radius.
    fn player(&self) -> ((f64, f64), f64) {
        let (x, _) = self.plate.center();
        let radius = PLAYER_RADIUS * self.scale;
        ((f64::from(x), f64::from(self.plate.y - 6 * self.scale - radius)), f64::from(radius))
    }

    /// The middle of the player whose sound ducks this one, over the last pedal, and its radius.
    fn ducker(&self) -> ((f64, f64), f64) {
        let [_, reverb] = &self.tanks;
        let left = reverb.area.right();
        let radius = f64::from(34 * self.scale);
        let x = f64::from(left + self.floor.right()) / 2.0;
        ((x, f64::from(reverb.area.y) + f64::from(reverb.area.h) * 0.5), radius)
    }
}

/// The places of `count` tracks in the row `r`, all in it.
fn track_places(r: Rect, count: usize, s: Scale) -> Vec<Rect> {
    let count = i32::try_from(count).unwrap_or(i32::MAX);
    let each = (r.w / count.max(1)).min((TRACK_W + TRACK_GAP) * s);
    let gap = (TRACK_GAP * s).min(each / 4);
    (0..count).map(|i| Rect::new(r.x + i * each, r.y, each - gap, r.h)).collect()
}

/// The pedals side by side across `r`.
fn pedal_places(r: Rect, s: Scale) -> [Rect; FX_COUNT] {
    let gap = PEDAL_GAP * s;
    let room = r.w - gap * (FX_COUNT as i32 - 1);
    let all: i32 = PEDAL_PARTS.iter().sum();
    std::array::from_fn(|i| {
        let before: i32 = PEDAL_PARTS[..i].iter().sum();
        let at = |parts: i32| room * parts / all;
        let (left, right) = (at(before), at(before + PEDAL_PARTS[i]));
        Rect::new(r.x + left + i as i32 * gap, r.y, right - left, r.h)
    })
}

const _: () = assert!(KNOB_ROW_H > KNOB_SIZE, "a knob has its words under it");

#[cfg(test)]
mod tests;
