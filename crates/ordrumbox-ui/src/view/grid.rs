//! Drawing the pattern grid: the ruler, the rows and their steps, the
//! lane under them and the zone.

use super::layout::{ADD_TRACK_LABEL, Layout, RULER_HEIGHT};
use super::{CURSOR, LOOP_MARK, PAGE_STEPS_PER_BEAT, PLAYING, View};
use crate::canvas::{Canvas, text_width};
use crate::note_lane::{self, BarColor, LaneBars};
use crate::panel::scroll_thumb;
use crate::panel::{Rect, stroke};
use crate::playhead;
use crate::theme;
use crate::theme::{Look, Rgb, TrackColor, ZONE, ZONE_OPACITY};
use crate::view::repeats::repeats;
use crate::view::{lock_marks, note_slice, row_colors, silent_color};
use crate::zone_grips;
use ordrumbox_core::pattern_engine::loop_restart_step;
use ordrumbox_core::steps::{absolute_step, beat_ticks};
use ordrumbox_core::track::DEFAULT_STEPS_PER_BEAT;
use ordrumbox_core::{Pattern, Track};
use ordrumbox_logic::block::Zone;

mod notes;
mod track_row;
pub(super) use notes::NoteLook;
use notes::{draw_selected_note, flash_playing};
pub(crate) use notes::{flat_note_color, note_color};
#[cfg(test)]
pub(super) use track_row::draw_fx_marks;
use track_row::draw_track_row;

/// The beat ruler above the rows: each beat's number (the one playing lit),
/// a tick where it starts, and a dot per step of the focused track.
pub(super) fn draw_ruler(canvas: &mut Canvas, pattern: &Pattern, view: &View, layout: &Layout) {
    let scale = layout.scale;
    let y = layout.top - RULER_HEIGHT * scale;
    let steps_per_beat = view
        .cursor
        .and_then(|c| pattern.tracks.get(c.track))
        .or(pattern.tracks.first())
        .map_or(DEFAULT_STEPS_PER_BEAT, Track::steps_per_beat);
    let ruler = layout.ruler(steps_per_beat);
    ruler.draw_marks(canvas, &view.ruler_marks);
    let playing =
        view.playhead.map(|f| layout.start_beat + (f.clamp(0.0, 1.0) * f64::from(layout.beats)).floor() as i32);
    ruler.draw_beats(
        canvas,
        layout.start_beat..layout.start_beat + layout.beats,
        layout.total_beats,
        (playing, theme::on_ground(PLAYING)),
    );
    // The beats shown, left of the ruler, when the pattern has more.
    if layout.beats < layout.total_beats {
        let text = format!("{}-{}/{}", layout.start_beat + 1, layout.start_beat + layout.beats, layout.total_beats);
        canvas.text(layout.name_x, y, &text, scale, theme::muted());
    }
}

/// The pattern grid: the ruler, every row shown, the beat lines, the
/// add-track button, the scroll bars and the lane's name.
pub(super) fn draw_grid(canvas: &mut Canvas, pattern: &Pattern, view: &View, layout: &Layout) {
    let scale = layout.scale;
    let gap = scale.px();
    draw_ruler(canvas, pattern, view, layout);
    for (i, track) in pattern.tracks.iter().enumerate().skip(layout.rows().start).take(layout.tracks) {
        draw_track_row(canvas, track, i, view, layout);
    }

    // A line in the gap before each beat, across the rows: the beats stand
    // out whatever the theme's cell colours.
    let rows_h = (layout.tracks as i32 * layout.row).min(layout.bottom - layout.top) - gap;
    for beat in 1..layout.beats {
        canvas.fill_rect(layout.beat_x(beat) - gap, layout.top, gap, rows_h, theme::muted());
    }

    let add = layout.add_track_rect();
    canvas.fill_rect(add.x, add.y, add.w, add.h, theme::line());
    let label_x = add.x + (add.w - text_width(ADD_TRACK_LABEL, scale)) / 2;
    canvas.text(label_x, add.text_top(scale), ADD_TRACK_LABEL, scale, theme::text());

    draw_scroll_bar(canvas, layout);
    if let Some(bar) = layout.row_bar() {
        scroll_thumb::draw(canvas, bar, layout.row_thumb(bar), scale);
    }
    draw_lane_name(canvas, pattern, view, layout);

    if let Some(zone) = view.zone {
        draw_zone(canvas, &zone, layout);
    }
    draw_note_drop(canvas, pattern, view, layout);

    if let Some((from, to)) = view.track_drop.filter(|(from, to)| from != to) {
        // Where the track lands: above the row it takes moving up, below it moving down.
        let y = layout.row_top(if to > from { to + 1 } else { to });
        let right = layout.grid_left + layout.grid_width;
        canvas.fill_rect(
            layout.left - 4 * scale,
            y - scale.px(),
            right - layout.left + 4 * scale,
            2 * scale,
            theme::ACCENT,
        );
    }

    draw_lane(canvas, pattern, view, layout);

    if let Some(fraction) = view.playhead {
        let x = layout.grid_left + (fraction.clamp(0.0, 1.0) * f64::from(layout.grid_width)) as i32;
        let ruler_h = RULER_HEIGHT * scale;
        playhead::draw_line(canvas, x, (layout.top - ruler_h, ruler_h + rows_h), scale);
        let lane = layout.lane_rect();
        playhead::draw_line(canvas, x, (lane.y, lane.h), scale);
        playhead::draw_head(canvas, x, (layout.top - ruler_h, ruler_h), scale);
    }
}

/// Whether track `index` is the focused track: the cursor's.
fn focused_track(view: &View, index: usize) -> bool {
    view.cursor.is_some_and(|c| c.track == index)
}

/// The scroll bar of the beats shown, beside the add-track button: its
/// thumb, whose ends are the handles that zoom.
fn draw_scroll_bar(canvas: &mut Canvas, layout: &Layout) {
    let bar = layout.scroll_bar();
    let thumb = layout.bar_thumb();
    canvas.fill_rect(bar.x, bar.y, bar.w, bar.h, theme::cell());
    let color = if layout.beats < layout.total_beats { theme::muted() } else { theme::line() };
    canvas.fill_rect(thumb.0, bar.y + layout.scale.px(), thumb.1, bar.h - 2 * layout.scale.px(), color);
    scroll_thumb::draw_handles(canvas, bar, thumb, layout.scale);
}

/// The name of the track the lane shows, above its list, in its colour.
fn draw_lane_name(canvas: &mut Canvas, pattern: &Pattern, view: &View, layout: &Layout) {
    let Some(track) = view.lane.0.and_then(|t| pattern.tracks.get(t)) else { return };
    note_lane::draw_name(
        canvas,
        layout.lane_name_rect(),
        (&track.name, TrackColor::of(&track.name).color()),
        view.lane_lfo,
        layout.scale,
    );
    note_lane::draw_band_names(canvas, layout.lane_rect(), layout.lane_name_rect(), view.lane.1, layout.scale);
}

/// The step a note dragged would go to, outlined.
fn draw_note_drop(canvas: &mut Canvas, pattern: &Pattern, view: &View, layout: &Layout) {
    let Some(at) = view.note_drop.filter(|at| layout.rows().contains(&at.track)) else { return };
    let Some(track) = pattern.tracks.get(at.track) else { return };
    let grid = TrackSteps::new(track, at.track, layout);
    draw_step_outline(
        canvas,
        &grid,
        grid.local(absolute_step(at.beat, at.step, grid.steps_per_beat)),
        theme::selection(),
    );
}

/// The lane under the rows: the lane's setting of each note of the page, a
/// bar per note, side by side when several notes share a step. Without a
/// track, the lane is drawn empty.
pub(super) fn draw_lane(canvas: &mut Canvas, pattern: &Pattern, view: &View, layout: &Layout) {
    let (lane_track, lane) = view.lane;
    let track = lane_track.and_then(|t| pattern.tracks.get(t).map(|track| (t, track)));
    let steps_per_beat = track.map_or(PAGE_STEPS_PER_BEAT, |(_, track)| track.steps_per_beat());
    let bars = track.map(|(t, track)| {
        let selected = view.selected.filter(|&(st, _)| st == t).map(|(_, n)| n);
        let color = match theme::look() {
            Look::Flat => BarColor::PerNote(|note, _| flat_note_color(note)),
            Look::Cartoon => BarColor::Track(TrackColor::of(&track.name).color()),
        };
        LaneBars { track, lane, selected, color, lfo: view.lane_lfo }
    });
    crate::note_lane::draw_lane(canvas, &layout.lane_geometry(steps_per_beat), bars);
}

/// Where a track's steps are on the page, and the cell of each.
struct TrackSteps<'a> {
    layout: &'a Layout,
    look: NoteLook,
    steps_per_beat: i32,
    /// Steps on the page.
    steps: i64,
    /// The page's first step, absolute.
    start: i64,
    y: i32,
    height: i32,
}

impl<'a> TrackSteps<'a> {
    fn new(track: &Track, index: usize, layout: &'a Layout) -> Self {
        let steps_per_beat = track.steps_per_beat();
        Self {
            layout,
            look: NoteLook::new(track),
            steps_per_beat,
            steps: i64::from(layout.beats) * i64::from(steps_per_beat),
            start: i64::from(layout.start_beat) * i64::from(steps_per_beat),
            y: layout.row_top(index),
            height: layout.row - layout.scale.px(),
        }
    }

    fn gap(&self) -> i32 {
        self.layout.scale.px()
    }

    /// Ticks in a pass of the pattern, as the engine plays it.
    fn pattern_ticks(&self) -> i64 {
        beat_ticks(self.layout.total_beats)
    }

    /// The step of the page that the absolute step `absolute` is.
    fn local(&self, absolute: i64) -> i64 {
        absolute - self.start
    }

    fn on_page(&self, local: i64) -> bool {
        (0..self.steps).contains(&local)
    }

    /// The cell of page step `step`.
    fn cell(&self, step: i64) -> Rect {
        let x = self.layout.step_x(step, self.steps_per_beat);
        let width = (self.layout.step_x(step + 1, self.steps_per_beat) - x - self.gap()).max(1);
        Rect::new(x, self.y, width, self.height)
    }
}

/// The notes of `track` by page step, in the track's order: their indices.
fn notes_by_step(track: &Track, grid: &TrackSteps) -> Vec<Vec<usize>> {
    let mut by_step: Vec<Vec<usize>> = vec![Vec::new(); usize::try_from(grid.steps).unwrap_or(0)];
    for (n, note) in track.notes.iter().enumerate() {
        let local = grid.local(absolute_step(note.beat, note.step, grid.steps_per_beat));
        if let Some(slot) = usize::try_from(local).ok().and_then(|s| by_step.get_mut(s)) {
            slot.push(n);
        }
    }
    by_step
}

/// One track's steps, its notes lit by velocity, the cursor and the selection.
pub(super) fn draw_track_steps(canvas: &mut Canvas, track: &Track, index: usize, view: &View, layout: &Layout) {
    let is_silent = view.heard().is_silent(index);
    let mut grid = TrackSteps::new(track, index, layout);
    grid.look = grid.look.silent(is_silent);
    let color = TrackColor::of(&track.name).color();
    let gap = grid.gap();
    let focused = focused_track(view, index);
    let by_step = notes_by_step(track, &grid);
    let repeats: Vec<(i64, Rgb)> = repeats(track, grid.pattern_ticks())
        .into_iter()
        .map(|repeat| (grid.local(repeat.step), silent_color(repeat.color(color), theme::cell(), is_silent)))
        .filter(|&(local, _)| grid.on_page(local))
        .collect();
    for (step, notes) in by_step.iter().enumerate() {
        let step = step as i64;
        let cell = grid.cell(step);
        let steps_per_beat = i64::from(grid.steps_per_beat);
        let in_page = (i64::from(layout.start_beat) + step / steps_per_beat, step % steps_per_beat);
        canvas.fill_rect(cell.x, cell.y, cell.w, cell.h, row_colors::step(color, in_page, focused));
        let look = grid.look.stacked(cell, notes.len(), gap);
        for (i, note) in notes.iter().filter_map(|&n| track.notes.get(n)).enumerate() {
            let slice = note_slice(cell, i, notes.len(), gap);
            look.draw_note(canvas, slice, note, gap);
            for mark in lock_marks(slice, note, 2 * gap) {
                canvas.fill_rect(mark.x, mark.y, mark.w, mark.h, row_colors::lock_mark());
            }
        }
        for &(_, color) in repeats.iter().filter(|(at, _)| *at == step) {
            grid.look.draw_repeat(canvas, cell, color, gap);
        }
    }
    if let Some(fraction) = view.playhead.filter(|_| !is_silent) {
        let has_ghost = |step: i64| repeats.iter().any(|(at, _)| *at == step);
        flash_playing(canvas, &grid, fraction, (track, &by_step), has_ghost);
    }
    draw_loop_mark(canvas, track, &grid);

    if let Some(c) = view.cursor.filter(|c| c.track == index) {
        draw_step_outline(
            canvas,
            &grid,
            grid.local(absolute_step(c.beat, c.step, grid.steps_per_beat)),
            theme::on_ground(CURSOR),
        );
    }
    if let Some((_, n)) = view.selected.filter(|(t, _)| *t == index) {
        draw_selected_note(canvas, track, &grid, &by_step, n);
    }
}

/// A line where the track's loop starts over, when it is on the page.
fn draw_loop_mark(canvas: &mut Canvas, track: &Track, grid: &TrackSteps) {
    let Some(loop_steps) = loop_restart_step(track, grid.pattern_ticks()) else { return };
    let local = grid.local(loop_steps);
    if grid.on_page(local) {
        let gap = grid.gap();
        canvas.fill_rect(grid.cell(local).x - gap, grid.y, gap * 2, grid.height, theme::on_ground(LOOP_MARK));
    }
}

/// An outline round page step `local`, when it is on the page.
fn draw_step_outline(canvas: &mut Canvas, grid: &TrackSteps, local: i64, color: Rgb) {
    if grid.on_page(local) {
        stroke(canvas, grid.cell(local), (2 * grid.layout.scale).max(1), color);
    }
}

/// The zone over its rows and its time on the page: shaded, outlined, with
/// its grips.
pub(super) fn draw_zone(canvas: &mut Canvas, zone: &Zone, layout: &Layout) {
    let Some(r) = layout.zone_rect(zone) else { return };
    canvas.shade_rect(r.x, r.y, r.w, r.h, ZONE, ZONE_OPACITY);
    stroke(canvas, r, layout.scale.px(), ZONE);
    zone_grips::draw(canvas, r, layout.scale);
}
