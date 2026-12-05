//! Drawing the song view: the arrangement grid and its scroll bars.

use super::*;
use crate::scale::Scale;
use ordrumbox_core::automation::STEPS_PER_MEASURE;

/// Draw the song (the strip is panel items).
pub fn draw(canvas: &mut Canvas, view: &SongView, layout: &SongLayout) {
    draw_song(canvas, view, layout);
}

/// What of the song is on the page: the first measure and row shown,
/// how many of each, the size of the body and where the cursor is.
#[derive(Clone, Copy)]
pub(super) struct Page {
    pub(super) first_measure: u32,
    pub(super) first_row: usize,
    pub(super) shown_measures: u32,
    pub(super) shown_rows: usize,
    /// Measures of the song and the room to add clips after them.
    pub(super) grid_total: u32,
    /// Measures of the song.
    pub(super) song_total: u32,
    pub(super) body_w: i32,
    body_h: i32,
    cursor_measure: f64,
}

impl Page {
    /// The steps of the measures shown, the first included, the end not.
    pub(super) fn shown_steps(&self) -> std::ops::Range<u32> {
        self.first_measure * STEPS_PER_MEASURE..(self.first_measure + self.shown_measures) * STEPS_PER_MEASURE
    }

    /// This page without the room past the song's end: what the lanes, as
    /// long as the song, are drawn over.
    pub(super) fn within_song(&self, layout: &SongLayout) -> Self {
        let shown_measures = self.shown_measures.min(self.song_total.saturating_sub(self.first_measure));
        Self { shown_measures, body_w: shown_measures as i32 * layout.measure_width(), ..*self }
    }

    fn new(view: &SongView, layout: &SongLayout, total: u32) -> Self {
        let (first_measure, first_row) = view.scroll;
        let grid_total = total + view.room;
        let shown_measures = layout.visible_measures().min(grid_total.saturating_sub(first_measure));
        let shown_rows = layout.visible_rows().min(view.row_count().saturating_sub(first_row));
        let cursor_measure = view.cursor.min(f64::from(total.saturating_sub(1))).max(0.0);
        Self {
            first_measure,
            first_row,
            shown_measures,
            shown_rows,
            grid_total,
            song_total: total,
            body_w: shown_measures as i32 * layout.measure_width(),
            body_h: shown_rows as i32 * layout.row_height(),
            cursor_measure,
        }
    }
}

fn draw_song(canvas: &mut Canvas, view: &SongView, layout: &SongLayout) {
    let s = layout.scale;
    let g = layout.grid;
    let Some(song) = view.song else {
        canvas.text(g.x, g.y, "No song - Song > New song makes one.", s, theme::muted());
        return;
    };
    let title = canvas.text(g.x, g.y, "Song", s, theme::muted()) + 8 * s;
    let total = view.song_measures();
    // The song's own tempo, which it plays at (the header's knob in this panel).
    let bpm = ordrumbox_core::num::text(song.bpm);
    let plural = if total == 1 { "" } else { "s" };
    let meta = format!("{}  {total} measure{plural}  plays at {bpm} BPM", song.name);
    canvas.text(title, g.y, &fit(&meta, g.x + g.w - title, s), s, theme::text());
    let page = Page::new(view, layout, total);
    super::ruler::draw(canvas, view, layout, &page);
    draw_row_names(canvas, view, layout, &page);
    super::automation::draw_lanes(canvas, song, layout, view, &page.within_song(layout));
    draw_measure_lines(canvas, layout, &page);
    draw_song_end(canvas, layout, &page);
    draw_clips(canvas, view, song, layout);
    if song.clips.is_empty() {
        draw_empty_hint(canvas, view, layout);
    }
    draw_row_drop(canvas, view, layout, &page);
    // The cursor, from the ruler down: where the song plays, else (dimmer)
    // where play starts.
    if (f64::from(page.first_measure)..f64::from(page.first_measure + page.shown_measures))
        .contains(&page.cursor_measure)
    {
        let x = layout.measure_x(page.cursor_measure, page.first_measure);
        let color = if view.playing { CURSOR } else { CURSOR_IDLE };
        let top = layout.ruler_top();
        canvas.fill_rect(x - s.px(), top, 2 * s, layout.body_top() - top + page.body_h.max(layout.row_height()), color);
    }
    draw_scroll_bars(canvas, view, layout, &page);
    super::add_buttons::draw_add_buttons(canvas, view, layout);
}

/// The rows: the name in the frozen column, a line under each.
fn draw_row_names(canvas: &mut Canvas, view: &SongView, layout: &SongLayout, page: &Page) {
    let s = layout.scale;
    for (k, row) in view.rows.iter().enumerate().skip(page.first_row).take(page.shown_rows) {
        let y = layout.row_y(k, page.first_row);
        let line_w = layout.label_width() + page.body_w;
        canvas.fill_rect(layout.grid.x, y + layout.row_height() - s.px(), line_w, s.px(), line_color());
        let text_y = y + (layout.row_height() - 8 * s) / 2;
        if view.hovered == Some(SongSpot::RowName(k)) {
            draw_hovered_name(canvas, layout, (y, layout.row_height() - s.px()), text_y);
        }
        let name = fit(&row.name, layout.label_width() - 6 * s - text_width(MENU_MARK, s), s);
        let is_current = view.current_pattern == Some(row.id.as_str());
        if is_current {
            // In the margin left of the names: nothing moves.
            canvas.fill_rect(layout.grid.x - 6 * s, y + 2 * s, 2 * s, layout.row_height() - 5 * s, ACCENT);
        }
        let color = match (row.orphan, is_current) {
            (true, _) => ORPHAN,
            (false, true) => ACCENT,
            (false, false) => theme::text(),
        };
        canvas.text(layout.grid.x, text_y, &name, s, color);
    }
}

/// A name of the frozen column under the pointer, its row at `(top, height)`:
/// a lighter cell and, at its right end, the mark of its menu.
pub(super) fn draw_hovered_name(canvas: &mut Canvas, layout: &SongLayout, (top, height): (i32, i32), text_y: i32) {
    let s = layout.scale;
    let w = layout.label_width() - 4 * s;
    canvas.fill_rect(layout.grid.x - 2 * s, top, w, height, theme::highlight());
    canvas.text(layout.grid.x + w - 4 * s - text_width(MENU_MARK, s), text_y, MENU_MARK, s, theme::muted());
}

/// The narrowest measure (scale units) that keeps its line: narrower, only every fourth is drawn.
const MINOR_LINES: i32 = 6;

/// The measure lines, every fourth brighter; only those when they are too close.
fn draw_measure_lines(canvas: &mut Canvas, layout: &SongLayout, page: &Page) {
    let s = layout.scale;
    let minor = layout.measure_width() >= MINOR_LINES * s;
    for m in page.first_measure..=page.first_measure + page.shown_measures {
        if !minor && m % 4 != 0 {
            continue;
        }
        let x = layout.measure_x(f64::from(m), page.first_measure);
        let color = if m % 4 == 0 { major_color() } else { cell_color() };
        canvas.fill_rect(x - s.px(), layout.body_top(), s.px(), layout.rows_height(), color);
    }
}

/// A line where the song ends, down the rows: what is past it is room.
fn draw_song_end(canvas: &mut Canvas, layout: &SongLayout, page: &Page) {
    if (page.first_measure..=page.first_measure + page.shown_measures).contains(&page.song_total) {
        let s = layout.scale;
        let x = layout.measure_x(f64::from(page.song_total), page.first_measure);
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
        canvas.text(x, button.y + (button.h - 8 * s) / 2, &fitted, s, theme::text());
    }
}

/// A clip's name, over its colour.
fn draw_clip_name(canvas: &mut Canvas, r: Rect, name: &str, color: Rgb, s: Scale) {
    const SHORTEST: i32 = 2 * crate::font::WIDTH;
    let width = r.w - 6 * s;
    if width >= SHORTEST * s {
        let ink = theme::mix(color, 0x0000_0000, 0.8);
        canvas.text(r.x + 4 * s, r.y + (r.h - 8 * s) / 2, &fit(name, width, s), s, ink);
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

/// Clip `i` of the song, in `r`: its colour (lighter under the pointer), a
/// notch where its pattern starts over, its name, its outline when selected
/// and, under the pointer, the grip of its right edge.
fn draw_clip(canvas: &mut Canvas, view: &SongView, song: &Song, layout: &SongLayout, (i, r): (usize, Rect)) {
    let s = layout.scale;
    let clip = &song.clips[i];
    let row = view.rows.iter().position(|row| row.id == clip.pattern_id).unwrap_or(0);
    let is_hovered = matches!(view.hovered, Some(SongSpot::Clip(c) | SongSpot::ClipEnd(c)) if c == i);
    let color = theme::track(row);
    let color = if is_hovered { theme::mix(color, theme::WHITE, 0.25) } else { color };
    canvas.fill_rect(r.x, r.y, r.w, r.h, color);
    if let Some(row) = view.rows.get(row) {
        draw_repeats(canvas, view, layout, (i, r), (row.repeat_measures, color));
        draw_clip_name(canvas, r, &row.name, color, s);
    }
    if view.selected_clips.contains(&i) {
        draw_outline(canvas, r, 2 * s.px(), ACCENT);
    }
    if is_hovered {
        canvas.fill_rect(r.x + r.w - 3 * s, r.y + 3 * s, s.px(), r.h - 6 * s, theme::mix(color, 0x0000_0000, 0.8));
    }
}

/// The narrowest repeat (scale units) that shows where it starts.
const SHOWN_REPEAT: i32 = 6;

/// A notch at the top and bottom of clip `i`, in `r`, wherever its pattern,
/// `unit` measures long, starts over.
fn draw_repeats(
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
    let ink = theme::mix(color, 0x0000_0000, 0.5);
    let notch = r.h / 5;
    let repeats = (1..).map(|k| f64::from(k) * unit).take_while(|&at| at < length);
    for at in repeats {
        let x = layout.measure_x(f64::from(start) + at, view.scroll.0) - CLIP_INSET * s / 2;
        if x > r.x && x < r.x + r.w {
            canvas.fill_rect(x, r.y, s.px(), notch, ink);
            canvas.fill_rect(x, r.y + r.h - notch, s.px(), notch, ink);
        }
    }
}

/// A frame `thickness` thick inside `r`, in `color`.
fn draw_outline(canvas: &mut Canvas, r: Rect, thickness: i32, color: Rgb) {
    let t = thickness.min(r.w / 2).min(r.h / 2).max(1);
    canvas.fill_rect(r.x, r.y, r.w, t, color);
    canvas.fill_rect(r.x, r.y + r.h - t, r.w, t, color);
    canvas.fill_rect(r.x, r.y, t, r.h, color);
    canvas.fill_rect(r.x + r.w - t, r.y, t, r.h, color);
}

/// A row dragged by its name: a line where it would go, above or below the row it takes.
fn draw_row_drop(canvas: &mut Canvas, view: &SongView, layout: &SongLayout, page: &Page) {
    let Some((from, to)) = view.row_drop.filter(|&(from, to)| from != to) else { return };
    let edge = if to > from { to + 1 } else { to };
    if (page.first_row..=page.first_row + page.shown_rows).contains(&edge) {
        let s = layout.scale;
        let y = layout.row_y(edge, page.first_row) - s.px();
        canvas.fill_rect(layout.grid.x, y, layout.label_width() + page.body_w, 2 * s, ACCENT);
    }
}

/// The scroll bars: what is shown, over the whole song.
fn draw_scroll_bars(canvas: &mut Canvas, view: &SongView, layout: &SongLayout, page: &Page) {
    let s = layout.scale;
    let bars = [
        (Axis::Measures, layout.visible_measures() as usize, page.grid_total as usize),
        (Axis::Rows, layout.visible_rows(), view.row_count()),
    ];
    for (axis, shown, total) in bars {
        let r = layout.scroll_bar(axis);
        canvas.fill_rect(r.x, r.y, r.w, r.h, cell_color());
        let (start, len) = layout.bar_thumb(view, axis);
        let color = if total > shown { theme::muted() } else { line_color() };
        match axis {
            Axis::Measures => canvas.fill_rect(start, r.y + s.px(), len, r.h - 2 * s, color),
            Axis::Rows => canvas.fill_rect(r.x + s.px(), start, r.w - 2 * s, len, color),
        }
    }
    scroll_thumb::draw_handles(
        canvas,
        layout.scroll_bar(Axis::Measures),
        layout.bar_thumb(view, Axis::Measures),
        layout.scale,
    );
}
