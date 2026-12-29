//! Drawing the song view: the arrangement grid and its scroll bars.

use super::*;
use crate::playhead;
use crate::scale::Scale;
use crate::theme::Look;
use ordrumbox_core::automation::STEPS_PER_MEASURE;
use ordrumbox_core::num;
use ordrumbox_core::wording::count_label;

/// What of the song is on the page: the first measure and row shown,
/// how many of each, the size of the body and where the cursor is.
#[derive(Clone, Copy)]
pub(super) struct Page {
    pub(super) first_measure: u32,
    pub(super) first_row: usize,
    pub(super) shown_measures: u32,
    pub(super) shown_rows: usize,
    /// Measures of the song and the room to add clips after them.
    pub(super) grid_measures: u32,
    /// Measures of the song.
    pub(super) song_measures: u32,
    pub(super) body_w: i32,
    body_h: i32,
    pub(super) cursor_measure: f64,
}

impl Page {
    /// The steps of the measures shown, the first included, the end not.
    pub(super) fn shown_steps(&self) -> std::ops::Range<u32> {
        self.first_measure * STEPS_PER_MEASURE..(self.first_measure + self.shown_measures) * STEPS_PER_MEASURE
    }

    /// This page without the room past the song's end: what the lanes, as
    /// long as the song, are drawn over.
    pub(super) fn within_song(&self, layout: &SongLayout) -> Self {
        let shown_measures = self.shown_measures.min(self.song_measures.saturating_sub(self.first_measure));
        Self { shown_measures, body_w: shown_measures as i32 * layout.measure_width(), ..*self }
    }

    fn new(view: &SongView, layout: &SongLayout, total: u32) -> Self {
        let (first_measure, first_row) = view.scroll;
        let grid_measures = total + view.room;
        let shown_measures = layout.visible_measures().min(grid_measures.saturating_sub(first_measure));
        let shown_rows = layout.visible_rows().min(view.row_count().saturating_sub(first_row));
        let cursor_measure = view.cursor.clamp(0.0, f64::from(total));
        Self {
            first_measure,
            first_row,
            shown_measures,
            shown_rows,
            grid_measures,
            song_measures: total,
            body_w: shown_measures as i32 * layout.measure_width(),
            body_h: shown_rows as i32 * layout.row_height(),
            cursor_measure,
        }
    }
}

/// All of the song (the strip is panel items) but its cursor (and what is drawn over it): what stays
/// the same from frame to frame while the song plays (`ground_cache.rs`).
pub(super) fn draw_ground(canvas: &mut Canvas, view: &SongView, layout: &SongLayout) {
    let s = layout.scale;
    let g = layout.grid;
    let Some(song) = view.song else {
        canvas.text(g.x, g.y, "No song: Song > New song makes one.", s, theme::muted());
        return;
    };
    let title = canvas.text(g.x, g.y, "Song", s, theme::muted()) + 8 * s;
    let total = view.song_measures();
    // The song's own tempo, which it plays at (the header's knob in this panel).
    let bpm = num::text(song.bpm);
    let measures = count_label(total, "measure");
    let meta = format!("{}  {measures}  plays at {bpm} BPM", song.name);
    canvas.text(title, g.y, &fit(&meta, g.right() - title, s), s, theme::text());
    let page = Page::new(view, layout, total);
    super::hills::draw(canvas, view, layout);
    super::ruler::draw(canvas, view, layout, &page);
    super::row_names::draw(canvas, view, layout, &page);
    super::automation::draw_lanes(canvas, song, layout, view, &page.within_song(layout));
    draw_measure_lines(canvas, layout, &page);
    draw_song_end(canvas, layout, &page);
    draw_clips(canvas, view, song, layout);
    super::overlaps::draw(canvas, view, song, layout);
    super::lasso::draw(canvas, view, layout);
    if song.clips.is_empty() {
        draw_empty_hint(canvas, view, layout);
    }
    draw_row_drop(canvas, view, layout, &page);
}

/// The cursor, which moves as the song plays, and what is drawn over it:
/// the scroll bars and the add buttons.
pub(super) fn draw_moving(canvas: &mut Canvas, view: &SongView, layout: &SongLayout) {
    let s = layout.scale;
    if view.song.is_none() {
        return;
    }
    let page = Page::new(view, layout, view.song_measures());
    // The cursor, from the ruler down: where the song plays, else (dimmer)
    // where play starts.
    if (f64::from(page.first_measure)..f64::from(page.first_measure + page.shown_measures))
        .contains(&page.cursor_measure)
    {
        let x = layout.measure_x(page.cursor_measure, page.first_measure);
        let top = layout.ruler_top();
        let height = layout.body_top() - top + page.body_h.max(layout.row_height());
        if view.playing {
            playhead::draw_line(canvas, x, (top, height), s);
        } else {
            canvas.fill_rect(x - s.px(), top, 2 * s, height, theme::on_ground(CURSOR_IDLE));
        }
        playhead::draw_head(canvas, x, (top, HEADER_HEIGHT * s), s);
    }
    draw_scroll_bars(canvas, view, layout, &page);
    super::add_buttons::draw_add_buttons(canvas, view, layout);
}

/// The narrowest measure (scale units) that keeps its line: narrower, only every fourth is drawn.
const MINOR_LINES: i32 = 6;
/// Every this many measures, a line that stands out (the only one when they are narrow).
const MEASURES_PER_MAJOR_LINE: u32 = 4;

/// The measure lines, every fourth brighter; only those when they are too close.
fn draw_measure_lines(canvas: &mut Canvas, layout: &SongLayout, page: &Page) {
    let s = layout.scale;
    let minor = layout.measure_width() >= MINOR_LINES * s;
    for m in page.first_measure..=page.first_measure + page.shown_measures {
        let is_major = m % MEASURES_PER_MAJOR_LINE == 0;
        if !minor && !is_major {
            continue;
        }
        let x = layout.measure_x(f64::from(m), page.first_measure);
        let color = if is_major { theme::cell_beat() } else { theme::panel_2() };
        canvas.fill_rect(x - s.px(), layout.body_top(), s.px(), layout.rows_height(), color);
    }
}

/// A line where the song ends, down the rows: what is past it is room.
fn draw_song_end(canvas: &mut Canvas, layout: &SongLayout, page: &Page) {
    // A song without a measure has no end to show: its line would lie on the frozen column.
    if page.song_measures > 0
        && (page.first_measure..=page.first_measure + page.shown_measures).contains(&page.song_measures)
    {
        let s = layout.scale;
        let x = layout.measure_x(f64::from(page.song_measures), page.first_measure);
        canvas.fill_rect(x - s.px(), layout.body_top(), 2 * s, layout.rows_height(), theme::muted());
    }
}

/// What a song without clips says, beside its add-pattern button.
fn draw_empty_hint(canvas: &mut Canvas, view: &SongView, layout: &SongLayout) {
    let s = layout.scale;
    if let Some(button) = layout.add_pattern_rect(view) {
        let x = layout.body_left() + 6 * s;
        let text = "No clips yet: + NEW PATTERN adds one.";
        let fitted = fit(text, layout.measures_width() - 12 * s, s);
        canvas.text(x, button.text_top(s), &fitted, s, theme::text());
    }
}

/// The ink of a clip's name and marks: its colour, darkened.
fn clip_ink(color: Rgb) -> Rgb {
    theme::mix(color, theme::BLACK, 0.8)
}

/// A clip's name, over its colour.
pub(super) fn draw_clip_name(canvas: &mut Canvas, r: Rect, name: &str, color: Rgb, s: Scale) {
    const SHORTEST: i32 = 2 * crate::font::WIDTH;
    let width = r.w - 6 * s;
    if width >= SHORTEST * s {
        let ink = clip_ink(color);
        canvas.text(r.x + 4 * s, r.text_top(s), &fit(name, width, s), s, ink);
    }
}

/// A clip takes its row's colour; those dragged are over the others.
fn draw_clips(canvas: &mut Canvas, view: &SongView, song: &Song, layout: &SongLayout) {
    let is_dragged = |i: &usize| view.dragged_clips.iter().any(|(c, _)| c == i);
    let still = (0..song.clips.len()).filter(|i| !is_dragged(i));
    for i in still.chain((0..song.clips.len()).filter(is_dragged)) {
        if let Some(r) = layout.clip_rect(view, i) {
            draw_clip(canvas, view, song, layout, (i, r));
        }
    }
}

/// What a clip that does not play keeps of its colour.
const SILENT_DIM: f64 = 0.35;

/// The colour of a clip of row `row`, and of its hill: its row's, lighter
/// when `is_lit` by the pointer, faint when `is_silent`, its row muted or
/// left out by a solo.
pub(super) fn clip_color(row: usize, is_lit: bool, is_silent: bool) -> Rgb {
    let color = theme::in_turn(row);
    let color = if is_lit { theme::mix(color, theme::WHITE, 0.25) } else { color };
    if is_silent { theme::mix(theme::panel(), color, SILENT_DIM) } else { color }
}

/// Clip `i` of the song, in `r`: its colour (lighter under the pointer), a
/// notch where its pattern starts over, its name, its outline when selected
/// and, under the pointer, the grip of its right edge.
fn draw_clip(canvas: &mut Canvas, view: &SongView, song: &Song, layout: &SongLayout, (i, r): (usize, Rect)) {
    let s = layout.scale;
    let clip = &song.clips[i];
    let row = view.rows.iter().position(|row| row.id == clip.pattern_id).unwrap_or(0);
    let is_hovered = matches!(view.hovered, Some(SongSpot::Clip(c) | SongSpot::ClipEnd(c)) if c == i);
    let color = clip_color(row, is_hovered, song.is_row_silent(&clip.pattern_id));
    if theme::look() == Look::Cartoon {
        return super::cartoon::draw_clip(canvas, view, layout, (i, r), (color, is_hovered));
    }
    canvas.fill_rect(r.x, r.y, r.w, r.h, color);
    if let Some(row) = view.rows.get(row) {
        draw_repeats(canvas, view, layout, (i, r), (row.repeat_measures, color));
        draw_clip_name(canvas, r, &row.name, color, s);
    }
    if view.selected_clips.contains(&i) {
        draw_outline(canvas, r, 2 * s.px(), theme::selection());
    }
    if is_hovered {
        canvas.fill_rect(r.right() - 3 * s, r.y + 3 * s, s.px(), r.h - 6 * s, clip_ink(color));
    }
}

/// The narrowest repeat (scale units) that shows where it starts.
const SHOWN_REPEAT: i32 = 6;

/// A notch at the top and bottom of clip `i`, in `r`, wherever its pattern,
/// `unit` measures long, starts over.
pub(super) fn draw_repeats(
    canvas: &mut Canvas,
    view: &SongView,
    layout: &SongLayout,
    (i, r): (usize, Rect),
    (unit, color): (f64, Rgb),
) {
    let s = layout.scale;
    let Some(clip) = view.song.and_then(|song| song.clips.get(i)) else { return };
    if unit * f64::from(layout.measure_width()) < f64::from(SHOWN_REPEAT * s) {
        return;
    }
    let (start, length) = view.shown_span(i, clip);
    let ink = theme::mix(color, theme::BLACK, 0.5);
    let notch = r.h / 5;
    // Where the pattern starts over: a clip with an offset starts inside it.
    let phase = clip.offset_measures.rem_euclid(unit);
    let repeats = (1..).map(|k| f64::from(k) * unit - phase).take_while(|&at| at < length);
    for at in repeats {
        let x = layout.measure_x(f64::from(start) + at, view.scroll.0) - CLIP_INSET * s / 2;
        if x > r.x && x < r.right() {
            canvas.fill_rect(x, r.y, s.px(), notch, ink);
            canvas.fill_rect(x, r.bottom() - notch, s.px(), notch, ink);
        }
    }
}

/// A frame `thickness` thick inside `r`, in `color`.
pub(super) fn draw_outline(canvas: &mut Canvas, r: Rect, thickness: i32, color: Rgb) {
    let t = thickness.min(r.w / 2).min(r.h / 2).max(1);
    canvas.fill_rect(r.x, r.y, r.w, t, color);
    canvas.fill_rect(r.x, r.bottom() - t, r.w, t, color);
    canvas.fill_rect(r.x, r.y, t, r.h, color);
    canvas.fill_rect(r.right() - t, r.y, t, r.h, color);
}

/// A row dragged by its name: a line where it would go, above or below the row it takes.
fn draw_row_drop(canvas: &mut Canvas, view: &SongView, layout: &SongLayout, page: &Page) {
    let Some((from, to)) = view.row_drop.filter(|&(from, to)| from != to) else { return };
    let edge = if to > from { to + 1 } else { to };
    if (page.first_row..=page.first_row + page.shown_rows).contains(&edge) {
        let s = layout.scale;
        let y = layout.row_y(edge, page.first_row) - s.px();
        canvas.fill_rect(layout.grid.x, y, layout.label_width() + page.body_w, 2 * s, theme::on_ground(theme::ACCENT));
    }
}

/// How far (scale units) the overview's clips stay from the bar's edges, and the space after each.
const OVERVIEW_INSET: i32 = 4;

/// The whole song along the measures' bar `r`: its clips, each in its row's
/// colour and at its row's height, so that the bar tells where its thumb goes.
fn draw_overview(canvas: &mut Canvas, view: &SongView, r: Rect, grid_measures: u32, s: Scale) {
    let Some(song) = view.song else { return };
    let (top, h) = (r.y + OVERVIEW_INSET * s, r.h - 2 * OVERVIEW_INSET * s);
    let (rows, total) = (i32::try_from(view.rows.len()).unwrap_or(i32::MAX).max(1), f64::from(grid_measures.max(1)));
    let mark_h = (h / rows).max(2 * s.px()).min(h);
    let x_of = |measure: f64| r.x + (measure / total * f64::from(r.w)) as i32;
    for (i, clip) in song.clips.iter().enumerate() {
        let row = view.rows.iter().position(|row| row.id == clip.pattern_id).unwrap_or(0);
        let (start, length) = view.shown_span(i, clip);
        let (left, right) = (x_of(f64::from(start)), x_of(f64::from(start) + length));
        let y = top + (h - mark_h) * i32::try_from(row).unwrap_or(0) / (rows - 1).max(1);
        let color = clip_color(row, false, song.is_row_silent(&clip.pattern_id));
        canvas.fill_rect(left, y, (right - left - s.px()).max(s.px()), mark_h, color);
    }
}

/// The scroll bars: what is shown, over the whole song.
fn draw_scroll_bars(canvas: &mut Canvas, view: &SongView, layout: &SongLayout, page: &Page) {
    let s = layout.scale;
    let bars = [
        (Axis::Horizontal, layout.visible_measures() as usize, page.grid_measures as usize),
        (Axis::Vertical, layout.visible_rows(), view.row_count()),
    ];
    for (axis, shown, total) in bars {
        let r = layout.scroll_bar(axis);
        canvas.fill_rect(r.x, r.y, r.w, r.h, theme::panel_2());
        let (start, len) = layout.bar_thumb(view, axis);
        let color = if total > shown { theme::muted() } else { theme::line() };
        match axis {
            Axis::Horizontal => {
                canvas.fill_rect(start, r.y + s.px(), len, r.h - 2 * s, color);
                draw_overview(canvas, view, r, page.grid_measures, s);
            }
            Axis::Vertical => canvas.fill_rect(r.x + s.px(), start, r.w - 2 * s, len, color),
        }
    }
    // Only the measures' thumb has handles: they zoom the measures (`zoom.rs`);
    // the rows keep their height.
    scroll_thumb::draw_handles(
        canvas,
        layout.scroll_bar(Axis::Horizontal),
        layout.bar_thumb(view, Axis::Horizontal),
        layout.scale,
    );
}
