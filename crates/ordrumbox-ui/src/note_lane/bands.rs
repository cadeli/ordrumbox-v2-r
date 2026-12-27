//! The bands of a lane: one, or two one over the other for the settings that
//! go in pairs (`editors::LANE_PAIRS`), each painted on its own.

use super::{BarColor, LaneBars, LaneGeometry};
use crate::canvas::{Canvas, text_width};
use crate::editors::{self, Prop};
use crate::panel::Rect;
use crate::scale::Scale;
use crate::theme;

/// The room between two bands, and the height of a line of text, per scale unit.
const BAND_GAP: i32 = 4;
const TEXT_HEIGHT: i32 = 8;
/// The lowest notch drawn, in pixels: lower ones would hide the bar.
const MIN_NOTCH: f64 = 3.0;

/// A band of a lane: the setting it shows and where its bars are.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LaneBand {
    pub(crate) prop: &'static Prop,
    pub(crate) geometry: LaneGeometry,
}

impl LaneGeometry {
    /// The bands of lane `lane` (an index in `editors::LANES`), from the top.
    pub(crate) fn bands(&self, lane: usize) -> Vec<LaneBand> {
        let props: Vec<_> = editors::lane_props(lane).collect();
        let r = self.bars;
        let count = props.len().max(1) as i32;
        let gap = BAND_GAP * self.scale;
        let h = ((r.h - (count - 1) * gap) / count).max(1);
        let band = |(i, prop)| {
            let i = i as i32;
            // The last one down to the lane's foot, whatever the division leaves.
            let bottom = if i + 1 == count { r.bottom() } else { r.y + i * (h + gap) + h };
            let y = r.y + i * (h + gap);
            LaneBand { prop, geometry: Self { bars: Rect::new(r.x, y, r.w, bottom - y), ..*self } }
        };
        props.into_iter().enumerate().map(band).collect()
    }

    /// The band of lane `lane` at height `y`: what is between two is the upper one's.
    pub(crate) fn band_at(&self, lane: usize, y: i32) -> Option<LaneBand> {
        self.bands(lane).into_iter().rev().find(|band| y >= band.geometry.bars.y)
    }

    /// The bars of the band that shows `prop`.
    pub(crate) fn band_of(&self, lane: usize, prop: &Prop) -> Option<Self> {
        self.bands(lane).into_iter().find(|band| band.prop.key == prop.key).map(|band| band.geometry)
    }
}

/// The names of the bands of a lane cut in two, in its left column, each at
/// the top of its band, clear of the track's name in `name`.
pub(crate) fn draw_band_names(canvas: &mut Canvas, bars: Rect, name: Rect, lane: usize, scale: Scale) {
    let line = (TEXT_HEIGHT + 2) * scale;
    let mut props = editors::lane_props(lane);
    let (Some(top), Some(bottom)) = (props.next(), props.next()) else { return };
    let middle = (bars.y + (bars.h + BAND_GAP * scale) / 2 + 2 * scale).min(name.y - line);
    for (prop, y) in [(top, bars.y + 2 * scale), (bottom, middle)] {
        let label = prop.label.to_uppercase();
        let x = name.right() - text_width(&label, scale) - 2 * scale;
        canvas.text(x, y, &label, scale, theme::on_ground(theme::text()));
    }
}

/// Cut `bar`, which stands on the foot of a band of counts, in notches of
/// one, `ground` between them, and write its `value` over it where it fits
/// (a note left as it is has none).
pub(super) fn draw_count(canvas: &mut Canvas, geometry: &LaneGeometry, prop: &Prop, bar: Rect, value: f64) {
    let (s, r) = (geometry.scale, geometry.bars);
    let notch = f64::from(r.h) / prop.max.max(1.0);
    if notch >= MIN_NOTCH * f64::from(s.px()) {
        for i in 1..value as i32 {
            let y = r.bottom() - (f64::from(i) * notch).round() as i32;
            canvas.fill_rect(bar.x, y, bar.w, s.px(), theme::cell());
        }
    }
    let text = format!("{value}");
    let w = text_width(&text, s);
    if value == editors::note_default(prop.key, prop.min) || w > bar.w {
        return;
    }
    let over = bar.y - (TEXT_HEIGHT + 1) * s;
    let x = bar.x + (bar.w - w) / 2;
    if over >= r.y {
        canvas.text(x, over, &text, s, theme::text());
    } else {
        // No room over a high bar: at its top, on a ground of its own.
        let y = bar.y + 2 * s;
        canvas.fill_rect(x - s.px(), y - s.px(), w + 2 * s.px(), (TEXT_HEIGHT + 1) * s, theme::cell());
        canvas.text(x, y, &text, s, theme::text());
    }
}

/// The colour of the bar of note `n` for `prop`: greyed where the setting
/// changes nothing on it.
pub(super) fn bar_color(bars: &LaneBars<'_>, prop: &Prop, color: BarColor, n: usize) -> theme::Rgb {
    let color = color.of(bars.track, n);
    if editors::is_lane_idle(&bars.track.notes[n], prop) {
        theme::mix(theme::cell(), theme::muted(), 0.4)
    } else {
        color
    }
}
