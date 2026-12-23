//! The piano roll in the cartoon look: a colour per pitch, on the keys, on
//! the rows and on the notes, which are pills that open their eyes while they
//! sound. All in the place of the flat ones.

use super::{BLACK_KEYS, RollLayout, RollView, note_midi, note_opacity, row_midi};
use crate::canvas::Canvas;
use crate::character::{Mood, draw_eyes};
use crate::panel::{Rect, fill_rounded};
use crate::scale::Scale;
use crate::theme::{self, Rgb, WHITE};
use crate::{font, theme::cartoon::pitch};
use ordrumbox_core::midi_keys::key_name;
use ordrumbox_core::scales::OCTAVE;
use ordrumbox_core::{Note, Track};

/// How much of its pitch's colour a row takes.
const ROW_TINT: f64 = 0.24;
/// How far in a black key and its row are, above and below (at scale 1), and
/// the share of the keyboard a black key goes across.
const BLACK_INSET: i32 = 3;
const BLACK_KEY_SHARE: f64 = 0.62;
/// The corner radius of a key and of its row (at scale 1).
const KEY_RADIUS: i32 = 4;
/// Opacity (0–255) of the column being played, and of what marks a note's
/// velocity and its right edge.
const PLAYHEAD: u8 = 46;
const NOTE_MARK: u8 = 110;
/// The narrowest a note with eyes is, in heights of the note.
const FACE_WIDTH: f64 = 1.6;

/// The keys and the rows of the grid, `width` pixels across: each white key
/// and its row in its pitch's colour, the black ones thinner between them.
pub(super) fn draw_rows(canvas: &mut Canvas, view: &RollView, layout: &RollLayout, width: i32) {
    let s = layout.scale;
    let (keys, t, radius) = (layout.keys, s.px(), KEY_RADIUS * s);
    let (first, count) = (layout.first_row(view), view.top_row - layout.first_row(view) + 1);
    let ground = Rect::new(keys.x, layout.grid.y, keys.w + width, count * layout.row);
    fill_rounded(canvas, ground.inset(-2 * t), theme::panel(), 2 * radius);
    for row in first..=view.top_row {
        let (y, midi) = (layout.row_y(view.top_row, row), row_midi(row));
        let key = Rect::new(keys.x, y + t / 2, keys.w - 3 * t, layout.row - t);
        let band = Rect::new(layout.grid.x, key.y, width, key.h);
        if BLACK_KEYS.contains(&midi.rem_euclid(OCTAVE)) {
            let thin = |r: Rect| Rect::new(r.x, y + BLACK_INSET * s, r.w, layout.row - 2 * BLACK_INSET * s);
            let short = Rect { w: (f64::from(key.w) * BLACK_KEY_SHARE).round() as i32, ..thin(key) };
            fill_rounded(canvas, short, theme::ink(), radius);
            fill_rounded(canvas, thin(band), theme::cell(), radius);
        } else {
            fill_rounded(canvas, key, pitch(midi), radius);
            fill_rounded(canvas, band, theme::mix(theme::panel(), pitch(midi), ROW_TINT), radius);
            canvas.text(key.x + 8 * s, font::line_top(y, layout.row, s), &key_name(midi), s, theme::ink());
        }
    }
}

/// The step being played: its whole column, `r`, darker.
pub(super) fn draw_playhead(canvas: &mut Canvas, r: Rect) {
    canvas.shade_rect(r.x, r.y, r.w, r.h, theme::ink(), PLAYHEAD);
}

/// The colour of `note` of `track`: its pitch's.
pub(super) fn note_color(note: &Note, track: &Track) -> Rgb {
    pitch(note_midi(note, track))
}

/// Note `n` in `r`: a pill in its pitch's colour, paler when soft, ringed in
/// white when selected, with its velocity, its right edge and its trigger marked.
pub(super) fn draw_note(canvas: &mut Canvas, view: &RollView, n: usize, r: Rect, s: Scale) {
    let note = &view.track.notes[n];
    let velocity = note.velocity.clamp(0.0, 1.0);
    let color = theme::mix(WHITE, note_color(note, view.track), note_opacity(velocity));
    let (t, radius) = (s.px(), r.h.min(r.w) / 2);
    fill_rounded(canvas, r, theme::ink(), radius);
    let mut body = r.inset(t.min(r.w / 4));
    if view.selected == Some(n) {
        fill_rounded(canvas, body, WHITE, radius - t);
        body = body.inset((t + t / 2).min(body.w / 4));
    }
    fill_rounded(canvas, body, color, body.h.min(body.w) / 2);
    let straight = body.w - body.h;
    if straight > 0 {
        let bar = ((f64::from(straight) * velocity).round() as i32).max(t);
        canvas.shade_rect(body.x + body.h / 2, body.bottom() - 2 * t, bar, t, theme::ink(), NOTE_MARK);
        let edge = body.right() - body.h / 2;
        canvas.shade_rect(edge, body.y + 2 * t, t, body.h - 4 * t, theme::ink(), NOTE_MARK);
    }
    let sounds = view.playhead.is_some_and(|step| view.is_sounding(n, step));
    if sounds && f64::from(r.w) >= FACE_WIDTH * f64::from(r.h) {
        let radius = f64::from(body.h) * 0.36;
        draw_eyes(canvas, body.exact_center(), radius, color, Mood::Playing);
    }
    draw_trigger_mark(canvas, (note.probability, note.cycle), body, t);
}

/// The mark of a note that does not always play, in its top right corner:
/// probability wins over the cycle.
fn draw_trigger_mark(canvas: &mut Canvas, (probability, cycle): (f64, i32), body: Rect, t: i32) {
    let color = match (probability < 1.0, cycle > 1) {
        (true, _) => super::TRIG_RAND,
        (false, true) => super::TRIG_FIXED,
        (false, false) => return,
    };
    let (radius, ink) = (2.0 * f64::from(t), theme::ink());
    let centre = (f64::from(body.right()) - 2.0 * radius, f64::from(body.y) + radius);
    canvas.fill_disc(centre, radius + f64::from(t), (ink, ink));
    canvas.fill_disc(centre, radius, (color, color));
}
