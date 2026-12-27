//! The wave of an LFO laid lightly over a lane, a pixel's column at a time:
//! a violet line, and a veil under it, that leave what the lane draws in
//! sight.

use crate::canvas::Canvas;
use crate::editors::LfoView;
use crate::scale::Scale;
use crate::theme;

/// The narrowest cycle drawn as a wave (at scale 1): a faster one is a band
/// over its range.
const MIN_CYCLE: i32 = 6;
/// How much the line, the veil under it and a band cover (of 255).
const LINE_OPACITY: u8 = 190;
const VEIL_OPACITY: u8 = 30;
const BAND_OPACITY: u8 = 70;

/// The LFO that moves the setting of a lane under the grid or the piano roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneLfo {
    /// Its place in `editors::LFO_TARGETS`.
    pub index: u8,
    /// The transport tick the loop shown starts at.
    pub first_tick: u64,
}

/// What an LFO plays over a column: its lowest and its highest level (0–1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum WaveColumn {
    Line(f64, f64),
    /// Too fast for its cycles to be told apart: its whole range.
    Band(f64, f64),
}

impl WaveColumn {
    /// What `lfo` plays from transport tick `from` to tick `to`, a pixel
    /// apart, `level` the height of a value in the lane.
    pub(crate) fn new(lfo: &LfoView, (from, to): (f64, f64), level: impl Fn(f64) -> f64, s: Scale) -> Self {
        let ordered = |(a, b): (f64, f64)| (level(a).min(level(b)), level(a).max(level(b)));
        if lfo.cycle_ticks() < (to - from) * f64::from(MIN_CYCLE * s) {
            let (low, high) = ordered(lfo.range());
            return Self::Band(low, high);
        }
        let (low, high) = ordered((lfo.value_at(from), lfo.value_at(to)));
        Self::Line(low, high)
    }

    /// Drawn at `x` over the lane's band `(top, height)`, between the
    /// heights `shown` only.
    pub(crate) fn draw(self, canvas: &mut Canvas, x: i32, (top, height): (i32, i32), shown: (i32, i32), s: Scale) {
        let color = theme::on_ground(theme::CHANCE);
        let thick = 2 * s.px();
        // Pixels: truncating is meant. The line stays whole at both ends.
        let y_of = |level: f64| top + ((1.0 - level) * f64::from((height - thick).max(0))) as i32;
        let mut shade = |from: i32, to: i32, opacity: u8| {
            let (from, to) = (from.max(shown.0), to.min(shown.1));
            canvas.shade_rect(x, from, 1, to - from, color, opacity);
        };
        match self {
            Self::Line(low, high) => {
                let foot = y_of(low) + thick;
                shade(y_of(high), foot, LINE_OPACITY);
                shade(foot, top + height, VEIL_OPACITY);
            }
            Self::Band(low, high) => shade(y_of(high), y_of(low) + thick, BAND_OPACITY),
        }
    }
}
