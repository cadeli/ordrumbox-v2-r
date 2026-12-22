//! Drawing the pattern grid: the ruler, the rows and their steps, the
//! lane under them and the zone.

use super::layout::{ADD_TRACK_LABEL, Layout, RULER_HEIGHT, TrackBox};
use super::{
    AUTO, BarColor, CURSOR, LABEL_CHARS, LOOP_MARK, LaneBars, MUTE_ON, MuteSolo, PAGE_STEPS_PER_BEAT, PLAYING, SOLO_ON,
    View, mute_live_color,
};
use crate::canvas::{Canvas, Rgb, char_width, fit, text_width};
use crate::character::{Character, Mood, outline_width};
use crate::panel::{MENU_MARK, Rect, stroke};
use crate::scale::Scale;
use crate::scroll_thumb;
use crate::theme::{Look, ZONE, ZONE_OPACITY};
use crate::track_state::TrackState;
use crate::view::{lock_marks, note_slice, row_colors};
use crate::zone_grips;
use crate::{editors, font, theme};
use ordrumbox_core::note_positions::SubKind;
use ordrumbox_core::pattern_engine::{loop_restart_step, played_steps};
use ordrumbox_core::steps::{absolute_step, beat_ticks};
use ordrumbox_core::track::DEFAULT_STEPS_PER_BEAT;
use ordrumbox_core::{Note, Pattern, Track};
use ordrumbox_logic::block::Zone;

mod notes;
pub(super) use notes::NoteLook;
use notes::{draw_selected_note, flash_playing};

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
        canvas.fill_rect(x - scale.px(), layout.top, 2 * scale, rows_h, theme::on_ground(PLAYING));
        let lane = layout.lane_rect();
        canvas.fill_rect(x - scale.px(), lane.y, 2 * scale, lane.h, theme::on_ground(PLAYING));
    }
}

/// Whether track `index` is the focused track: the cursor's.
fn focused_track(view: &View, index: usize) -> bool {
    view.cursor.is_some_and(|c| c.track == index)
}

/// The band of a row: the whole of it, its steps included.
fn row_band(layout: &Layout, y: i32) -> Rect {
    let scale = layout.scale;
    let right = layout.grid_left + layout.grid_width;
    Rect::new(layout.left - 4 * scale, y, right - layout.left + 4 * scale, layout.row - scale.px())
}

/// Row `i` of the grid: its focus band and frame, VU stripe, switch boxes,
/// name and sound, the marks of its effects, then its steps.
fn draw_track_row(canvas: &mut Canvas, track: &Track, i: usize, view: &View, layout: &Layout) {
    let scale = layout.scale;
    let y = layout.row_top(i);
    let focused = focused_track(view, i);
    let band = row_band(layout, y);
    // The list's part of the row.
    let list = Rect::new(band.x, band.y, (layout.grid_left - scale.px() - band.x).max(0), band.h);
    for (r, color) in [(band, row_colors::band(i, focused)), (list, row_colors::list(i))] {
        if let Some(color) = color {
            canvas.fill_rect(r.x, r.y, r.w, r.h, color);
        }
    }
    draw_vu_stripe(canvas, i, y, view, layout);
    let mute = draw_switches(canvas, track, i, view, layout);
    let color = if mute {
        theme::muted()
    } else if TrackState::of(track) == TrackState::Auto {
        AUTO
    } else if focused {
        theme::track(i)
    } else {
        theme::text()
    };
    draw_track_name(canvas, track, i, y, row_colors::name(color), view, layout);
    draw_fx_marks(canvas, track, i, layout);
    draw_face(canvas, track, (i, mute), view, layout);
    draw_track_steps(canvas, track, i, view, layout);
    if focused {
        // Framed where the user is.
        stroke(canvas, list, (2 * scale).max(1), row_colors::name(theme::ACCENT));
    }
}

/// The level a track's character opens its eyes at.
const AWAKE_LEVEL: f32 = 0.05;

/// The character of row `i` over its volume slider, in the cartoon look, in
/// the colour of its notes: up and wide-eyed while the track sounds, asleep
/// when it is muted.
fn draw_face(canvas: &mut Canvas, track: &Track, (i, is_muted): (usize, bool), view: &View, layout: &Layout) {
    let Some(face) = layout.face_rect(i).filter(|_| theme::look() == Look::Cartoon) else { return };
    let mood = match view.levels.get(i) {
        _ if is_muted => Mood::Asleep,
        Some(&level) if level > AWAKE_LEVEL => Mood::Playing,
        _ => Mood::Idle,
    };
    let hop = layout.scale.px();
    let half = f64::from(face.w - hop) / 2.0;
    // It rests a pixel lower than it jumps.
    let y = face.y + if mood == Mood::Playing { 0 } else { hop };
    let center = (f64::from(face.x) + f64::from(face.w) / 2.0, f64::from(y) + half);
    let color = theme::row_note(i, theme::LIVE);
    Character::of(&track.name).draw_face(canvas, center, half - outline_width(half), color, mood);
}

/// Under the volume slider's handle, a mark per effect of the track editor's
/// FX tab, in its order, lit when the effect is on (dim when off, so they never
/// move); left out of a row too short for them.
pub(super) fn draw_fx_marks(canvas: &mut Canvas, track: &Track, i: usize, layout: &Layout) {
    for (effect, on) in editors::fx_lit(track).into_iter().enumerate() {
        let Some(mark) = layout.fx_mark_rect(i, effect) else { return };
        canvas.fill_rect(mark.x, mark.y, mark.w, mark.h, row_colors::fx_mark(i, on));
    }
}

/// How much of the background a ghost of the loop takes over its track's colour.
const LOOP_GHOST_SHARE: f64 = 0.3;
/// Font pixels across a switch box per pixel of letter scale (its letters fit 10 across).
const SWITCH_LETTER_WIDTH: i32 = 10;
/// The height of a track name's highlight, font pixels: a line of text and its margins.
const NAME_HIGHLIGHT_HEIGHT: i32 = 12;

/// The track's VU meter stripe (level from the audio engine).
fn draw_vu_stripe(canvas: &mut Canvas, i: usize, y: i32, view: &View, layout: &Layout) {
    let gap = layout.scale.px();
    let stripe_x = layout.vu_stripe_x();
    let stripe_w = 3 * layout.scale;
    let stripe_top = y + gap;
    let stripe_h = layout.row - 3 * gap;
    let level = view.levels.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0);
    let (lit, back) = row_colors::level(i);
    canvas.fill_rect(stripe_x, stripe_top, stripe_w, stripe_h, back);
    let fill_h = (f64::from(stripe_h) * f64::from(level)).round() as i32;
    if fill_h > 0 {
        canvas.fill_rect(stripe_x, stripe_top + stripe_h - fill_h, stripe_w, fill_h, lit);
    }
}

/// The switch boxes of row `i`: mute and solo, and under them auto and lock;
/// whether the track is muted (by itself or by the MIDI controls).
fn draw_switches(canvas: &mut Canvas, track: &Track, i: usize, view: &View, layout: &Layout) -> bool {
    // A mute from the MIDI controls is lit in its own colour: the track's own stays off.
    let live_mute = ordrumbox_engine::host_muted(view.live_muted, i);
    // The song's lanes, while it plays, else the track's own.
    let shown = view.switches.get(i).copied().unwrap_or(MuteSolo { mute: track.mute, solo: track.solo });
    let taken = view.switches_taken_back.get(i).copied().unwrap_or_default();
    let mute = shown.mute || live_mute;
    let mute_color = if shown.mute { MUTE_ON } else { mute_live_color() };
    let state = TrackState::of(track);
    let boxes = [
        (TrackBox::Mute, mute.then_some(mute_color), taken.mute),
        (TrackBox::Solo, shown.solo.then_some(SOLO_ON), taken.solo),
        (TrackBox::Auto, (state == TrackState::Auto).then_some(AUTO), false),
        (TrackBox::Lock, (state == TrackState::Locked).then(theme::muted), false),
    ];
    for (b, lit, is_taken_back) in boxes {
        draw_switch_box(canvas, layout.box_rect(i, b), b.label(), (lit, row_colors::switch_off(i)), is_taken_back);
    }
    mute
}

/// One switch box: filled with `lit` when on, else with `off` (its ground, its letter's colour), its label centred when it fits,
/// and a corner mark when its lane's control took it back.
fn draw_switch_box(
    canvas: &mut Canvas,
    r: Rect,
    label: &str,
    (lit, off): (Option<Rgb>, (Rgb, Rgb)),
    is_taken_back: bool,
) {
    canvas.fill_rect(r.x, r.y, r.w, r.h, lit.unwrap_or(off.0));
    let letter_scale = Scale::whole((r.w / SWITCH_LETTER_WIDTH).max(1));
    let inset = (r.w - 8 * letter_scale) / 2;
    if inset >= 0 {
        let letter_color = if lit.is_some() { theme::on_accent(theme::bg()) } else { off.1 };
        canvas.text(r.x + inset, r.y + inset, label, letter_scale, letter_color);
    }
    if is_taken_back {
        // Taken back from its lane: a corner mark, as on the panels' controls.
        let mark = (r.w / 3).max(1);
        canvas.fill_rect(r.right() - mark, r.y, mark, mark, theme::TAKEN_BACK);
    }
}

/// The name of row `i` in `color`, and under it, in the regular font, what the
/// track plays: its kit, then its sample, as many lines as the row has room
/// for, the sample's first (all of it in the name's tooltip). The room alone
/// sets the lines, so the name never moves with the sound.
fn draw_track_name(canvas: &mut Canvas, track: &Track, i: usize, y: i32, color: Rgb, view: &View, layout: &Layout) {
    let scale = layout.scale;
    let text_h = font::SIZE * scale;
    let sound_h = text_h + 2 * scale;
    let lines = usize::try_from((layout.row - text_h) / sound_h.max(1)).unwrap_or(0).min(2);
    let label_y = y + (layout.row - text_h - lines as i32 * sound_h) / 2;
    if let Some(sound) = view.sounds.get(i) {
        let width = layout.volume_x - layout.name_x - 4 * scale;
        let chars = usize::try_from(width / char_width(scale).max(1)).unwrap_or(0);
        let shown =
            [(&sound.source, row_colors::name(theme::disabled())), (&sound.name, row_colors::name(theme::muted()))];
        for (line, (text, color)) in shown[2 - lines..].iter().enumerate() {
            let text: String = text.chars().take(chars).collect();
            let line_y = label_y + sound_h + line as i32 * sound_h;
            canvas.text(layout.name_x, line_y, &text, scale, *color);
        }
    }
    let end = layout.volume_x - 4 * scale;
    let mark_w = text_width(MENU_MARK, layout.scale);
    let room = end - layout.name_x;
    let chars = usize::try_from(room / char_width(scale).max(1)).unwrap_or(0).min(LABEL_CHARS);
    let label: String = track.name.chars().take(chars).collect();
    if view.hovered_track == Some(i) {
        // Under the pointer: a lighter name, the mark of its menu at the end of the name's room.
        canvas.fill_rect(
            layout.name_x - 2 * scale,
            label_y - 2 * scale,
            end - layout.name_x + 2 * scale,
            NAME_HIGHLIGHT_HEIGHT * scale,
            theme::highlight(),
        );
        canvas.text(end - mark_w, label_y, MENU_MARK, layout.scale, theme::muted());
    }
    canvas.text(layout.name_x, label_y, &label, layout.scale, color);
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
    let Some((t, track)) = view.lane.0.and_then(|t| pattern.tracks.get(t).map(|track| (t, track))) else { return };
    let r = layout.lane_name_rect();
    let name = fit(&format!("LANE: {}", track.name), r.w, layout.scale);
    canvas.text(r.x, r.y + (r.h - 8 * layout.scale) / 2, &name, layout.scale, theme::on_ground(theme::track(t)));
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
    let bars = track.and_then(|(t, track)| {
        let prop = editors::lane_prop(lane)?;
        let selected = view.selected.filter(|&(st, _)| st == t).map(|(_, n)| n);
        Some(LaneBars { track, prop, selected, color: BarColor::Track(theme::track(t)) })
    });
    crate::view::draw_lane(canvas, &layout.lane_geometry(steps_per_beat), bars);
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
            look: NoteLook::new(track, index),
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

/// The sub-events (retriggers, arpeggio steps, euclidean fills) that the
/// notes produce on the page, by page step.
fn sub_note_ghosts<'a>(track: &'a Track, grid: &TrackSteps) -> Vec<(i64, SubKind, &'a Note)> {
    let track_total = track.step_count();
    let span = ordrumbox_core::pattern_engine::SpanResolver::new(track);
    let mut rng = ordrumbox_core::Rng::new(0);
    let mut ghosts = Vec::new();
    for note in &track.notes {
        for sub in ordrumbox_core::note_positions::sub_positions(note, track, track_total, &span, &mut rng) {
            let local = grid.local(sub.step);
            if grid.on_page(local) {
                ghosts.push((local, sub.kind, note));
            }
        }
    }
    ghosts
}

/// The notes that re-trigger when the track loops at its `loop_steps`, by
/// page step.
fn loop_ghosts<'a>(track: &'a Track, grid: &TrackSteps) -> Vec<(i64, &'a Note)> {
    let mut ghosts = Vec::new();
    for note in &track.notes {
        let base = absolute_step(note.beat, note.step, grid.steps_per_beat);
        let repeats = played_steps(track, base, grid.pattern_ticks()).into_iter().filter(|&at| at != base);
        ghosts.extend(repeats.map(|at| grid.local(at)).filter(|&local| grid.on_page(local)).map(|local| (local, note)));
    }
    ghosts
}

/// One track's steps, its notes lit by velocity, the cursor and the selection.
pub(super) fn draw_track_steps(canvas: &mut Canvas, track: &Track, index: usize, view: &View, layout: &Layout) {
    let grid = TrackSteps::new(track, index, layout);
    let gap = grid.gap();
    let focused = focused_track(view, index);
    let by_step = notes_by_step(track, &grid);
    let ghosts = sub_note_ghosts(track, &grid);
    let loop_ghosts = loop_ghosts(track, &grid);
    for (step, notes) in by_step.iter().enumerate() {
        let step = step as i64;
        let cell = grid.cell(step);
        let steps_per_beat = i64::from(grid.steps_per_beat);
        let in_page = (i64::from(layout.start_beat) + step / steps_per_beat, step % steps_per_beat);
        canvas.fill_rect(cell.x, cell.y, cell.w, cell.h, row_colors::step(index, in_page, focused));
        let look = grid.look.stacked(cell, notes.len(), gap);
        for (i, note) in notes.iter().filter_map(|&n| track.notes.get(n)).enumerate() {
            let slice = note_slice(cell, i, notes.len(), gap);
            look.draw_note(canvas, slice, note, gap);
            for mark in lock_marks(slice, note, 2 * gap) {
                canvas.fill_rect(mark.x, mark.y, mark.w, mark.h, row_colors::lock_mark());
            }
        }
        for (_, kind, ghost) in ghosts.iter().filter(|(at, _, _)| *at == step) {
            let color = match kind {
                SubKind::Euclidean => theme::GENERATED,
                SubKind::Retrigger => theme::muted(),
            };
            grid.look.draw_repeat(canvas, cell, theme::note(color, ghost.velocity), gap);
        }
        for (_, ghost) in loop_ghosts.iter().filter(|(at, _)| *at == step) {
            let color = theme::note(theme::mix(theme::track(index), theme::bg(), LOOP_GHOST_SHARE), ghost.velocity);
            grid.look.draw_repeat(canvas, cell, color, gap);
        }
    }
    if let Some(fraction) = view.playhead {
        let has_ghost =
            |step: i64| ghosts.iter().any(|(at, _, _)| *at == step) || loop_ghosts.iter().any(|(at, _)| *at == step);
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
