//! Drawing the piano roll: the keys and rows, the step columns, the notes
//! and their ghosts, the zone, the cursor and the playhead.

use ordrumbox_core::scales::OCTAVE;

use super::*;
use crate::note_lane::{BarColor, LaneBars};
use crate::note_look::flat_note_color;
use crate::note_look::{PLAYING_LIGHT, draw_ghost, note_gradient};
use crate::theme::Look;
use crate::{font, playhead, zone_grips};

/// Draw the piano roll; the list beside its title names the track.
pub fn draw(canvas: &mut Canvas, view: &RollView, layout: &RollLayout) {
    let s = layout.scale;
    canvas.text(layout.title.x, layout.title.y, TITLE, s, theme::text());
    draw_scroll_bar(canvas, view, layout);

    let (start, end) = view.page_steps();
    let first_row = layout.first_row(view);
    let grid_h = (view.top_row - first_row + 1) * layout.row;
    draw_ruler(canvas, view, layout);
    draw_rows(canvas, view, layout);
    draw_columns(canvas, view, layout, grid_h);
    // The loop point.
    if let Some(loop_steps) = view.track.loop_steps.map(i64::from).filter(|&l| l > start && l <= end) {
        canvas.fill_rect(
            layout.step_x(view, loop_steps) - s.px(),
            layout.grid.y,
            2 * s,
            grid_h,
            theme::on_ground(LOOP_MARK),
        );
    }
    draw_ghosts(canvas, view, layout);
    for n in 0..view.track.notes.len() {
        if let Some(r) = layout.note_rect(view, n) {
            match theme::look() {
                Look::Flat => draw_note(canvas, view, n, r, s),
                Look::Cartoon => cartoon::draw_note(canvas, view, n, r, s),
            }
        }
    }
    if let Some(zone) = &view.zone {
        draw_zone(canvas, view, layout, zone);
    }
    // The cursor, when no note is selected.
    if let Some((step, row)) = view.cursor.filter(|_| view.selected.is_none())
        && step >= start
        && step < end
        && layout.is_row_shown(view, row)
    {
        let r = Rect::new(layout.step_x(view, step), layout.row_y(view.top_row, row), layout.cell, layout.row);
        stroke(canvas, r, 2 * s, theme::on_ground(CURSOR));
    }
    draw_lane(canvas, view, layout);
    draw_playhead(canvas, view, layout, grid_h);
    draw_lane_name(canvas, view, layout);
    if first_row > 0 || view.top_row < ROLL_KEY_COUNT - 1 {
        let hint = format!("{} - {}", key_name(row_midi(view.top_row)), key_name(row_midi(first_row)));
        canvas.text(layout.keys.x, layout.grid.y + grid_h + 4 * s, &hint, s, theme::muted());
    }
}

/// The beats' scroll bar under the grid, its thumb ends the handles that
/// zoom, and which beats are shown at the right of the title when not all.
fn draw_scroll_bar(canvas: &mut Canvas, view: &RollView, layout: &RollLayout) {
    let s = layout.scale;
    let (bar, thumb) = (layout.bar, layout.bar_thumb(view));
    canvas.fill_rect(bar.x, bar.y, bar.w, bar.h, theme::cell_beat());
    let shown = layout.shown(view) as i32;
    let color = if shown < view.beat_count { theme::muted() } else { theme::line() };
    canvas.fill_rect(thumb.0, bar.y + s.px(), thumb.1, bar.h - 2 * s.px(), color);
    scroll_thumb::draw_handles(canvas, bar, thumb, s);
    if shown < view.beat_count {
        let first = view.page_steps().0 / i64::from(view.track.steps_per_beat()) + 1;
        let beats_shown = format!("{first}-{}/{}", first - 1 + i64::from(shown), view.beat_count);
        let x = layout.title.right() - text_width(&beats_shown, s);
        canvas.text(x, layout.title.y, &beats_shown, s, theme::text());
    }
}

/// The playhead over the ruler, the grid (`grid_h` high) and the lane, while it is on the page.
fn draw_playhead(canvas: &mut Canvas, view: &RollView, layout: &RollLayout, grid_h: i32) {
    let (start, end) = view.page_steps();
    if view.playhead.is_none_or(|step| step < start || step >= end) {
        return;
    }
    let (ruler, s) = (layout.pattern_ruler(view), layout.scale);
    let (x, top) = (ruler.x_of(view.played_tick), ruler.rect.y);
    playhead::draw_line(canvas, x, (top, layout.grid.y + grid_h - top), s);
    playhead::draw_line(canvas, x, (layout.lane.y, layout.lane.h), s);
    playhead::draw_head(canvas, x, (top, ruler.rect.h), s);
}

/// The ruler over the grid: the loop and the play cursor, then its beats.
fn draw_ruler(canvas: &mut Canvas, view: &RollView, layout: &RollLayout) {
    let ruler = layout.pattern_ruler(view);
    ruler.draw_marks(canvas, &view.ruler_marks);
    let steps_per_beat = i64::from(view.track.steps_per_beat());
    let (start, end) = view.page_steps();
    let beats = (start / steps_per_beat) as i32..((end + steps_per_beat - 1) / steps_per_beat) as i32;
    let playing = view.playhead.map(|p| (p / steps_per_beat) as i32);
    ruler.draw_beats(canvas, beats, view.beat_count, (playing, theme::on_ground(PLAYING)));
}

/// The keys and the row backgrounds, an octave line under each C.
fn draw_rows(canvas: &mut Canvas, view: &RollView, layout: &RollLayout) {
    let s = layout.scale;
    let (start, end) = view.page_steps();
    let width = (end - start) as i32 * layout.cell;
    if theme::look() == Look::Cartoon {
        return cartoon::draw_rows(canvas, view, layout, width);
    }
    for row in layout.first_row(view)..=view.top_row {
        let y = layout.row_y(view.top_row, row);
        let midi = row_midi(row);
        let pitch_class = midi.rem_euclid(OCTAVE);
        let black = BLACK_KEYS.contains(&pitch_class);
        let c = pitch_class == 0;
        let k = layout.keys;
        canvas.fill_rect(k.x, y, k.w - s.px(), layout.row - s.px(), if black { theme::panel() } else { theme::text() });
        if c {
            let name = key_name(midi);
            canvas.text(
                k.right() - 8 * s - text_width(&name, s),
                font::line_top(y, layout.row, s),
                &name,
                s,
                theme::bg(),
            );
        }
        let row_color = if black {
            theme::panel_2()
        } else if c {
            row_c_color()
        } else {
            theme::cell()
        };
        canvas.fill_rect(layout.grid.x, y, width, layout.row, row_color);
        if c {
            canvas.fill_rect(layout.grid.x, y + layout.row - s.px(), width, s.px(), octave_color());
        }
    }
}

/// The step columns: beats, half beats, steps.
fn draw_columns(canvas: &mut Canvas, view: &RollView, layout: &RollLayout, grid_h: i32) {
    let steps_per_beat = view.track.steps_per_beat();
    let (start, end) = view.page_steps();
    for step in start..end {
        let in_beat = (step % i64::from(steps_per_beat)) as i32;
        let color = if in_beat == 0 {
            theme::line()
        } else if steps_per_beat >= 4 && in_beat * 2 == steps_per_beat {
            theme::cell_beat()
        } else {
            theme::panel_2()
        };
        canvas.fill_rect(layout.step_x(view, step), layout.grid.y, layout.scale.px(), grid_h, color);
    }
}

/// The repeats a note makes (euclidean, retriggers), as small squares.
fn draw_ghosts(canvas: &mut Canvas, view: &RollView, layout: &RollLayout) {
    let (start, end) = view.page_steps();
    for (n, note) in view.track.notes.iter().enumerate() {
        let row = note_row(note, view.track);
        for sub in &view.subs[n] {
            let ghost_row = row + sub.pitch_offset.round() as i32;
            if sub.step < start || sub.step >= end || !layout.is_row_shown(view, ghost_row) {
                continue;
            }
            let (x, y) = (layout.step_x(view, sub.step), layout.row_y(view.top_row, ghost_row));
            let base = match (sub.kind, theme::look()) {
                (SubKind::Euclidean, _) => theme::GENERATED,
                (_, Look::Flat) => theme::muted(),
                (_, Look::Cartoon) => theme::cartoon::pitch(row_midi(ghost_row)),
            };
            let cell = Rect::new(x, y, layout.cell, layout.row);
            draw_ghost(canvas, cell, theme::note(base, note.velocity), layout.scale.px());
        }
    }
}

/// Note `n` in `r`: its relief, its ring when selected, its velocity bar and
/// its trigger marker.
fn draw_note(canvas: &mut Canvas, view: &RollView, n: usize, r: Rect, s: Scale) {
    let note = &view.track.notes[n];
    let lit = view.playhead.is_some_and(|step| view.is_sounding(n, step));
    let base = flat_note_color(note);
    let base = if lit { theme::mix(base, theme::WHITE, PLAYING_LIGHT) } else { base };
    let color = theme::mix(theme::bg(), base, note_opacity(note.velocity.clamp(0.0, 1.0)));
    let radius = (2 * s.px()).min(r.w / 2).min(r.h / 2);
    let selected = view.selected == Some(n);
    // A playing note glows in the margin around it.
    if lit {
        canvas.shade_rect(r.x - s.px(), r.y - s.px(), r.w + 2 * s, r.h + 2 * s, PLAYING, NOTE_GLOW);
    }
    // Relief: a soft shadow in the margin below, a gradient, a light top edge.
    canvas.shade_rect(r.x + radius, r.bottom(), r.w - 2 * radius, s.px(), theme::BLACK, NOTE_SHADOW);
    // A selected note is ringed: a white rounded shape, the note drawn inside it.
    let body = if selected {
        let ring = s.px();
        crate::panel::fill_rounded(canvas, r, theme::selection(), radius);
        Rect::new(r.x + ring, r.y + ring, r.w - 2 * ring, r.h - 2 * ring)
    } else {
        r
    };
    let corner = (radius - if selected { s.px() } else { 0 }).max(0);
    canvas.fill_rounded_gradient(body.x, body.y, body.w, body.h, note_gradient(color, lit), corner);
    canvas.shade_rect(body.x + radius, body.y, body.w - 2 * radius, s.px(), theme::WHITE, NOTE_SHEEN);
    // The velocity, as a bar along the bottom edge.
    let bar = ((f64::from(body.w - 2 * radius) * note.velocity.clamp(0.0, 1.0)).round() as i32).max(s.px());
    canvas.shade_rect(body.x + radius, body.bottom() - 2 * s, bar, s.px(), theme::WHITE, VELOCITY_BAR);
    // The trigger kind, a marker in the top right corner: probability wins over the cycle.
    let size = 3 * s.px();
    let (mx, my) = (body.right() - size - s.px(), body.y + s.px());
    if note.probability < 1.0 {
        canvas.fill_rounded_gradient(mx, my, size, size, (TRIG_RAND, TRIG_RAND), size / 2);
    } else if note.cycle > 1 {
        diamond(canvas, mx, my, size, TRIG_FIXED);
    }
}

/// The zone over its steps and its rows on the page: shaded, outlined, with
/// its grips.
fn draw_zone(canvas: &mut Canvas, view: &RollView, layout: &RollLayout, zone: &RollSpan) {
    let Some(r) = layout.zone_rect(view, zone) else { return };
    canvas.shade_rect(r.x, r.y, r.w, r.h, ZONE, ZONE_OPACITY);
    stroke(canvas, r, layout.scale.px(), ZONE);
    zone_grips::draw(canvas, r, layout.scale);
}

/// The lane under the grid: one setting of each note of the page, a bar per
/// note, side by side when several notes share a step.
fn draw_lane(canvas: &mut Canvas, view: &RollView, layout: &RollLayout) {
    let color = match theme::look() {
        Look::Flat => BarColor::PerNote(|note, _| flat_note_color(note)),
        Look::Cartoon => BarColor::PerNote(super::cartoon::note_color),
    };
    let bars = LaneBars { track: view.track, lane: view.lane, selected: view.selected, color, lfo: view.lane_lfo };
    crate::note_lane::draw_lane(canvas, &layout.lane_geometry(view), Some(bars));
}

/// The name of the track the lane shows, above its list, in its colour.
fn draw_lane_name(canvas: &mut Canvas, view: &RollView, layout: &RollLayout) {
    let name = note_lane::name_rect(layout.lane_select_rect(), layout.scale);
    if name.y >= layout.lane.y {
        note_lane::draw_name(canvas, name, (&view.track.name, view.color), view.lane_lfo, layout.scale);
        note_lane::draw_band_names(canvas, layout.lane, name, view.lane, layout.scale);
    }
}

/// A diamond filling the `size` square at `(x, y)`.
fn diamond(canvas: &mut Canvas, x: i32, y: i32, size: i32, color: Rgb) {
    let half = size / 2;
    for row in 0..size {
        let inset = (half - row).abs().min(half);
        canvas.fill_rect(x + inset, y + row, size - 2 * inset, 1, color);
    }
}
