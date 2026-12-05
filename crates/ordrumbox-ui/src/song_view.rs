//! The song panel, in the place of the grid: the song
//! across the whole width — laid out like a DAW arrangement view: a ruler of measures along X, one row per
//! pattern the song uses (named in a frozen first column), each clip a
//! rectangle over its measures, the cursor —, and under it the strip of the
//! song's description (its widgets are panel items).
//!
//! [`SongLayout`] places everything; drawing and mouse spot-testing both use it.

use crate::scale::Scale;
use crate::scroll_thumb::{self, Edge};
use ordrumbox_core::song::measures_for_pattern;
use ordrumbox_core::{Pattern, RowSwitch, Song, SongClip};

use crate::canvas::{Canvas, Rgb, fit, text_width};
use crate::frame;
use crate::panel::{MENU_MARK, Rect, row_at};
use crate::theme;

/// The grid geometry, in px per scale unit. The frozen column is wide
/// enough for a 16-character pattern name (8 px a glyph), its 6 px margin and
/// the row's mute and solo.
pub const LABEL_WIDTH: i32 = 162;
const ROW_HEIGHT: i32 = 22;
const HEADER_HEIGHT: i32 = 18;
/// Gap a clip leaves to its neighbours (1 px on each side).
const CLIP_INSET: i32 = 2;
/// Thickness of the song's rows' scroll bar.
const GRID_BAR: i32 = 8;
/// Thickness of the measures' scroll bar, whose thumb's ends zoom (`zoom.rs`).
const MEASURE_BAR: i32 = 14;
/// How far (scale units) inside a clip's right edge a press takes the edge.
const CLIP_EDGE: i32 = 6;
/// Shortest thumb of a scroll bar.
const MIN_THUMB: i32 = 12;
/// Height of the strip under the song: a line of text.
const STRIP_HEIGHT: i32 = 20;
/// Gap between the song and the strip.
const GAP: i32 = 8;

fn cell_color() -> Rgb {
    theme::panel_2()
}
fn major_color() -> Rgb {
    theme::cell_beat()
}
fn line_color() -> Rgb {
    theme::line()
}
const ACCENT: Rgb = theme::ACCENT;
const ORPHAN: Rgb = theme::ALERT;
/// The song cursor: where it plays, else where it will start.
const CURSOR: Rgb = theme::LIVE;
const CURSOR_IDLE: Rgb = theme::FOCUS;

/// One row of the song: a pattern it uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    /// Its pattern is no longer in the library (the row stays, so the
    /// song does not hide part of itself).
    pub orphan: bool,
    /// Measures its pattern lasts: what a clip of it repeats every.
    pub repeat_measures: f64,
}

/// The patterns `song` uses, in the order of its rows (those it does not
/// name after them, in library order), then the missing ones.
pub fn rows(song: &Song, patterns: &[Pattern]) -> Vec<Row> {
    let used = |id: &str| song.clips.iter().any(|c| c.pattern_id == id);
    let mut rows: Vec<Row> = patterns
        .iter()
        .filter(|p| !p.id.is_empty() && used(&p.id))
        .map(|p| Row {
            id: p.id.clone(),
            name: p.display_name().to_owned(),
            orphan: false,
            repeat_measures: measures_for_pattern(p.beat_count),
        })
        .collect();
    // A stable sort: the rows the song does not name keep the library's order.
    rows.sort_by_key(|row| song.row_order.iter().position(|id| *id == row.id).unwrap_or(usize::MAX));
    for clip in &song.clips {
        if !rows.iter().any(|r| r.id == clip.pattern_id) {
            rows.push(Row {
                id: clip.pattern_id.clone(),
                name: clip.pattern_id.clone(),
                orphan: true,
                repeat_measures: 1.0,
            });
        }
    }
    rows
}

/// What the song panel shows.
#[derive(Debug)]
pub struct SongView<'a> {
    pub song: Option<&'a Song>,
    pub rows: &'a [Row],
    /// The cursor, in measures: where the song plays, else where it starts.
    pub cursor: f64,
    pub playing: bool,
    /// First measure and first row shown.
    pub scroll: (u32, usize),
    /// The clips being dragged, and the measure each would start at.
    pub dragged_clips: Vec<(usize, u32)>,
    /// A clip whose right edge is dragged, and the length it would take.
    pub resized_clip: Option<(usize, f64)>,
    /// A row being dragged by its name, and the row it would take.
    pub row_drop: Option<(usize, usize)>,
    /// Measures shown past the end of the song, to drop on.
    pub room: u32,
    /// The steps of the song's loop, `first..end`, on or off.
    pub loop_region: Option<(u32, u32)>,
    /// The loop plays (off, it is drawn dim).
    pub is_loop_on: bool,
    /// How wide a measure is drawn.
    pub zoom: MeasureZoom,
    /// For each automation lane, whether a control took it back: drawn dim,
    /// with a badge that re-enables it.
    pub taken_back: Vec<bool>,
    /// The clips selected: drawn with an outline.
    pub selected_clips: Vec<usize>,
    /// What is under the pointer: drawn lighter, a name with the mark of its menu.
    pub hovered: Option<SongSpot>,
    /// The id of the pattern the editors show: its row is marked.
    pub current_pattern: Option<&'a str>,
    /// The rectangle a lasso draws, from a row and a measure to another.
    pub lasso: Option<((usize, u32), (usize, u32))>,
}

impl SongView<'_> {
    /// Where clip `index` is shown: its first measure and its length, as
    /// the drag under way would leave them.
    fn shown_span(&self, index: usize, clip: &SongClip) -> (u32, f64) {
        let start = self.dragged_clips.iter().find(|&&(c, _)| c == index).map_or(clip.start_measure, |&(_, m)| m);
        let length = self.resized_clip.filter(|&(c, _)| c == index).map_or(clip.length_measures, |(_, l)| l);
        (start, length)
    }

    /// The measures of the song, a started one whole.
    #[must_use]
    pub fn song_measures(&self) -> u32 {
        self.song.map_or(0, |song| song.length_measures().ceil() as u32)
    }

    /// The measures the grid spans: the song's and the room after them.
    #[must_use]
    pub fn grid_measures(&self) -> u32 {
        self.song_measures() + self.room
    }

    /// The song's rows: one per pattern, the add-pattern button's, then one
    /// per automation lane.
    #[must_use]
    pub fn row_count(&self) -> usize {
        // The add-pattern button takes a row of its own after the patterns'.
        self.rows.len() + self.song.map_or(0, |song| 1 + automation::lanes_row_count(song))
    }
}

/// A scroll bar: across the song's measures, or down its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Measures,
    Rows,
}

impl Axis {
    /// The part of `(x, y)` along this bar.
    #[must_use]
    pub const fn along(self, (x, y): (i32, i32)) -> i32 {
        match self {
            Self::Measures => x,
            Self::Rows => y,
        }
    }
}

/// What is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongSpot {
    /// A measure of the ruler.
    Ruler(u32),
    /// An end of the song's loop, on the ruler: a drag moves it.
    LoopEnd(Edge),
    /// A clip (its index in the song).
    Clip(usize),
    /// A clip's right edge: a drag repeats its pattern for longer or shorter.
    ClipEnd(usize),
    /// A row's pattern name.
    RowName(usize),
    /// A row's mute or solo, beside its name.
    RowSwitch(usize, RowSwitch),
    /// The bare grid: a row, a measure.
    Cell { row: usize, measure: u32 },
    /// A scroll bar.
    ScrollBar(Axis),
    /// A handle at an end of the measures' thumb: a drag zooms.
    ZoomHandle(Edge),
    /// The button at the end of the pattern rows that adds a pattern to the song.
    AddPattern,
    /// The button under the rows and lanes that adds an automation lane.
    AddAutomation,
    /// An automation lane's name (its index in the song's lanes).
    LaneName(usize),
    /// The badge of a lane taken back, beside its name: a click re-enables it.
    LaneBadge(usize),
    /// The bottom edge of an automation lane, in the frozen column: a drag
    /// sets how many rows it takes.
    LaneEdge(usize),
    /// A step of an automation lane, from the start of the song.
    LaneStep { lane: usize, step: u32 },
}

/// Where the song panel's parts are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SongLayout {
    scale: Scale,
    /// The song: its title line, then the ruler and the rows.
    pub grid: Rect,
    /// The strip of the song's description (its widgets).
    pub strip: Rect,
    /// How wide a measure is drawn.
    zoom: MeasureZoom,
}

impl SongLayout {
    pub fn new(width: i32, height: i32, scale: Scale, status_lines: usize, zoom: MeasureZoom) -> Self {
        let s = scale;
        let margin = 16 * s;
        let top = frame::body_top(scale);
        let bottom = frame::footer_top(height, scale, status_lines) - margin / 2;
        let h = (bottom - top).max(0);
        let full_w = (width - 2 * margin).max(0);
        // A short window keeps half its height for the song.
        let lower_h = (STRIP_HEIGHT * s).min(h / 2);
        let lower_y = bottom.max(top) - lower_h;
        let grid = Rect::new(margin, top, full_w, (lower_y - GAP * s - top).max(0));
        let strip = Rect::new(margin, lower_y, full_w, lower_h);
        Self { scale, grid, strip, zoom }
    }

    fn label_width(&self) -> i32 {
        LABEL_WIDTH * self.scale
    }

    fn measure_width(&self) -> i32 {
        (self.zoom.units() * self.scale).max(1)
    }

    pub(crate) fn row_height(&self) -> i32 {
        ROW_HEIGHT * self.scale
    }

    /// Top of the ruler, under the title line.
    fn ruler_top(&self) -> i32 {
        self.grid.y + 14 * self.scale
    }

    /// Top of the first row.
    fn body_top(&self) -> i32 {
        self.ruler_top() + HEADER_HEIGHT * self.scale
    }

    /// Left of the first measure shown.
    fn body_left(&self) -> i32 {
        self.grid.x + self.label_width()
    }

    fn grid_bar(&self) -> i32 {
        GRID_BAR * self.scale
    }

    fn measure_bar(&self) -> i32 {
        MEASURE_BAR * self.scale
    }

    /// Measures that fit across, left of the rows' scroll bar.
    pub fn visible_measures(&self) -> u32 {
        u32::try_from(self.measures_width() / self.measure_width()).unwrap_or(0).max(1)
    }

    /// Rows that fit down, over the measures' scroll bar and the
    /// add-automation button.
    pub fn visible_rows(&self) -> usize {
        let h = self.grid.y + self.grid.h - self.measure_bar() - self.body_top() - self.add_automation_height();
        usize::try_from(h.max(0) / self.row_height()).unwrap_or(0).max(1)
    }

    /// The height of the rows' room, whether rows fill it or not.
    pub(super) fn rows_height(&self) -> i32 {
        i32::try_from(self.visible_rows()).unwrap_or(0) * self.row_height()
    }

    /// The scroll bar along `axis`: under the measures, or right of the rows.
    pub fn scroll_bar(&self, axis: Axis) -> Rect {
        let (g, bar) = (self.grid, self.grid_bar());
        let bottom = g.y + g.h - self.measure_bar();
        match axis {
            Axis::Measures => {
                Rect::new(self.body_left(), bottom, (g.x + g.w - bar - self.body_left()).max(0), self.measure_bar())
            }
            Axis::Rows => Rect::new(g.x + g.w - bar, self.body_top(), bar, (bottom - self.body_top()).max(0)),
        }
    }

    /// Start and length of `axis`'s track, along it.
    fn track(&self, axis: Axis) -> (i32, i32) {
        let r = self.scroll_bar(axis);
        (
            axis.along((r.x, r.y)),
            match axis {
                Axis::Measures => r.w,
                Axis::Rows => r.h,
            },
        )
    }

    /// Start and length of `axis`'s thumb: `shown` of `total` from `first`.
    pub fn thumb(&self, axis: Axis, first: usize, shown: usize, total: usize) -> (i32, i32) {
        scroll_thumb::thumb(self.track(axis), first, shown, total, MIN_THUMB * self.scale)
    }

    /// `axis`'s thumb for what `view` shows: its first measure or row.
    #[must_use]
    pub fn bar_thumb(&self, view: &SongView, axis: Axis) -> (i32, i32) {
        let (first, shown, total) = match axis {
            Axis::Measures => {
                let total = view.grid_measures();
                (view.scroll.0 as usize, self.visible_measures() as usize, total as usize)
            }
            Axis::Rows => (view.scroll.1, self.visible_rows(), view.row_count()),
        };
        self.thumb(axis, first, shown, total)
    }

    /// The first measure or row that puts `axis`'s thumb centred on `(x, y)`.
    pub fn first_at(&self, axis: Axis, x: i32, y: i32, shown: usize, total: usize) -> usize {
        let pos = axis.along((x, y));
        scroll_thumb::first_at(self.track(axis), pos, shown, total, MIN_THUMB * self.scale)
    }

    /// X of the start of the measures, for tests that point at the first one shown.
    #[cfg(test)]
    pub(crate) fn body_x(&self, measure: u32) -> i32 {
        self.measure_x(f64::from(measure), 0)
    }

    /// X of measure `m` (fractional), with `first` the first measure shown.
    fn measure_x(&self, m: f64, first: u32) -> i32 {
        self.body_left() + ((m - f64::from(first)) * f64::from(self.measure_width())).round() as i32
    }

    fn row_y(&self, row: usize, first: usize) -> i32 {
        self.body_top() + (row as i32 - first as i32) * self.row_height()
    }

    /// Clip `index` of the view's song, where it is drawn (clipped to
    /// the grid); `None` when its row is not shown.
    pub fn clip_rect(&self, view: &SongView, index: usize) -> Option<Rect> {
        let clip = view.song?.clips.get(index)?;
        let row = view.rows.iter().position(|r| r.id == clip.pattern_id)?;
        let (start, length) = view.shown_span(index, clip);
        self.span_rect(row, start, length, view.scroll)
    }

    /// The right edge of clip `index` where a press takes it: none when the
    /// clip runs off the page or is too narrow to also be held.
    fn clip_end_rect(&self, view: &SongView, index: usize) -> Option<Rect> {
        let r = self.clip_rect(view, index)?;
        let grab = CLIP_EDGE * self.scale;
        let (start, length) = view.shown_span(index, view.song?.clips.get(index)?);
        let end = self.measure_x(f64::from(start) + length, view.scroll.0) - CLIP_INSET * self.scale;
        (r.w >= 3 * grab && r.x + r.w >= end).then(|| Rect::new(r.x + r.w - grab, r.y, grab, r.h))
    }

    /// Where `length_measures` measures from `start` on `row` are drawn.
    fn span_rect(&self, row: usize, start: u32, length_measures: f64, scroll: (u32, usize)) -> Option<Rect> {
        if row < scroll.1 || row >= scroll.1 + self.visible_rows() {
            return None;
        }
        let s = self.scale;
        let x = self.measure_x(f64::from(start), scroll.0);
        // A clip may last a fraction of a measure: its width is not rounded to a cell.
        let w = ((length_measures * f64::from(self.measure_width())) as i32 - CLIP_INSET * s).max(4 * s);
        let end = self.body_left() + self.visible_measures() as i32 * self.measure_width();
        let (left, right) = (x.max(self.body_left()), (x + w).min(end));
        let y = self.row_y(row, scroll.1) + CLIP_INSET * s / 2;
        (right > left).then(|| Rect::new(left, y, right - left, self.row_height() - 2 * CLIP_INSET * s))
    }

    /// The measure shown at `x`, kept on the page; `first` is the first one shown.
    pub fn measure_at(&self, x: i32, first: u32) -> u32 {
        let across = u32::try_from((x - self.body_left()).max(0) / self.measure_width()).unwrap_or(0);
        first + across.min(self.visible_measures() - 1)
    }

    /// The row shown at `y`, kept on the page; `first` is the first one shown.
    pub fn drop_row(&self, y: i32, first: usize) -> usize {
        let down = usize::try_from((y - self.body_top()).max(0) / self.row_height()).unwrap_or(0);
        first + down.min(self.visible_rows().saturating_sub(1))
    }

    /// What is at `(x, y)`.
    pub fn spot_at(&self, view: &SongView, x: i32, y: i32) -> Option<SongSpot> {
        let song = view.song?;
        if !self.grid.contains(x, y) || y < self.ruler_top() {
            return None;
        }
        if let Some(edge) = self.loop_end_at(view, x, y) {
            return Some(SongSpot::LoopEnd(edge));
        }
        // The ruler and the lanes are as wide as the song; clips go past it.
        let total = view.song_measures();
        if self.scroll_bar(Axis::Measures).contains(x, y) {
            let handle = scroll_thumb::handle_at(
                x,
                self.bar_thumb(view, Axis::Measures),
                scroll_thumb::ZOOM_HANDLE * self.scale,
            );
            return Some(handle.map_or(SongSpot::ScrollBar(Axis::Measures), SongSpot::ZoomHandle));
        }
        if self.scroll_bar(Axis::Rows).contains(x, y) {
            return Some(SongSpot::ScrollBar(Axis::Rows));
        }
        if self.add_pattern_rect(view).is_some_and(|rect| rect.contains(x, y)) {
            return Some(SongSpot::AddPattern);
        }
        if let Some(spot) = self.automation_spot_at(view, x, y, total) {
            return Some(spot);
        }
        let row = row_at(y, self.body_top(), self.row_height())
            .map(|row| view.scroll.1 + row)
            .filter(|&row| row < view.rows.len());
        if x < self.body_left() {
            return row.map(|r| match self.row_switch_at(view, r, x, y) {
                Some(switch) => SongSpot::RowSwitch(r, switch),
                None => SongSpot::RowName(r),
            });
        }
        let measure = view.scroll.0 + u32::try_from((x - self.body_left()) / self.measure_width()).ok()?;
        if measure >= view.grid_measures() {
            return None;
        }
        if y < self.body_top() {
            return (measure < total).then_some(SongSpot::Ruler(measure));
        }
        let row = row?;
        // The last clip drawn is on top.
        if let Some(clip) =
            (0..song.clips.len()).rev().find(|&i| self.clip_rect(view, i).is_some_and(|r| r.contains(x, y)))
        {
            let is_on_end = self.clip_end_rect(view, clip).is_some_and(|r| r.contains(x, y));
            return Some(if is_on_end { SongSpot::ClipEnd(clip) } else { SongSpot::Clip(clip) });
        }
        Some(SongSpot::Cell { row, measure })
    }
}

mod add_buttons;
mod automation;
mod draw;
mod lasso;
mod overlaps;
mod row_names;
mod ruler;
mod song_loop;
mod zoom;
pub use draw::draw;
pub use zoom::MeasureZoom;

/// `text` in lines of at most `chars` characters, cut at spaces (a word longer
/// than a line is cut in it) and at line breaks.
pub fn wrap(text: &str, chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    if chars == 0 {
        return lines;
    }
    for paragraph in text.split('\n') {
        let mut line: Vec<char> = Vec::new();
        for word in paragraph.split_whitespace() {
            let word: Vec<char> = word.chars().collect();
            if !line.is_empty() && line.len() + 1 + word.len() <= chars {
                line.push(' ');
                line.extend(&word);
                continue;
            }
            if !line.is_empty() {
                lines.push(line.drain(..).collect());
            }
            let mut rest = &word[..];
            while rest.len() > chars {
                lines.push(rest[..chars].iter().collect());
                rest = &rest[chars..];
            }
            line.extend(rest);
        }
        lines.push(line.into_iter().collect());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;

    fn library() -> Library {
        Library::parse(
            r#"{"songs":[{"name":"s","clips":[{"pattern":"b","startMeasure":0,"measureCount":2},
                {"pattern":"a","startMeasure":2,"measureCount":0.75},{"pattern":"b","startMeasure":4,"measureCount":1}]}],
                "patterns":[{"name":"a"},{"name":"b"},{"name":"c"}]}"#,
        )
        .unwrap()
        .0
    }

    #[test]
    fn rows_are_the_patterns_used_then_the_missing_ones() {
        let mut library = library();
        let ids: Vec<_> = rows(&library.songs[0], &library.patterns).into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["a", "b"]);
        library.patterns.remove(0);
        let rows = rows(&library.songs[0], &library.patterns);
        assert_eq!(rows[1], Row { id: "a".into(), name: "a".into(), orphan: true, repeat_measures: 1.0 });
    }

    #[test]
    fn spots_match_the_drawing() {
        let library = library();
        let rows = rows(&library.songs[0], &library.patterns);
        let view = SongView {
            song: library.songs.first(),
            rows: &rows,
            cursor: 1.5,
            playing: false,
            scroll: (0, 0),
            dragged_clips: vec![],
            resized_clip: None,
            row_drop: None,
            room: 0,
            loop_region: None,
            is_loop_on: false,
            zoom: MeasureZoom::default(),
            taken_back: vec![],
            selected_clips: vec![],
            hovered: None,
            current_pattern: None,
            lasso: None,
        };
        let layout = SongLayout::new(1100, 680, Scale::ONE, 0, MeasureZoom::default());
        let (mw, rh) = (layout.measure_width(), layout.row_height());
        let in_row = |row: usize| layout.body_top() + row as i32 * rh + rh / 2;
        let at_measure = |m: i32| layout.body_left() + m * mw + mw / 2;
        assert_eq!(layout.spot_at(&view, at_measure(3), layout.ruler_top() + 2), Some(SongSpot::Ruler(3)));
        assert_eq!(layout.spot_at(&view, at_measure(5), layout.ruler_top() + 2), None); // past the end
        assert_eq!(layout.spot_at(&view, layout.grid.x + 2, in_row(1)), Some(SongSpot::RowName(1)));
        assert_eq!(layout.spot_at(&view, at_measure(1), in_row(1)), Some(SongSpot::Clip(0)));
        assert_eq!(layout.spot_at(&view, at_measure(4), in_row(1)), Some(SongSpot::Clip(2)));
        // A 0.75-measure clip: its last quarter is bare grid.
        assert_eq!(layout.spot_at(&view, layout.body_left() + 2 * mw + 4, in_row(0)), Some(SongSpot::Clip(1)));
        assert_eq!(
            layout.spot_at(&view, layout.body_left() + 3 * mw - 2, in_row(0)),
            Some(SongSpot::Cell { row: 0, measure: 2 })
        );
        assert_eq!(layout.spot_at(&view, at_measure(1), in_row(2)), None);
        // Scrolled by 2 measures and a row.
        let scrolled = SongView { scroll: (2, 1), ..view };
        assert_eq!(layout.spot_at(&scrolled, at_measure(2), in_row(0)), Some(SongSpot::Clip(2)));
        assert_eq!(layout.spot_at(&scrolled, at_measure(0), layout.ruler_top() + 2), Some(SongSpot::Ruler(2)));
        // The measure under the pointer stays on the page.
        assert_eq!(layout.measure_at(at_measure(3), 2), 5);
        assert_eq!(layout.measure_at(0, 2), 2);
        assert_eq!(layout.measure_at(i32::MAX / 2, 0), layout.visible_measures() - 1);
    }

    #[test]
    fn wrap_cuts_at_spaces_and_inside_long_words() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("abcdefghij k", 4), ["abcd", "efgh", "ij k"]);
        assert_eq!(wrap("a\n\nb", 4), ["a", "", "b"]);
        assert!(wrap("a", 0).is_empty());
    }

    #[test]
    fn draws_without_panicking_at_any_size() {
        let library = library();
        let rows = rows(&library.songs[0], &library.patterns);
        let empty = Library::parse(r#"{"songs":[{"name":"e"}]}"#).unwrap().0;
        let zooms = [MeasureZoom::MIN, MeasureZoom::STEPS, MeasureZoom::MAX].map(MeasureZoom::new);
        for ((w, h), zoom) in [(1, 1), (40, 30), (1100, 680)].into_iter().flat_map(|size| zooms.map(|z| (size, z))) {
            let mut pixels = vec![0; w * h];
            let mut canvas = Canvas::new(&mut pixels, w, h);
            let layout = SongLayout::new(w as i32, h as i32, Scale::ONE, 1, zoom);
            for (song, playing) in [(library.songs.first(), true), (empty.songs.first(), false), (None, false)] {
                let view = SongView {
                    song,
                    rows: &rows,
                    cursor: 3.2,
                    playing,
                    scroll: (1, 0),
                    dragged_clips: song.filter(|s| !s.clips.is_empty()).map(|_| (0, 3)).into_iter().collect(),
                    resized_clip: Some((0, 5.0)),
                    row_drop: Some((0, 2)),
                    room: 8,
                    loop_region: Some((20, 45)),
                    is_loop_on: playing,
                    zoom,
                    taken_back: vec![true; 4],
                    selected_clips: vec![0, 1],
                    hovered: None,
                    current_pattern: Some("a"),
                    lasso: Some(((0, 1), (3, 40))),
                };
                draw(&mut canvas, &view, &layout);
            }
        }
    }
}
