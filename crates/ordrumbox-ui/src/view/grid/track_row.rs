//! A row of the grid: its band, and the list's part of it at the left of its
//! steps (the level, the switches, the name and its sound, the effects, the face).

use super::{draw_track_steps, focused_track};
use crate::canvas::{Canvas, chars_width, fit, text_width};
use crate::character::{Character, Mood, outline_width};
use crate::panel::{MENU_MARK, stroke};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{Look, Rgb, TrackColor};
use crate::track_list::mood;
use crate::track_state::TrackState;
use crate::track_switches::TrackBox;
use crate::view::layout::Layout;
use crate::view::{AUTO, LABEL_CHARS, MUTE_ON, SOLO_ON, View, mute_live_color, row_colors};
use crate::{editors, font, theme};
use ordrumbox_core::Track;

/// The band of a row: the whole of it, its steps included.
fn row_band(layout: &Layout, y: i32) -> Rect {
    let scale = layout.scale;
    let right = layout.grid_left + layout.grid_width;
    Rect::new(layout.left - 4 * scale, y, right - layout.left + 4 * scale, layout.row - scale.px())
}

/// Row `i` of the grid: its focus band and frame, VU stripe, switch boxes,
/// name and sound, the marks of its effects, then its steps.
pub(super) fn draw_track_row(canvas: &mut Canvas, track: &Track, i: usize, view: &View, layout: &Layout) {
    let scale = layout.scale;
    let y = layout.row_top(i);
    let focused = focused_track(view, i);
    let band = row_band(layout, y);
    let row_color = TrackColor::of(&track.name).color();
    // The list's part of the row.
    let list = Rect::new(band.x, band.y, (layout.grid_left - scale.px() - band.x).max(0), band.h);
    for (r, color) in [(band, row_colors::band(row_color, focused)), (list, row_colors::list(row_color))] {
        if let Some(color) = color {
            canvas.fill_rect(r.x, r.y, r.w, r.h, color);
        }
    }
    draw_vu_stripe(canvas, (i, row_color), y, view, layout);
    draw_switches(canvas, track, i, view, layout);
    let is_silent = view.heard().is_silent(i);
    let color = if is_silent {
        theme::muted()
    } else if TrackState::of(track) == TrackState::Auto {
        AUTO
    } else if focused {
        row_color
    } else {
        theme::text()
    };
    draw_track_name(canvas, track, i, y, row_colors::name(color), view, layout);
    draw_fx_marks(canvas, track, i, layout);
    draw_face(canvas, track, (i, is_silent), view, layout);
    draw_track_steps(canvas, track, i, view, layout);
    if focused {
        // Framed where the user is.
        stroke(canvas, list, (2 * scale).max(1), theme::selection());
    }
}

/// The character of row `i` over its volume slider, in the cartoon look, in
/// the colour of its notes: up and wide-eyed while the track sounds, asleep
/// when it `is_silent`.
fn draw_face(canvas: &mut Canvas, track: &Track, (i, is_silent): (usize, bool), view: &View, layout: &Layout) {
    let Some(face) = layout.face_rect(i).filter(|_| theme::look() == Look::Cartoon) else { return };
    let mood = mood(is_silent, view.levels.get(i).copied().unwrap_or(0.0));
    let hop = layout.scale.px();
    let half = f64::from(face.w - hop) / 2.0;
    // It rests a pixel lower than it jumps.
    let y = face.y + if mood == Mood::Playing { 0 } else { hop };
    let center = (f64::from(face.x) + f64::from(face.w) / 2.0, f64::from(y) + half);
    let color = TrackColor::of(&track.name).face(theme::LIVE);
    Character::of(&track.name).draw_face(canvas, center, half - outline_width(half), color, mood);
}

/// Under the volume slider's handle, a mark per effect of the track editor's
/// FX tab, in its order, lit when the effect is on (dim when off, so they never
/// move); left out of a row too short for them.
pub(in crate::view) fn draw_fx_marks(canvas: &mut Canvas, track: &Track, i: usize, layout: &Layout) {
    let color = TrackColor::of(&track.name).color();
    for (effect, on) in editors::fx_lit(track).into_iter().enumerate() {
        let Some(mark) = layout.fx_mark_rect(i, effect) else { return };
        canvas.fill_rect(mark.x, mark.y, mark.w, mark.h, row_colors::fx_mark(color, on));
    }
}

/// Font pixels across a switch box per pixel of letter scale (its letters fit 10 across).
const SWITCH_LETTER_WIDTH: i32 = 10;
/// How far to white the letter of a cartoon box that is on goes, from its colour.
const LIT_LETTER_LIGHT: f64 = 0.45;
/// The height of a track name's highlight, font pixels: a line of text and its margins.
const NAME_HIGHLIGHT_HEIGHT: i32 = 12;

/// The width of the VU stripe, in scale units: what the margin leaves it.
const VU_WIDTH: i32 = 4;

/// The track's VU meter stripe (level from the audio engine).
fn draw_vu_stripe(canvas: &mut Canvas, (i, color): (usize, Rgb), y: i32, view: &View, layout: &Layout) {
    let gap = layout.scale.px();
    let stripe_x = layout.vu_stripe_x();
    let stripe_w = VU_WIDTH * layout.scale;
    let stripe_top = y + gap;
    let stripe_h = layout.row - 3 * gap;
    let level = view.levels.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0);
    let (lit, back) = row_colors::level(color);
    canvas.fill_rect(stripe_x, stripe_top, stripe_w, stripe_h, back);
    let fill_h = (f64::from(stripe_h) * f64::from(level)).round() as i32;
    if fill_h > 0 {
        canvas.fill_rect(stripe_x, stripe_top + stripe_h - fill_h, stripe_w, fill_h, lit);
    }
}

/// The switch boxes of row `i`: mute and solo, and under them auto and lock.
fn draw_switches(canvas: &mut Canvas, track: &Track, i: usize, view: &View, layout: &Layout) {
    // A mute from the MIDI controls is lit in its own colour: the track's own stays off.
    let live_mute = ordrumbox_engine::host_muted(view.live_muted, i);
    let shown = view.switches.get(i).copied().unwrap_or_default();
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
    let off = row_colors::switch_off(TrackColor::of(&track.name).color());
    for (b, lit, is_taken_back) in boxes {
        draw_switch_box(canvas, layout.box_rect(i, b), b.label(), (lit, off), is_taken_back);
    }
}

/// One switch box: filled with `lit` when on (its letter in it in the cartoon look), else with `off` (its ground, its letter's colour), its label centred when it fits,
/// and a corner mark when its lane's control took it back.
fn draw_switch_box(
    canvas: &mut Canvas,
    r: Rect,
    label: &str,
    (lit, off): (Option<Rgb>, (Rgb, Rgb)),
    is_taken_back: bool,
) {
    let (ground, letter_color) = match (lit, theme::look()) {
        (None, _) => off,
        (Some(lit), Look::Flat) => (lit, theme::on_accent(theme::bg())),
        // On ink: the red of a mute is that of a red row too.
        (Some(lit), Look::Cartoon) => (theme::ink(), theme::mix(lit, theme::WHITE, LIT_LETTER_LIGHT)),
    };
    canvas.fill_rect(r.x, r.y, r.w, r.h, ground);
    let letter_scale = Scale::whole((r.w / SWITCH_LETTER_WIDTH).max(1));
    let inset = (r.w - 8 * letter_scale) / 2;
    if inset >= 0 {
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
        let shown =
            [(&sound.source, row_colors::name(theme::disabled())), (&sound.name, row_colors::name(theme::muted()))];
        for (line, (text, color)) in shown[2 - lines..].iter().enumerate() {
            let text = fit(text, width, scale);
            let line_y = label_y + sound_h + line as i32 * sound_h;
            canvas.text(layout.name_x, line_y, &text, scale, *color);
        }
    }
    let end = layout.volume_x - 4 * scale;
    let mark_w = text_width(MENU_MARK, layout.scale);
    let room = (end - layout.name_x).min(chars_width(LABEL_CHARS, scale));
    let label = fit(&track.name, room, scale);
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
