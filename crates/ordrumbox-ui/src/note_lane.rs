//! The lane under the grid and the piano roll: one note setting of the track
//! (`editors::LANES`), a bar per note of each step, side by side when several
//! notes share a step. Two settings that go together share a lane, one band
//! over the other (`bands.rs`). Where its steps are, and how they are drawn.

use crate::canvas::{Canvas, fit};
use crate::editors::{self, LfoView, Prop};
use crate::lfo_wave::{LaneLfo, WaveColumn};
use crate::panel::{TAG, draw_lfo_tag, fill_rounded, step_under};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, Look, Rgb};
use ordrumbox_core::steps::{TICK, absolute_step};
use ordrumbox_core::{Note, Track};

mod bands;
pub(crate) use bands::{LaneBand, draw_band_names};

/// Height of the lane's list box, per scale unit: the list keeps the foot
/// of the bars, whatever their height.
pub const LANE_LIST_HEIGHT: i32 = 14;
/// Height of the line that names the lane's track, above its list, per scale unit.
pub const LANE_NAME_HEIGHT: i32 = 12;
/// The tallest the lane's bars get by themselves, per scale unit: they take
/// the room the rows leave, up to this, and the rest stays empty under them
/// (a drag of their bottom edge makes them taller, up to [`MAX_LANE_SET`]).
pub const MAX_LANE: i32 = 128;
/// The tallest the lane can be set to, per scale unit.
pub const MAX_LANE_SET: i32 = 960;

/// Height of the lane under the rows at its smallest, per scale unit: its bars
/// stay tall enough to set a value with the mouse, and the track's name and
/// the list box fit left of them.
pub const MIN_LANE: i32 = 62;

/// The list that picks the setting of the lane whose bars are in `bars`: in
/// the column `(x, w)` left of them, at their foot.
#[must_use]
pub fn list_rect(bars: Rect, (x, w): (i32, i32), scale: Scale) -> Rect {
    let h = (LANE_LIST_HEIGHT * scale).min(bars.h);
    Rect::new(x, bars.bottom() - h, w, h)
}

/// The line that names the lane's track, just above its `list`.
#[must_use]
pub fn name_rect(list: Rect, scale: Scale) -> Rect {
    let h = LANE_NAME_HEIGHT * scale;
    Rect::new(list.x, list.y - h, list.w, h)
}

/// The name of the lane's track in `r`, in the track's `color`, with the
/// LFO's tag at its end where one moves the lane's setting.
pub fn draw_name(canvas: &mut Canvas, r: Rect, (name, color): (&str, Rgb), lfo: Option<LaneLfo>, scale: Scale) {
    let (w, h) = (TAG.0 * scale, TAG.1 * scale);
    if lfo.is_some() {
        draw_lfo_tag(canvas, Rect::new(r.right() - w, r.y, w, h), scale);
    }
    let name = fit(&format!("LANE: {name}"), r.w - lfo.map_or(0, |_| w + 2 * scale), scale);
    canvas.text(r.x, r.text_top(scale), &name, scale, theme::on_ground(color));
}

/// Where the lane's bars are and which step each column is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LaneGeometry {
    /// The bars' area, under the grid or the piano roll's scroll bar.
    pub(crate) bars: Rect,
    /// The strip whose drag sets the bars' height: above them in the piano
    /// roll, below them in the grid.
    pub(crate) edge: Rect,
    /// The absolute step at the left edge of the bars.
    pub(crate) first_step: i64,
    /// The steps across the bars.
    pub(crate) steps: i64,
    /// Width of a step, px.
    step_px: f64,
    /// Steps per beat, for the beats in the background.
    steps_per_beat: i32,
    scale: Scale,
}

impl LaneGeometry {
    pub(crate) fn new(
        bars: Rect,
        edge: Rect,
        first_step: i64,
        steps: i64,
        step_px: f64,
        steps_per_beat: i32,
        scale: Scale,
    ) -> Self {
        Self { bars, edge, first_step, steps, step_px, steps_per_beat: steps_per_beat.max(1), scale }
    }

    /// The absolute step of the bar at `(x, y)`, if any.
    pub(crate) fn step_at(&self, x: i32, y: i32) -> Option<i64> {
        if !self.bars.contains(x, y) {
            return None;
        }
        let local = self.local(x);
        (local < self.steps).then_some(self.first_step + local)
    }

    /// The absolute step under `x`, kept to the page: where a drag along the
    /// lane is.
    pub(crate) fn step_clamped(&self, x: i32) -> i64 {
        self.first_step + self.local(x).clamp(0, (self.steps - 1).max(0))
    }

    /// The step of the page at `x` (0 at the bars' left edge, when off them).
    fn local(&self, x: i32) -> i64 {
        if self.step_px <= 0.0 {
            return 0;
        }
        let at = (f64::from(x - self.bars.x) / self.step_px).floor() as i64;
        step_under(x, at, |local| self.step_x(local))
    }

    /// The fraction of the lane's height at `y`: 0 on its lowest pixel row, 1
    /// on its top one.
    pub(crate) fn fraction(&self, y: i32) -> f64 {
        let h = (self.bars.h - 1).max(1);
        (f64::from(self.bars.bottom() - 1 - y) / f64::from(h)).clamp(0.0, 1.0)
    }

    /// The left edge of page step `local`.
    fn step_x(&self, local: i64) -> i32 {
        self.bars.x + (local as f64 * self.step_px) as i32
    }

    /// The cell of page step `local`: x and width, the gap between cells left out.
    fn cell(&self, local: i64) -> (i32, i32) {
        let x = self.step_x(local);
        (x, (self.step_x(local + 1) - x - self.scale.px()).max(1))
    }

    /// The bar under `x` of `count` bars in its step's cell: the index of the
    /// note, in draw order, that a press there takes.
    pub(crate) fn bar_at(&self, x: i32, count: usize) -> usize {
        if count <= 1 {
            return 0;
        }
        let (cell_x, w) = self.cell(self.local(x));
        bar_index(cell_x, w, x, count, self.scale.px())
    }
}

/// The notes of `track` at absolute step `at` whose lane setting `prop` has a
/// value, in draw order (their index in the track's notes and the value).
pub(crate) fn notes_at(track: &Track, prop: &Prop, at: i64, steps_per_beat: i32) -> Vec<(usize, f64)> {
    track
        .notes
        .iter()
        .enumerate()
        .filter(|(_, note)| absolute_step(note.beat, note.step, steps_per_beat) == at)
        .filter_map(|(n, note)| editors::note_lane_value(note, prop).map(|value| (n, value)))
        .collect()
}

/// The notes of a track whose settings its lane shows, and how.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LaneBars<'a> {
    pub(crate) track: &'a Track,
    /// The lane, an index in `editors::LANES`.
    pub(crate) lane: usize,
    /// The note to ring in white, of the track's notes.
    pub(crate) selected: Option<usize>,
    pub(crate) color: BarColor,
    /// The LFO that moves the setting, drawn over the bars.
    pub(crate) lfo: Option<LaneLfo>,
}

/// What colours the bars of a lane.
#[derive(Debug, Clone, Copy)]
pub(crate) enum BarColor {
    /// All in their track's colour.
    Track(Rgb),
    /// Each in its note's.
    PerNote(fn(&Note, &Track) -> Rgb),
}

impl BarColor {
    fn of(self, track: &Track, note: usize) -> Rgb {
        match self {
            Self::Track(color) => color,
            Self::PerNote(color) => color(&track.notes[note], track),
        }
    }
}

/// Draw the lane: a cell per step, and in it a bar per note, as high as the
/// setting's value from the bottom (from the middle for a setting either side
/// of 0, as pan). Several notes on a step share its cell side by side.
pub(crate) fn draw_lane(canvas: &mut Canvas, geometry: &LaneGeometry, bars: Option<LaneBars<'_>>) {
    let Some(bars) = bars else {
        draw_cells(canvas, geometry);
        return;
    };
    for band in geometry.bands(bars.lane) {
        draw_cells(canvas, &band.geometry);
        draw_bars(canvas, &band, &bars);
    }
    draw_lfo(canvas, geometry, &bars);
}

/// The empty cells of the lane, those of the beats darker.
fn draw_cells(canvas: &mut Canvas, geometry: &LaneGeometry) {
    let gap = geometry.scale.px();
    let r = geometry.bars;
    canvas.fill_rect(r.x - gap, r.y - gap, r.w + gap, r.h + 2 * gap, theme::panel());
    for local in 0..geometry.steps {
        let (x, w) = geometry.cell(local);
        let color = if local % i64::from(geometry.steps_per_beat) == 0 { theme::cell_beat() } else { theme::cell() };
        canvas.fill_rect(x, r.y, w, r.h, color);
    }
}

/// The bars of `band`, a setting of the notes of `bars`.
fn draw_bars(canvas: &mut Canvas, band: &LaneBand, bars: &LaneBars<'_>) {
    let &LaneBand { prop, ref geometry } = band;
    let (r, gap) = (geometry.bars, geometry.scale.px());
    let foot = editors::lane_foot(prop);
    let span = prop.max - foot;
    if span <= 0.0 {
        return;
    }
    let y_of = |v: f64| r.bottom() - ((v.clamp(foot, prop.max) - foot) / span * f64::from(r.h)).round() as i32;
    let base_y = y_of(if foot < 0.0 && prop.max > 0.0 { 0.0 } else { foot });
    if base_y < r.bottom() {
        canvas.fill_rect(r.x, base_y, r.w, gap, theme::muted());
    }
    for local in 0..geometry.steps {
        let at = geometry.first_step + local;
        let notes = notes_at(bars.track, prop, at, geometry.steps_per_beat);
        let (x, w) = geometry.cell(local);
        for (i, &(n, value)) in notes.iter().enumerate() {
            let (bx, bw) = bar_span(x, w, i, notes.len(), gap);
            let y = y_of(value);
            let (top, h) = if y < base_y { (y, base_y - y) } else { (base_y, y - base_y) };
            let bar = Rect::new(bx, top.min(r.bottom() - 2 * gap), bw, h.max(2 * gap));
            let color = bands::bar_color(bars, prop, bars.color, n);
            if theme::look() == Look::Cartoon {
                draw_cartoon_bar(canvas, bar, color, bars.selected == Some(n), gap);
            } else {
                draw_flat_bar(canvas, bar, r, color, bars.selected == Some(n), gap);
            }
            if editors::is_lane_count(prop) {
                bands::draw_count(canvas, geometry, prop, bar, value);
            }
        }
    }
}

/// The wave of the LFO that moves the lane's setting, over its bars.
fn draw_lfo(canvas: &mut Canvas, geometry: &LaneGeometry, bars: &LaneBars<'_>) {
    let Some((at, lfo)) = bars.lfo.and_then(|at| LfoView::new(bars.track, at.index).map(|lfo| (at, lfo))) else {
        return;
    };
    if geometry.step_px <= 0.0 {
        return;
    }
    let r = geometry.bars;
    let step_ticks = f64::from(TICK) / f64::from(geometry.steps_per_beat);
    let tick = |x: i32| {
        at.first_tick as f64 + (geometry.first_step as f64 + f64::from(x - r.x) / geometry.step_px) * step_ticks
    };
    for x in r.x..geometry.step_x(geometry.steps).min(r.right()) {
        let column = WaveColumn::new(&lfo, (tick(x), tick(x + 1)), |value| lfo.level(value), geometry.scale);
        column.draw(canvas, x, (r.y, r.h), (r.y, r.bottom()), geometry.scale);
    }
}

/// A bar of the flat look, in the band `r`: a selected note's is ringed in
/// white, like the note in the grid.
fn draw_flat_bar(canvas: &mut Canvas, bar: Rect, r: Rect, color: Rgb, is_selected: bool, gap: i32) {
    if is_selected {
        let top = (bar.y - gap).max(r.y);
        let bottom = (bar.bottom() + gap).min(r.bottom());
        canvas.fill_rect(bar.x - gap, top, bar.w + 2 * gap, bottom - top, theme::selection());
    }
    canvas.fill_rect(bar.x, bar.y, bar.w, bar.h, color);
}

/// A bar of the cartoon look: its corners round, ringed in ink when selected.
fn draw_cartoon_bar(canvas: &mut Canvas, bar: Rect, color: Rgb, is_selected: bool, gap: i32) {
    let radius = 3 * gap;
    if is_selected {
        fill_rounded(canvas, bar, theme::ink(), radius);
    }
    let body = if is_selected { bar.inset((2 * gap).min(bar.w / 3)) } else { bar };
    fill_rounded(canvas, body, color, radius);
}

/// The x and width of bar `index` of `count` in the cell at `x`, `w` wide.
fn bar_span(x: i32, w: i32, index: usize, count: usize, gap: i32) -> (i32, i32) {
    if count <= 1 {
        return (x + gap, (w - 2 * gap).max(1));
    }
    let slot = bar_slot(w, count, gap);
    (x + gap + index as i32 * slot, (slot - gap).max(1))
}

/// The width of the slot of each of `count` bars in a cell `w` wide.
fn bar_slot(w: i32, count: usize, gap: i32) -> i32 {
    let inner = (w - 2 * gap).max(1);
    (inner / count as i32).max(1)
}

/// The index of the bar under `pointer_x`, of `count` in the cell at `x`, `w` wide.
fn bar_index(x: i32, w: i32, pointer_x: i32, count: usize, gap: i32) -> usize {
    let index = ((pointer_x - x - gap).max(0) / bar_slot(w, count, gap)) as usize;
    index.min(count - 1)
}
