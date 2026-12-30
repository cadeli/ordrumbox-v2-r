//! The piano roll, in the place of the grid: one track's notes on a grid
//! of steps (X, 4 beats across, or as many as the scroll bar under it zooms
//! to) and pitches (Y, MIDI 12 to 108, a keyboard on the left), with the
//! notes' retriggers, arpeggio steps and euclidean fills as ghosts, the
//! loop point, the cursor, the selected note, and while playing the
//! playhead and the notes sounding.
//!
//! [`RollLayout`] places everything; drawing and finding what is under the
//! mouse both use it.

use ordrumbox_core::midi_keys::{MIDDLE_C, MIDDLE_C_KEY, ROLL_KEY_COUNT, ROLL_KEY_MIN, ROLL_LOWEST_KEY, key_name};
use ordrumbox_core::note_positions::{SubKind, SubPosition};
use ordrumbox_core::pattern_engine::played_steps;
use ordrumbox_core::steps::{absolute_step, beat_ticks};
use ordrumbox_core::{Note, Track};

use crate::canvas::{Canvas, text_width};
use crate::edge::Edge;
use crate::lfo_wave::LaneLfo;
use crate::note_lane::{self, LaneGeometry, MAX_LANE_SET, MIN_LANE};
use crate::panel::scroll_thumb;
use crate::panel::stroke;
use crate::pattern_ruler::{PatternRuler, RulerMarks};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{Rgb, ZONE, ZONE_OPACITY};
use crate::{frame, theme};

mod cartoon;
mod draw;
pub use draw::draw;

/// The margin round the roll, px per scale unit.
const ROLL_MARGIN: i32 = 16;
/// The view's title: the list beside it names the track.
pub const TITLE: &str = "Piano roll";
/// The height of the title line, px per scale unit.
const TITLE_HEIGHT: i32 = 12;
/// From the top of the body to the ruler: the title and a gap, px per scale unit.
const RULER_TOP: i32 = 18;
/// Height of a key row, px per scale unit.
const NOTE_HEIGHT: i32 = 14;
/// Width of the keyboard, px per scale unit.
const KEYS_WIDTH: i32 = 80;
/// Height of the ruler over the grid, per scale unit.
const RULER_HEIGHT: i32 = 12;
/// Height of the scroll bar under the grid, and the gap above it, per scale unit.
const BAR_HEIGHT: i32 = 12;
const BAR_GAP: i32 = 4;
/// The gap between the scroll bar and the lane under it, per scale unit.
const LANE_GAP: i32 = 4;
/// The shortest thumb of the scroll bar, per scale unit: room for its two handles and a grip.
const BAR_MIN_THUMB: i32 = 3 * scroll_thumb::ZOOM_HANDLE;
/// The narrowest a note is drawn, and the width of its right edge, which a
/// drag draws out, px per scale unit.
const MIN_NOTE_WIDTH: i32 = 3;
const NOTE_EDGE: i32 = 5;
/// Beats the grid shows across until the scroll bar zooms.
pub const BEATS_PER_PAGE: i32 = 4;
/// The black keys, by pitch class.
const BLACK_KEYS: [i32; 5] = [1, 3, 6, 8, 10];

/// The row of a C: the white row tinted, so each octave stands out.
fn row_c_color() -> Rgb {
    theme::mix(theme::cell(), theme::FOCUS, 0.22)
}

/// The line between two octaves.
fn octave_color() -> Rgb {
    theme::mix(theme::line(), theme::FOCUS, 0.6)
}

const PLAYING: Rgb = theme::LIVE;
const CURSOR: Rgb = theme::FOCUS;
const LOOP_MARK: Rgb = theme::VALUE;
const TRIG_RAND: Rgb = theme::CHANCE;
const TRIG_FIXED: Rgb = theme::VALUE;
/// Opacity (0–255) of the shadow under a note and of the light edge on top.
const NOTE_SHADOW: u8 = 70;
const NOTE_SHEEN: u8 = 80;
/// A playing note glows around it.
const NOTE_GLOW: u8 = 90;
/// Opacity of the velocity bar.
const VELOCITY_BAR: u8 = 150;

/// The MIDI note of row `row` (0: the lowest key).
#[must_use]
pub fn row_midi(row: i32) -> i32 {
    ROLL_LOWEST_KEY + row
}

/// The row of middle C.
const MIDDLE_C_ROW: i32 = MIDDLE_C_KEY - ROLL_LOWEST_KEY;

/// The key of row `row`: semitones from middle C (`roll_block::note_key`).
#[must_use]
pub const fn row_key(row: i32) -> i32 {
    row - MIDDLE_C_ROW
}

/// The keys the piano roll shows, lowest first.
pub const ROLL_KEYS: std::ops::RangeInclusive<i32> = row_key(0)..=row_key(ROLL_KEY_COUNT - 1);

/// The row of key `key`.
#[must_use]
pub fn key_row(key: i32) -> i32 {
    key + MIDDLE_C_ROW
}

/// The row a note of `track` is on (may be off the keyboard).
#[must_use]
pub fn note_row(note: &Note, track: &Track) -> i32 {
    pitch_row(track.transpose + note.pitch)
}

/// The MIDI key a note of `track` sounds.
#[must_use]
pub fn note_midi(note: &Note, track: &Track) -> i32 {
    row_midi(note_row(note, track))
}

/// The row of `pitch` semitones from middle C, the track's transposition
/// included (may be off the keyboard).
#[must_use]
pub fn pitch_row(pitch: f64) -> i32 {
    // Saturating: a pitch off the keyboard stays off it.
    (MIDDLE_C + pitch - ROLL_KEY_MIN).round() as i32
}

/// Opacity a note is drawn at: 0.5 to 1 (the velocity bar tells the rest).
fn note_opacity(velocity: f64) -> f64 {
    0.5 + velocity * 0.5
}

/// What the piano roll shows.
#[derive(Debug)]
pub struct RollView<'a> {
    pub(crate) track: &'a Track,
    /// The track's colour (its notes).
    pub(crate) color: Rgb,
    /// The pattern's length, beats.
    pub(crate) beat_count: i32,
    /// First beat shown, and how many beats are across.
    pub(crate) first_beat: i32,
    pub(crate) shown_beats: i32,
    /// Highest row shown.
    pub(crate) top_row: i32,
    /// The selected note (an index in the track's notes).
    pub(crate) selected: Option<usize>,
    /// The cursor: step, row.
    pub(crate) cursor: Option<(i64, i32)>,
    /// The step playing, while playing.
    pub(crate) playhead: Option<i64>,
    /// The tick it is at then.
    pub(crate) played_tick: u32,
    /// Sub-positions of each note.
    pub(crate) subs: Vec<Vec<SubPosition>>,
    /// The zone drawn with Shift+drag.
    pub(crate) zone: Option<RollSpan>,
    /// The loop and the play cursor on the ruler.
    pub(crate) ruler_marks: RulerMarks,
    /// The note setting the lane under the roll shows (an index in
    /// `editors::LANES`).
    pub(crate) lane: usize,
    /// The LFO that moves that setting on the track.
    pub(crate) lane_lfo: Option<LaneLfo>,
}

/// The first step a page shows and the step after its last: `shown_beats`
/// from beat `first_beat` (kept in the pattern), on a grid of `steps_per_beat` steps
/// per beat, ending with the pattern's `beat_count` beats.
fn page_steps(steps_per_beat: i32, first_beat: i32, shown_beats: i32, beat_count: i32) -> (i64, i64) {
    let (steps_per_beat, beat_count) = (i64::from(steps_per_beat.max(1)), beat_count.max(1));
    let start = i64::from(first_beat.clamp(0, beat_count - 1)) * steps_per_beat;
    (start, (start + i64::from(shown_beats) * steps_per_beat).min(i64::from(beat_count) * steps_per_beat))
}

/// A zone of the roll: steps `start_step..end_step`, rows `low_row..=high_row`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollSpan {
    pub(crate) start_step: i64,
    pub(crate) end_step: i64,
    pub(crate) low_row: i32,
    pub(crate) high_row: i32,
}

/// The part of a note the pointer is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteGrip {
    /// A drag moves the note.
    Body,
    /// A drag draws the note out.
    RightEdge,
}

impl RollView<'_> {
    /// Steps in the track.
    #[must_use]
    pub fn total_steps(&self) -> i64 {
        i64::from(self.beat_count) * i64::from(self.track.steps_per_beat())
    }

    /// First step shown, and the step after the last.
    #[must_use]
    pub fn page_steps(&self) -> (i64, i64) {
        page_steps(self.track.steps_per_beat(), self.first_beat, self.shown_beats, self.beat_count)
    }

    /// Whether note `n`, or one of its sub-positions, sounds on `step`: on
    /// each step the engine plays it ([`played_steps`]).
    fn is_sounding(&self, n: usize, step: i64) -> bool {
        let note = &self.track.notes[n];
        let base = absolute_step(note.beat, note.step, self.track.steps_per_beat());
        let subs = self.subs.get(n).map_or(&[][..], Vec::as_slice);
        played_steps(self.track, base, beat_ticks(self.beat_count))
            .into_iter()
            .any(|at| at == step || subs.iter().any(|s| s.step - base + at == step))
    }
}

/// What is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollSpot {
    /// A key of the keyboard: its MIDI note.
    Key(i32),
    /// A cell of the grid: absolute step, row.
    Cell { step: i64, row: i32 },
    /// The scroll bar: a drag scrolls, or zooms at a handle (`Some`).
    ScrollBar(Option<Edge>),
    /// The ruler above the grid: it sets the loop and the play cursor.
    Ruler,
    /// The lane's bars: the absolute step of the cell.
    Lane(i64),
    /// The strip above the lane's bars, which a drag takes to set its height.
    LaneEdge,
}

/// Where the piano roll's parts are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RollLayout {
    scale: Scale,
    /// The title line.
    pub(crate) title: Rect,
    /// The ruler of beats over the grid.
    pub(crate) ruler: Rect,
    pub(crate) keys: Rect,
    pub(crate) grid: Rect,
    /// The beats' scroll bar, under the grid, whose ends zoom.
    pub(crate) bar: Rect,
    /// The lane's bars, under the scroll bar.
    pub(crate) lane: Rect,
    /// The strip above the lane whose drag sets its height.
    pub(crate) lane_edge: Rect,
    /// Width of a step.
    pub(crate) cell: i32,
    pub(crate) row: i32,
}

impl RollLayout {
    /// The piano roll on a `width` × `height` window (`width` without the
    /// track editor), for a track of `steps_per_beat` steps per beat, `shown_beats` across,
    /// with the lane under the scroll bar as tall as `lane` (scale units; `None`:
    /// its default height).
    pub fn new(
        width: i32,
        height: i32,
        scale: Scale,
        status_count: usize,
        (steps_per_beat, shown_beats): (i32, i32),
        lane: Option<i32>,
    ) -> Self {
        let s = scale;
        let margin = ROLL_MARGIN * s;
        let top = frame::body_top(scale);
        let bottom = frame::footer_top(height, scale, status_count) - margin / 2;
        let title = Rect::new(margin, top, (width - 2 * margin).max(0), TITLE_HEIGHT * s);
        let ruler_top = top + RULER_TOP * s;
        let grid_top = ruler_top + RULER_HEIGHT * s;
        let bar_h = BAR_HEIGHT * s;
        let gap = BAR_GAP * s;
        let lane_gap = LANE_GAP * s;
        let wanted = lane.map_or(MIN_LANE, |h| h.clamp(MIN_LANE, MAX_LANE_SET));
        let lane_h = (wanted * s).min((bottom - grid_top - bar_h - gap - lane_gap).max(0));
        let lane_top = bottom - lane_h;
        let bar_top = (lane_top - lane_gap - bar_h).max(grid_top);
        let h = (bar_top - grid_top - gap).max(0);
        let keys = Rect::new(margin, grid_top, KEYS_WIDTH * s, h);
        let grid_x = keys.right();
        let grid_w = (width - margin - grid_x).max(0);
        let cell = (grid_w / (shown_beats.max(1) * steps_per_beat.max(1))).max(1);
        Self {
            scale,
            title,
            ruler: Rect::new(grid_x, ruler_top, grid_w, RULER_HEIGHT * s),
            keys,
            grid: Rect::new(grid_x, grid_top, grid_w, h),
            bar: Rect::new(grid_x, bar_top, grid_w, bar_h),
            lane: Rect::new(grid_x, lane_top, grid_w, lane_h),
            lane_edge: Rect::new(grid_x, lane_top - lane_gap, grid_w, lane_gap),
            cell,
            row: NOTE_HEIGHT * s,
        }
    }

    /// The lane's geometry: a bar per step of the page.
    pub(crate) fn lane_geometry(&self, view: &RollView) -> LaneGeometry {
        self.lane_geometry_at(view.track.steps_per_beat(), view.first_beat, view.shown_beats, view.beat_count)
    }

    /// The lane's geometry for a track of `steps_per_beat` steps per beat, the
    /// `shown_beats` of the `beat_count`-beat pattern from `first_beat`.
    pub(crate) fn lane_geometry_at(
        &self,
        steps_per_beat: i32,
        first_beat: i32,
        shown_beats: i32,
        beat_count: i32,
    ) -> LaneGeometry {
        let steps_per_beat = steps_per_beat.max(1);
        let (start, end) = page_steps(steps_per_beat, first_beat, shown_beats, beat_count);
        LaneGeometry::new(
            self.lane,
            self.lane_edge,
            start,
            (end - start).max(0),
            f64::from(self.cell.max(1)),
            steps_per_beat,
            self.scale,
        )
    }

    /// The list that picks the lane's setting, left of the bars over the
    /// keyboard column, at their foot as in the grid.
    #[must_use]
    pub fn lane_select_rect(&self) -> Rect {
        note_lane::list_rect(self.lane, (self.keys.x, self.keys.w), self.scale)
    }

    /// Rows that fit.
    #[must_use]
    pub fn visible_rows(&self) -> i32 {
        (self.grid.h / self.row).clamp(1, ROLL_KEY_COUNT)
    }

    /// The highest row shown so that `row` is in the middle.
    #[must_use]
    pub fn centered_top(&self, row: i32) -> i32 {
        self.clamp_top(row + self.visible_rows() / 2)
    }

    /// `top` kept so that the keyboard fills the view.
    #[must_use]
    pub fn clamp_top(&self, top: i32) -> i32 {
        top.clamp((self.visible_rows() - 1).min(ROLL_KEY_COUNT - 1), ROLL_KEY_COUNT - 1)
    }

    /// The bar's thumb `(start, len)`: the beats shown, of the pattern's.
    #[must_use]
    pub fn bar_thumb(&self, view: &RollView) -> (i32, i32) {
        let first = view.page_steps().0 / i64::from(view.track.steps_per_beat());
        let min = BAR_MIN_THUMB * self.scale;
        let track = (self.bar.x, self.bar.w);
        let (first, beat_count) = (usize::try_from(first).unwrap_or(0), usize::try_from(view.beat_count).unwrap_or(0));
        scroll_thumb::thumb(track, first, self.shown(view), beat_count, min)
    }

    /// The beats across the grid, the last page's rest left out.
    #[must_use]
    pub fn shown(&self, view: &RollView) -> usize {
        let (start, end) = view.page_steps();
        let steps_per_beat = i64::from(view.track.steps_per_beat());
        usize::try_from((end - start + steps_per_beat - 1) / steps_per_beat).unwrap_or(0).max(1)
    }

    /// The first beat that puts the thumb centred on `x`.
    #[must_use]
    pub fn first_beat_at(&self, view: &RollView, x: i32) -> i32 {
        let min = BAR_MIN_THUMB * self.scale;
        let beat_count = usize::try_from(view.beat_count).unwrap_or(0);
        let first = scroll_thumb::first_at((self.bar.x, self.bar.w), x, self.shown(view), beat_count, min);
        i32::try_from(first).unwrap_or(i32::MAX)
    }

    /// The beat (fractional) the bar's track puts at `x`.
    #[must_use]
    pub fn track_beat(&self, view: &RollView, x: i32) -> f64 {
        f64::from(x - self.bar.x) / f64::from(self.bar.w.max(1)) * f64::from(view.beat_count)
    }

    /// The beat (fractional) the grid puts at `x`.
    #[must_use]
    pub fn beat_under(&self, view: &RollView, x: i32) -> f64 {
        let steps_per_beat = f64::from(view.track.steps_per_beat());
        view.page_steps().0 as f64 / steps_per_beat
            + f64::from(x - self.grid.x) / (f64::from(self.cell) * steps_per_beat)
    }

    fn row_y(&self, top_row: i32, row: i32) -> i32 {
        self.grid.y + (top_row - row) * self.row
    }

    fn step_x(&self, view: &RollView, step: i64) -> i32 {
        let steps_in = i32::try_from(step - view.page_steps().0).unwrap_or(i32::MAX);
        self.grid.x.saturating_add(steps_in.saturating_mul(self.cell))
    }

    /// The lowest row shown.
    fn first_row(&self, view: &RollView) -> i32 {
        (view.top_row - self.visible_rows() + 1).max(0)
    }

    /// The cell of the page nearest to `(x, y)`: step, row (a drag past the
    /// grid stops at its edge).
    #[must_use]
    pub fn nearest_cell(&self, view: &RollView, x: i32, y: i32) -> Option<(i64, i32)> {
        let (start, end) = view.page_steps();
        if end <= start {
            return None;
        }
        let column = i64::from((x - self.grid.x).max(0) / self.cell.max(1)).min(end - start - 1);
        let row = (view.top_row - (y - self.grid.y).max(0) / self.row.max(1)).clamp(self.first_row(view), view.top_row);
        Some((start + column, row))
    }

    fn is_row_shown(&self, view: &RollView, row: i32) -> bool {
        row <= view.top_row && row > view.top_row - self.visible_rows() && (0..ROLL_KEY_COUNT).contains(&row)
    }

    /// Where note `n` of the view's track is drawn, if it is on the page:
    /// from its step, moved by its shift, as wide as it is long (up to the
    /// end of the page).
    #[must_use]
    pub fn note_rect(&self, view: &RollView, n: usize) -> Option<Rect> {
        let note = view.track.notes.get(n)?;
        let step = absolute_step(note.beat, note.step, view.track.steps_per_beat());
        let (start, end) = view.page_steps();
        let row = note_row(note, view.track);
        if step < start || step >= end || !self.is_row_shown(view, row) {
            return None;
        }
        let s = self.scale.px();
        let cell = f64::from(self.cell);
        let x = (self.step_x(view, step) + (note.late_steps() * cell).round() as i32).max(self.grid.x);
        let y = self.row_y(view.top_row, row);
        let right = (x + (note.held_steps() * cell).round() as i32).min(self.step_x(view, end));
        Some(Rect::new(x + s, y + s, (right - x - 2 * s).max(MIN_NOTE_WIDTH * s), self.row - 2 * s))
    }

    /// The note drawn at `(x, y)` (the last one, drawn over the others), and
    /// the part of it the pointer is on.
    #[must_use]
    pub fn note_at(&self, view: &RollView, x: i32, y: i32) -> Option<(usize, NoteGrip)> {
        (0..view.track.notes.len()).rev().find_map(|n| {
            let r = self.note_rect(view, n).filter(|r| r.contains(x, y))?;
            let edge = (NOTE_EDGE * self.scale).min(r.w / 3);
            Some((n, if x >= r.right() - edge { NoteGrip::RightEdge } else { NoteGrip::Body }))
        })
    }

    /// Where `zone` is on the page: its steps and rows shown; `None` when
    /// none of it is.
    #[must_use]
    pub fn zone_rect(&self, view: &RollView, zone: &RollSpan) -> Option<Rect> {
        let (start, end) = view.page_steps();
        let (first, last) = (zone.start_step.max(start), zone.end_step.min(end));
        let (low, high) = (zone.low_row.max(self.first_row(view)), zone.high_row.min(view.top_row));
        (first < last && low <= high).then(|| {
            let (left, right) = (self.step_x(view, first), self.step_x(view, last));
            let (top, bottom) = (self.row_y(view.top_row, high), self.row_y(view.top_row, low) + self.row);
            Rect::new(left, top, right - left, bottom - top)
        })
    }

    /// The ruler's beats and steps: where the grid puts them.
    #[must_use]
    pub fn pattern_ruler(&self, view: &RollView) -> PatternRuler {
        let steps_per_beat = view.track.steps_per_beat();
        let first_beat = view.page_steps().0 as f64 / f64::from(steps_per_beat);
        PatternRuler::new(self.ruler, (first_beat, f64::from(self.cell * steps_per_beat)), steps_per_beat, self.scale)
    }

    /// What is at `(x, y)`.
    #[must_use]
    pub fn spot_at(&self, view: &RollView, x: i32, y: i32) -> Option<RollSpot> {
        if self.ruler.contains(x, y) {
            return Some(RollSpot::Ruler);
        }
        if self.lane_edge.contains(x, y) {
            return Some(RollSpot::LaneEdge);
        }
        if let Some(step) = self.lane_geometry(view).step_at(x, y) {
            return Some(RollSpot::Lane(step));
        }
        if self.bar.contains(x, y) {
            let handle = scroll_thumb::ZOOM_HANDLE * self.scale;
            return Some(RollSpot::ScrollBar(scroll_thumb::handle_at(x, self.bar_thumb(view), handle)));
        }
        if y < self.grid.y || y >= self.grid.bottom() {
            return None;
        }
        let row = view.top_row - (y - self.grid.y) / self.row;
        if !(0..ROLL_KEY_COUNT).contains(&row) {
            return None;
        }
        if self.keys.contains(x, y) {
            return Some(RollSpot::Key(row_midi(row)));
        }
        if x < self.grid.x {
            return None;
        }
        let (start, end) = view.page_steps();
        let step = start + i64::from((x - self.grid.x) / self.cell);
        (step < end).then_some(RollSpot::Cell { step, row })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;

    fn library() -> Library {
        Library::parse(
            r#"{"patterns":[{"beatCount":6,"tracks":[{"name":"BASS","pitch":-12,"beatCount":6,"loopLength":20,
                "notes":[{"beat":0,"pitch":0},{"beat":1,"step":2,"pitch":7,"velocity":0.3,"prob":0.5},
                         {"beat":4,"pitch":0,"retriggerCount":3,"rate":4}]}]}]}"#,
        )
        .unwrap()
        .0
    }

    fn view(track: &Track, first_beat: i32, top_row: i32) -> RollView<'_> {
        RollView {
            track,
            color: theme::TrackColor::of(&track.name).color(),
            beat_count: 6,
            first_beat,
            shown_beats: 4,
            top_row,
            selected: Some(1),
            cursor: Some((3, 40)),
            playhead: Some(16),
            played_tick: 4 * ordrumbox_core::steps::TICK,
            ruler_marks: RulerMarks::default(),
            subs: vec![Vec::new(); 3],
            zone: Some(RollSpan { start_step: 2, end_step: 20, low_row: 30, high_row: 44 }),
            lane: 0,
            lane_lfo: None,
        }
    }

    #[test]
    fn spots_match_the_drawing() {
        let library = library();
        let track = &library.patterns[0].tracks[0];
        let layout = RollLayout::new(1100, 680, Scale::ONE, 0, (4, 4), None);
        // Track BASS is an octave down: its C is MIDI 48, row 36.
        let row = note_row(&track.notes[0], track);
        assert_eq!(row, 36);
        let top = layout.centered_top(row);
        let v = view(track, 0, top);
        assert_eq!(v.page_steps(), (0, 16));
        let r = layout.note_rect(&v, 0).unwrap();
        assert_eq!(layout.spot_at(&v, r.x + 2, r.y + 2), Some(RollSpot::Cell { step: 0, row: 36 }));
        let r = layout.note_rect(&v, 1).unwrap();
        assert_eq!(layout.spot_at(&v, r.x + 2, r.y + 2), Some(RollSpot::Cell { step: 6, row: 43 }));
        assert_eq!(layout.spot_at(&v, layout.keys.x + 2, r.y + 2), Some(RollSpot::Key(row_midi(43))));
        // Note 2 (beat 4) is on page 2.
        assert!(layout.note_rect(&v, 2).is_none());
        let v2 = view(track, 4, top);
        assert_eq!(v2.page_steps(), (16, 24));
        let r = layout.note_rect(&v2, 2).unwrap();
        assert_eq!(layout.spot_at(&v2, r.x + 2, r.y + 2), Some(RollSpot::Cell { step: 16, row: 36 }));
        // A drag past the grid stops at the page's last step and the lowest row shown.
        let lowest = layout.first_row(&v2);
        assert_eq!(layout.nearest_cell(&v2, 5000, 5000), Some((23, lowest)));
        assert_eq!(layout.nearest_cell(&v2, 0, 0), Some((16, top)));
        // Past the last step of a short page: nothing.
        assert_eq!(layout.spot_at(&v2, layout.grid.x + 8 * layout.cell + 2, r.y + 2), None);
        // The bar: the thumb under the last beats, its ends the handles.
        let (start, len) = layout.bar_thumb(&v2);
        let y = layout.bar.y + 2;
        assert_eq!(layout.spot_at(&v2, start + len / 2, y), Some(RollSpot::ScrollBar(None)));
        assert_eq!(layout.spot_at(&v2, start + len - 1, y), Some(RollSpot::ScrollBar(Some(Edge::End))));
        assert!(start + len <= layout.bar.right());
    }

    #[test]
    fn scroll_stays_on_the_keyboard() {
        let layout = RollLayout::new(1100, 680, Scale::ONE, 0, (4, 4), None);
        let rows = layout.visible_rows();
        assert!(rows < ROLL_KEY_COUNT);
        assert_eq!(layout.centered_top(0), rows - 1);
        assert_eq!(layout.centered_top(96), 96);
        assert_eq!(layout.centered_top(48), 48 + rows / 2);
    }

    #[test]
    fn sounding_notes_follow_the_loop() {
        let library = library();
        let track = &library.patterns[0].tracks[0];
        let v = view(track, 0, 60);
        // Loop at step 20 of a 24-step pass: step 20 plays step 0 again; note 2
        // (step 16) once, its next loop (36) past the pass.
        assert!(v.is_sounding(0, 20) && v.is_sounding(2, 16) && !v.is_sounding(2, 36) && !v.is_sounding(1, 20));
    }

    /// The steps where the roll lights `track`'s first note in a pass of `beat_count` beats.
    fn lit_steps(track: &Track, beat_count: i32) -> Vec<i64> {
        let v = RollView { beat_count, subs: vec![Vec::new(); track.notes.len()], ..view(track, 0, 60) };
        (0..v.total_steps()).filter(|&step| v.is_sounding(0, step)).collect()
    }

    #[test]
    fn the_lit_notes_are_the_played_ones() {
        let note = |beat| Note { beat, ..Note::default() };
        // A track of 3 beats in a pattern of 4, no loop point: it starts over at step 12.
        let short = Track { beat_count: 3, steps_per_beat: 4, notes: vec![note(0)], ..Track::default() };
        assert_eq!(lit_steps(&short, 4), [0, 12]);
        // A loop length of 0 plays the whole track, once in a pass as long.
        let unset = Track { loop_steps: Some(0), ..short.clone() };
        assert_eq!(lit_steps(&Track { beat_count: 4, ..unset }, 4), [0]);
        // A loop of 2 beats in a pattern of 4: twice.
        let two = Track { beat_count: 4, loop_steps: Some(8), ..short.clone() };
        assert_eq!(lit_steps(&two, 4), [0, 8]);
        // A note past the loop point plays once, and is lit once.
        let past = Track { notes: vec![note(3)], ..two };
        assert_eq!(lit_steps(&past, 4), [12]);
    }

    #[test]
    fn draws_without_panicking_at_any_size() {
        let library = library();
        let track = &library.patterns[0].tracks[0];
        for (w, h) in [(1, 1), (40, 30), (1100, 680)] {
            let mut pixels = vec![0; w * h];
            let mut canvas = Canvas::new(&mut pixels, w, h);
            let layout = RollLayout::new(w as i32, h as i32, Scale::ONE, 1, (4, 4), None);
            for first_beat in [0, 4] {
                draw(&mut canvas, &view(track, first_beat, layout.centered_top(40)), &layout);
            }
        }
    }
}
