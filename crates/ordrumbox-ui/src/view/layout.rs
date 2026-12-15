//! Where everything sits: the grid, the header, the body and what is under the mouse.

use super::{BEATS_PER_PAGE, BeatWindow, LABEL_CHARS, MIN_STEP_WIDTH, PAGE_BEATS, PAGE_STEPS_PER_BEAT, VOLUME_WIDTH};
use crate::canvas::text_width;
use crate::editors;
use crate::font;
use crate::frame::{body_top, footer_top, margin};
use crate::panel::{Rect, row_at};
use crate::pattern_ruler::PatternRuler;
use crate::scale::Scale;
use crate::scroll_thumb::{self, BarSpot};
use ordrumbox_core::num::non_negative;
use ordrumbox_core::{Pattern, Track};
use ordrumbox_logic::block::{BEAT_UNITS, Zone};

mod lane;
mod rows;
use lane::LANE_GAP;
pub use lane::{LANE_LIST_HEIGHT, MAX_LANE, MAX_LANE_SET, MIN_LANE};

/// What is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Mute(usize),
    Solo(usize),
    /// The auto-mode switch of a track, under its mute box.
    Auto(usize),
    /// The lock switch of a track, under its solo box.
    Lock(usize),
    Name(usize),
    Cell {
        track: usize,
        beat: i32,
        step: i32,
    },
    /// The button under the track list that adds a track.
    AddTrack,
}

/// The tallest a track row gets, at scale 1: rows share the grid's height up
/// to this, so a tall window gives bigger cells rather than an empty area.
pub(super) const MAX_ROW: i32 = 56;
/// Height of the add-track button under the rows, and the gap above it, per scale unit.
pub(super) const ADD_TRACK_HEIGHT: i32 = 14;
pub(super) const ADD_TRACK_GAP: i32 = 4;
/// Height of the beat ruler above the rows, per scale unit.
pub(super) const RULER_HEIGHT: i32 = 12;
/// The add-track button's label.
pub(super) const ADD_TRACK_LABEL: &str = "+ NEW TRACK";
/// The shortest thumb of the grid's scroll bar, per scale unit: room for its two handles and a grip.
const BAR_MIN_THUMB: i32 = 3 * scroll_thumb::ZOOM_HANDLE;
/// The left edge of the grid's steps; and the name's, the volume slider's.
/// The switch boxes get the room of the biggest, whatever the rows' height,
/// so the columns never move with the track count.
pub(super) fn grid_columns(left: i32, scale: Scale) -> (i32, i32, i32) {
    let name_x = left + 2 * (MAX_BOX + BOX_GAP) * scale + 4 * scale;
    let volume_x = name_x + text_width(&"W".repeat(LABEL_CHARS), scale) + 6 * scale;
    (name_x, volume_x, volume_x + VOLUME_WIDTH * scale + 8 * scale)
}

/// The beats a page of the grid shows in a main editor `width` wide: the
/// most of [`PAGE_BEATS`] whose steps keep [`MIN_STEP_WIDTH`], else
/// [`BEATS_PER_PAGE`]. The widest boxes are reckoned with, so that the
/// count depends on the window only.
#[must_use]
pub fn page_beats(width: i32, scale: Scale) -> i32 {
    let margin = margin(scale);
    let (_, _, grid_left) = grid_columns(margin, scale);
    let grid_width = width - margin - grid_left;
    let fits = |beats: i32| grid_width >= beats * PAGE_STEPS_PER_BEAT * MIN_STEP_WIDTH * scale;
    PAGE_BEATS.into_iter().find(|&beats| fits(beats)).unwrap_or(BEATS_PER_PAGE)
}

/// The biggest switch box of a track (mute, solo, auto, lock), per scale unit.
pub(super) const MAX_BOX: i32 = 14;
/// The room between two switch boxes of a track, across and down, per scale unit.
const BOX_GAP: i32 = 3;

/// The four switch boxes left of a track's name: mute and solo, and under
/// them auto and lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackBox {
    Mute,
    Solo,
    Auto,
    Lock,
}

impl TrackBox {
    pub const ALL: [Self; 4] = [Self::Mute, Self::Solo, Self::Auto, Self::Lock];

    /// Its column (0 left) and line (0 top) in the block of four.
    const fn place(self) -> (i32, i32) {
        match self {
            Self::Mute => (0, 0),
            Self::Solo => (1, 0),
            Self::Auto => (0, 1),
            Self::Lock => (1, 1),
        }
    }

    /// What it shows: a letter only where that letter is the key of the box
    /// (M, S), a symbol where the box has no key.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mute => "M",
            Self::Solo => "S",
            Self::Auto => font::AUTO_MODE,
            Self::Lock => font::LOCKED,
        }
    }

    /// The spot it is on track `track`.
    const fn spot(self, track: usize) -> Spot {
        match self {
            Self::Mute => Spot::Mute(track),
            Self::Solo => Spot::Solo(track),
            Self::Auto => Spot::Auto(track),
            Self::Lock => Spot::Lock(track),
        }
    }
}

/// Where the track rows are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub(super) scale: Scale,
    /// Top of the first row, height of a row, bottom of the grid area.
    pub(super) top: i32,
    pub(super) row: i32,
    pub(super) bottom: i32,
    pub(super) left: i32,
    pub(super) box_size: i32,
    pub(super) name_x: i32,
    /// The volume slider after the name.
    pub(super) volume_x: i32,
    pub(super) grid_left: i32,
    pub(super) grid_width: i32,
    pub(super) beats: i32,
    /// First beat shown.
    pub(super) start_beat: i32,
    /// The pattern's beats, the scroll bar's track.
    pub(super) total_beats: i32,
    pub(super) tracks: usize,
    /// The first track shown, of the pattern's `total_tracks`.
    pub(super) first_track: usize,
    pub(super) total_tracks: usize,
    /// Top of the lane's bars under the rows, the track name's top or higher.
    pub(super) lane_top: i32,
    /// Bottom of the lane's bars and of its list, `bottom` at the lowest.
    pub(super) lane_bottom: i32,
}

/// The room between the main editor and the note editor under it, per scale unit.
pub(super) const NOTE_GAP: i32 = 14;

/// The width of the track editor, at scale 1 (half the window at most): the
/// label column and four knob slots, the FX and LFO strips' widest row.
pub const TRACK_EDITOR_WIDTH: i32 = 310;

/// The height the track editor takes at most, at scale 1: the Sound tab (its
/// voice, its sample, the synth cartridge and the BASS panel's two rows of knobs), under the sample bar (kept
/// even without a sample), with the title bands of its two cards. The note editor is under the grid and the piano roll, not
/// here. A test checks that every tab fits in it.
pub const TRACK_EDITOR_HEIGHT: i32 = 614;

/// The pixels the track editor's rows add up to beyond `TRACK_EDITOR_HEIGHT *
/// scale` at a scale of an odd number of quarters (×1.25, ×1.75…): each row
/// is rounded to the pixel on its own. A test checks every scale up to
/// [`Scale::MAX`].
pub(super) const TRACK_EDITOR_ROUNDING: i32 = 9;

/// The width (at scale 1) the editors under the header are laid out for: the
/// synth editor's cards in five rows, the track editor's tabs. The smallest
/// window is this wide even where the header and the live bar are narrower.
const EDITORS_WIDTH: i32 = 1280;

/// The footer status lines the smallest window leaves room for.
pub(super) const MIN_STATUS_LINES: usize = 1;

/// The track rows the grid has room for without the track editor, at their
/// smallest: a compact window (the grid alone) still shows
/// a full drum pattern.
pub(super) const COMPACT_ROWS: i32 = 16;

/// The smallest row the grid draws, per scale unit.
pub(super) const MIN_ROW: i32 = 10;

/// The height the grid takes at least without the track editor: the ruler,
/// [`COMPACT_ROWS`] rows, the add-track button and the lane, each rounded to
/// the pixel as [`Layout::new`] rounds it.
pub(super) fn compact_grid_height(scale: Scale) -> i32 {
    let rows = COMPACT_ROWS * (MIN_ROW * scale);
    RULER_HEIGHT * scale + rows + (ADD_TRACK_GAP + ADD_TRACK_HEIGHT + LANE_GAP) * scale + MIN_LANE * scale
}

/// What the window shows that sets the room the layout needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// The track editor down the right edge.
    pub track_editor: bool,
    /// The main editor is the grid (another one keeps the track editor's height).
    pub grid: bool,
    /// The note editor under the grid.
    pub note_editor: bool,
}

impl Shown {
    /// Everything, the tallest state.
    #[must_use]
    pub const fn all() -> Self {
        Self { track_editor: true, grid: true, note_editor: true }
    }

    /// The compact view: the grid alone.
    #[must_use]
    pub const fn grid_alone() -> Self {
        Self { track_editor: false, grid: true, note_editor: false }
    }
}

/// The smallest window, in physical pixels, that the layout fits at `scale`
/// with what `shown` shows: the header's controls across; down, the header,
/// the tallest track editor or the synth editor with every card (or, the
/// grid without the track editor, the grid and its note editor) and a footer
/// of one status line.
pub fn min_window_size(scale: Scale, shown: Shown) -> (i32, i32) {
    let header = super::header::header_controls(scale).width(scale);
    let width = header.max(super::live_bar::live_bar(0, 0, scale).width(scale)).max(EDITORS_WIDTH * scale);
    // `Body::new` places the editors' bottom at a fixed distance above the
    // window's bottom edge: at a height of 0 it is minus that distance.
    let below = -Body::new(0, 0, scale, 0, MIN_STATUS_LINES, false).main_bottom;
    let main = if shown.track_editor || !shown.grid {
        let rounding = if scale.quarters() % 2 == 1 { TRACK_EDITOR_ROUNDING } else { 0 };
        (TRACK_EDITOR_HEIGHT * scale + rounding).max(crate::synth_view::MIN_HEIGHT * scale)
    } else {
        let note = if shown.note_editor { editors::note_strip_height(scale) + NOTE_GAP * scale } else { 0 };
        compact_grid_height(scale) + note
    };
    (width, body_top(scale) + main + below)
}

/// How the window is split: one main editor (grid, piano roll, song, synth,
/// mixer or the kit editor) in the top-left, under the grid and the piano
/// roll the note editor, the track editor down the right edge (shown or hidden).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Body {
    /// The main editor's width (the window minus the track editor).
    pub main_w: i32,
    /// The height to hand the main-editor layouts (grid, roll, song, synth,
    /// kit). They place their bottom edge at `footer_top(height, …)`, so this
    /// is the height whose `footer_top` lands just above the editors' bottom
    /// — `height - margin/2` — not the region's literal height.
    pub editor_h: i32,
    /// The real bottom edge (y) shared by the main editor (its note editor
    /// included) and the track editor.
    pub main_bottom: i32,
    /// The note editor, under the main editor and as wide (0 high: none).
    pub note: Rect,
    /// Where the panels' metal ends, on the footer ([`frame::panels_bottom`]).
    pub panels_bottom: i32,
}

impl Body {
    /// The split of a `width` × `height` window at `scale`, `right` pixels
    /// wide on the right for the track editor, with `status_count` footer
    /// lines; `note`: with the note editor under the main editor (the
    /// grid's, the piano roll's).
    pub fn new(width: i32, height: i32, scale: Scale, right: i32, status_count: usize, note: bool) -> Self {
        let margin = margin(scale);
        let main_bottom = footer_top(height, scale, status_count) - margin;
        let main_w = (width - right).max(1);
        // The note editor's card reaches a few pixels around it, as the
        // track editor's do: the room above it keeps them apart.
        let note_h = if note { editors::note_strip_height(scale) } else { 0 };
        let above_note = if note { NOTE_GAP * scale } else { 0 };
        let note_top = main_bottom - note_h;
        Self {
            main_w,
            editor_h: height - margin / 2 - note_h - above_note,
            main_bottom,
            note: Rect::new(margin, note_top, (main_w - 2 * margin).max(1), note_h),
            panels_bottom: crate::frame::panels_bottom(height, scale, status_count),
        }
    }
}

impl Layout {
    /// The rows of `pattern` on a `width` × `height` screen, with
    /// `status_count` message lines in the footer.
    pub fn new(
        width: i32,
        height: i32,
        scale: Scale,
        pattern: &Pattern,
        status_count: usize,
        window: BeatWindow,
        lane: Option<i32>,
    ) -> Self {
        let margin = margin(scale);
        let top = body_top(scale) + RULER_HEIGHT * scale;
        let bottom = footer_top(height, scale, status_count) - margin / 2;
        let tracks = pattern.tracks.len();
        // The rows share the height left above the add-track button and the
        // lane, which hangs under them: its bars take what the rows leave, up
        // to MAX_LANE (or the height set), the rest stays empty under it. The
        // list of settings stays at its foot, the track's name above it; the
        // lane is never shorter than the two.
        let list_top = bottom - MIN_LANE * scale;
        let fixed = (ADD_TRACK_HEIGHT + ADD_TRACK_GAP + LANE_GAP) * scale;
        // A lane set by the user (`lane`, in scale units) is as tall as it
        // asks, within what leaves the rows their smallest size.
        let row_count = i32::try_from(tracks).unwrap_or(i32::MAX);
        let tallest = (bottom - top - fixed - row_count.max(1).saturating_mul(MIN_ROW * scale)).max(MIN_LANE * scale);
        let set_height = lane.map(|h| (h.clamp(MIN_LANE, MAX_LANE_SET) * scale).min(tallest));
        let lane_edge = set_height.map_or(list_top, |h| bottom - h);
        let rows_h = lane_edge - top - fixed;
        let row = (rows_h / row_count.max(1)).clamp(MIN_ROW * scale, MAX_ROW * scale);
        // Two boxes down the row, a pixel of room above and below them.
        let box_size = ((row - (BOX_GAP + 2) * scale) / 2).clamp(3 * scale, MAX_BOX * scale);
        let left = margin;
        let (name_x, volume_x, grid_left) = grid_columns(left, scale);
        let total_beats = pattern.beat_count();
        let shown_beats = window.shown(page_beats(width, scale), total_beats);
        let start_beat = window.first().clamp(0, total_beats - 1);
        let beats = (total_beats - start_beat).clamp(1, shown_beats);
        let shown_rows = (rows_h.max(0) / row.max(1)).min(row_count);
        let shown = non_negative(shown_rows);
        let under_rows = top + shown_rows * row + fixed;
        let lane_top = under_rows.min(list_top);
        let lane_h = set_height.unwrap_or(MAX_LANE * scale).max(MIN_LANE * scale);
        let lane_bottom = (lane_top + lane_h).min(bottom);
        Self {
            scale,
            top,
            row,
            bottom,
            left,
            box_size,
            name_x,
            volume_x,
            grid_left,
            grid_width: (width - margin - grid_left).max(1),
            beats,
            start_beat,
            total_beats,
            tracks: shown,
            first_track: 0,
            total_tracks: tracks,
            lane_top,
            lane_bottom,
        }
    }

    /// First beat shown.
    #[must_use]
    pub const fn start_beat(&self) -> i32 {
        self.start_beat
    }

    /// The beats the grid shows: a page, fewer at the end of the pattern.
    #[must_use]
    pub const fn beats(&self) -> i32 {
        self.beats
    }

    /// The pattern's beats.
    #[must_use]
    pub const fn total_beats(&self) -> i32 {
        self.total_beats
    }

    /// The steps' area: the ruler and the rows' width, down to the lane's foot.
    #[must_use]
    pub fn beats_area(&self) -> Rect {
        let top = self.top - RULER_HEIGHT * self.scale;
        Rect::new(self.grid_left, top, self.grid_width, self.lane_bottom - top)
    }

    /// The ruler's beats and steps (those of a track of `steps_per_beat`),
    /// above the rows.
    #[must_use]
    pub fn ruler(&self, steps_per_beat: i32) -> PatternRuler {
        let rect =
            Rect::new(self.grid_left, self.top - RULER_HEIGHT * self.scale, self.grid_width, RULER_HEIGHT * self.scale);
        PatternRuler::new(rect, (f64::from(self.start_beat), self.beat_width()), steps_per_beat, self.scale)
    }

    /// The grid's scroll bar, on the add-track button's row, as wide as the steps.
    #[must_use]
    pub fn scroll_bar(&self) -> Rect {
        let button = self.add_track_rect();
        Rect::new(self.grid_left, button.y, self.grid_width, button.h)
    }

    /// The bar's track: where its thumb slides, along x.
    #[must_use]
    pub fn bar_track(&self) -> (i32, i32) {
        (self.grid_left, self.grid_width)
    }

    /// The bar's thumb `(start, len)`: the beats shown, of the pattern's.
    #[must_use]
    pub fn bar_thumb(&self) -> (i32, i32) {
        let (first, shown, total) = (self.start_beat, self.beats, self.total_beats);
        let [first, shown, total] = [first, shown, total].map(non_negative);
        scroll_thumb::thumb(self.bar_track(), first, shown, total, BAR_MIN_THUMB * self.scale)
    }

    /// The first beat that puts the thumb centred on `x`.
    #[must_use]
    pub fn first_beat_at(&self, x: i32) -> i32 {
        let (shown, total) = (non_negative(self.beats), non_negative(self.total_beats));
        let first = scroll_thumb::first_at(self.bar_track(), x, shown, total, BAR_MIN_THUMB * self.scale);
        i32::try_from(first).unwrap_or(i32::MAX)
    }

    /// The beat (fractional) the bar's track puts at `x`.
    #[must_use]
    pub fn track_beat(&self, x: i32) -> f64 {
        let (start, len) = self.bar_track();
        f64::from(x - start) / f64::from(len.max(1)) * f64::from(self.total_beats)
    }

    /// The beat (fractional) the steps put at `x`.
    #[must_use]
    pub fn beat_under(&self, x: i32) -> f64 {
        f64::from(self.start_beat) + f64::from(x - self.grid_left) / self.beat_width()
    }

    /// What of the scroll bar is at `(x, y)`, `None` off it.
    #[must_use]
    pub fn bar_at(&self, x: i32, y: i32) -> Option<BarSpot> {
        self.scroll_bar()
            .contains(x, y)
            .then(|| scroll_thumb::bar_spot(x, self.bar_thumb(), scroll_thumb::ZOOM_HANDLE * self.scale))
    }

    /// The top of row `track` (above the window when scrolled past).
    pub(crate) fn row_top(&self, track: usize) -> i32 {
        let index = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        self.top + index(track).saturating_sub(index(self.first_track)).saturating_mul(self.row)
    }

    /// The cell of a step of track `track` (`track_data` gives its steps per
    /// beat); `None` when its beat is off the page.
    #[must_use]
    pub fn cell_rect(&self, track: usize, beat: i32, step: i32, track_data: &Track) -> Option<Rect> {
        let spb = track_data.steps_per_beat();
        let local_beat = beat - self.start_beat;
        if local_beat < 0 || local_beat >= self.beats {
            return None;
        }
        let at = i64::from(local_beat) * i64::from(spb) + i64::from(step);
        let x = self.step_x(at, spb);
        Some(Rect::new(x, self.row_top(track), self.step_x(at + 1, spb) - x, self.row))
    }

    /// Where `zone` is on the page: the rows shown and its time; `None` when
    /// none of it is.
    #[must_use]
    pub fn zone_rect(&self, zone: &Zone) -> Option<Rect> {
        let rows = self.rows();
        let (first, end) = (zone.first_track.max(rows.start), (zone.last_track + 1).min(rows.end));
        let (left, right) = (self.units_x(zone.start_units), self.units_x(zone.end_units));
        (first < end && left < right).then(|| {
            let top = self.row_top(first);
            Rect::new(left, top, right - left, self.row_top(end) - top - self.scale.px())
        })
    }

    /// The x of a time in units ([`BEAT_UNITS`] a beat), kept on the page.
    pub(super) fn units_x(&self, units: i64) -> i32 {
        let page = (units - i64::from(self.start_beat) * BEAT_UNITS).clamp(0, i64::from(self.beats) * BEAT_UNITS);
        self.grid_left + (page as f64 * self.beat_width() / BEAT_UNITS as f64) as i32
    }

    /// The step under `(x, y)`, or the nearest of the page when it is off
    /// the steps: track, beat and step. A drag that leaves the grid ends on
    /// its edge.
    #[must_use]
    pub fn nearest_cell(&self, pattern: &Pattern, x: i32, y: i32) -> Option<(usize, i32, i32)> {
        let rows = i32::try_from(self.tracks.min(pattern.tracks.len())).ok().filter(|&r| r > 0)?;
        let y = y.clamp(self.top, self.top + rows * self.row - 1);
        let x = x.clamp(self.grid_left, self.grid_left + self.grid_width - 1);
        match self.spot_at(pattern, x, y)? {
            Spot::Cell { track, beat, step } => Some((track, beat, step)),
            Spot::Mute(_) | Spot::Solo(_) | Spot::Auto(_) | Spot::Lock(_) | Spot::Name(_) | Spot::AddTrack => None,
        }
    }

    /// Tracks shown.
    pub fn tracks(&self) -> usize {
        self.tracks
    }

    /// The row a track dragged to `y` takes: the one under it, else the
    /// first or the last shown.
    pub fn drop_row(&self, y: i32) -> usize {
        let row = (y - self.top).max(0) / self.row.max(1);
        self.first_track + usize::try_from(row).unwrap_or(0).min(self.tracks.saturating_sub(1))
    }

    /// The add-track button, under the last row shown, as wide as the
    /// columns before the steps.
    pub fn add_track_rect(&self) -> Rect {
        let y = self.row_top(self.rows().end) + ADD_TRACK_GAP * self.scale;
        let w = self.volume_x + VOLUME_WIDTH * self.scale - self.left;
        Rect::new(self.left, y, w, ADD_TRACK_HEIGHT * self.scale)
    }

    /// The name (and sound) of row `track`.
    pub fn name_rect(&self, track: usize) -> Rect {
        Rect::new(self.name_x, self.row_top(track), self.volume_x - self.name_x, self.row)
    }

    /// The volume slider of row `track`.
    pub fn volume_rect(&self, track: usize) -> Rect {
        let h = self.row.min(14 * self.scale);
        Rect::new(self.volume_x, self.row_top(track) + (self.row - h) / 2, VOLUME_WIDTH * self.scale, h)
    }

    /// The width of a beat on the grid, px.
    pub(super) fn beat_width(&self) -> f64 {
        f64::from(self.grid_width) / f64::from(self.beats)
    }

    /// Switch box `b` of row `track`, the block of four centred down the row.
    pub(super) fn box_rect(&self, track: usize, b: TrackBox) -> Rect {
        let pitch = self.box_size + BOX_GAP * self.scale;
        let top = self.row_top(track) + (self.row - self.box_size - pitch) / 2;
        let (column, line) = b.place();
        Rect::new(self.left + column * pitch, top + line * pitch, self.box_size, self.box_size)
    }

    /// Left edge of `step` (from the track start) at `spb` steps per beat.
    pub(super) fn step_x(&self, step: i64, spb: i32) -> i32 {
        self.grid_left + (step as f64 * self.beat_width() / f64::from(spb)) as i32
    }

    /// Left edge of beat `beat` of the page (0 is its first beat).
    pub(super) fn beat_x(&self, beat: i32) -> i32 {
        self.step_x(i64::from(beat), 1)
    }

    /// What is at `(x, y)`.
    pub fn spot_at(&self, pattern: &Pattern, x: i32, y: i32) -> Option<Spot> {
        if y < self.top || x < self.left {
            return None;
        }
        if self.add_track_rect().contains(x, y) {
            return Some(Spot::AddTrack);
        }
        let track = self.first_track + row_at(y, self.top, self.row).filter(|&t| t < self.tracks)?;
        if let Some(b) = TrackBox::ALL.into_iter().find(|&b| self.box_rect(track, b).contains(x, y)) {
            return Some(b.spot(track));
        }
        if x < self.grid_left {
            return (x >= self.name_x && x < self.volume_x).then_some(Spot::Name(track));
        }
        let spb = pattern.tracks.get(track)?.steps_per_beat();
        // The step whose cell holds `x`: the cast drops the fraction.
        let step = ((f64::from(x - self.grid_left) * f64::from(spb)) / self.beat_width()) as i32;
        let steps = self.beats.saturating_mul(spb);
        (step < steps).then(|| Spot::Cell { track, beat: self.start_beat + step / spb, step: step % spb })
    }
}
