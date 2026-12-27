//! Who plays at the back of the stage, each in his turn, and the paper that
//! falls when a fill or a drop is heard.

use crate::canvas::Canvas;
use crate::image::{self, Image, Musician};
use crate::panel::Rect;
use crate::theme::cartoon;

const CONFETTI_COUNT: u64 = 60;
/// The ticks a piece of confetti takes to fall.
const FALL_TICKS: u64 = 2 * ordrumbox_core::steps::TICK as u64;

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
    pub(super) fn image(self, pose: Option<usize>) -> Image {
        match self {
            Self::Dj => image::dj(pose.unwrap_or(image::DJ_REST)),
            Self::Drummer => Musician::Drummer.image(pose.unwrap_or(image::MUSICIAN_REST)),
            Self::Guitarist => Musician::Guitarist.image(pose.unwrap_or(image::MUSICIAN_REST)),
        }
    }
}

/// Pieces of paper that fall as the ticks go by, each at a place of its own.
pub(super) fn draw_confetti(canvas: &mut Canvas, scene: Rect, tick: u64, unit: i32) {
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
