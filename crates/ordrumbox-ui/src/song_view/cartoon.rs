//! The song in the cartoon look: each row a pale band with its pattern's name
//! on a card of its colour, each clip a card with its pattern's notes in
//! miniature, and the DJ's head where the song is. All in the place of the
//! flat ones.

use super::draw::{Page, draw_clip_name, draw_repeats};
use super::*;
use crate::character::{Character, Mood, draw_eyes, outline_width};
use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::pattern_engine::played_steps;
use ordrumbox_core::steps::{absolute_step, beat_ticks};
use ordrumbox_core::{Note, Switch, Track};

/// How far to white a row's band goes from the window's colour.
const BAND_LIGHT: f64 = 0.4;
/// The corner radius of a card (at scale 1).
const CARD_RADIUS: i32 = 4;
/// The narrowest measure (scale units) that shows the notes of its clips.
const NOTES_MEASURE: i32 = 16;
/// What the notes of a clip leave over and under them (at scale 1).
const NOTES_MARGIN: i32 = 2;
/// The lines the notes of a clip are on, from the highest instruments down.
const NOTE_LINES: i32 = 4;
/// The DJ's beanie.
const BEANIE: Rgb = 0x00B2_1FC4;

fn fill_rounded(canvas: &mut Canvas, r: Rect, color: Rgb, radius: i32) {
    canvas.fill_rounded_gradient(r.x, r.y, r.w, r.h, (color, color), radius);
}

/// A card in `color`, ringed in ink when `is_marked`.
fn draw_card(canvas: &mut Canvas, r: Rect, color: Rgb, is_marked: bool, s: Scale) {
    let radius = CARD_RADIUS * s;
    if is_marked {
        fill_rounded(canvas, r, theme::ink(), radius);
        fill_rounded(canvas, r.inset(2 * s.px()), color, radius - 2 * s.px());
    } else {
        fill_rounded(canvas, r, color, radius);
    }
}

/// Row `k` of the patterns: its band across the measures, its name on a card
/// of its colour (ringed when the editors show it) and its switches.
pub(super) fn draw_row(
    canvas: &mut Canvas,
    view: &SongView,
    layout: &SongLayout,
    (k, is_hovered): (usize, bool),
    page: &Page,
) {
    let Some(row) = view.rows.get(k) else { return };
    let (s, y) = (layout.scale, layout.row_y(k, page.first_row));
    let cell = layout.name_cell(y);
    let height = cell.h - 2 * s.px();
    let band = Rect::new(cell.x, y, layout.label_width() + page.body_w, height);
    fill_rounded(canvas, band, band_color(), CARD_RADIUS * s);
    let color = if row.orphan { ORPHAN } else { theme::track(k) };
    let color = if is_hovered { theme::mix(color, theme::WHITE, 0.25) } else { color };
    let card = Rect::new(cell.x, y, cell.w - 4 * s, height);
    draw_card(canvas, card, color, view.current_pattern == Some(row.id.as_str()), s);
    let name_end = layout.row_switch_rect(k, page.first_row, Switch::Mute).x - 2 * s;
    let name_x = card.x + 5 * s;
    canvas.text(name_x, card.text_top(s), &fit(&row.name, name_end - name_x, s), s, theme::ink());
    if is_hovered {
        canvas.text(layout.menu_mark_x(), card.text_top(s), MENU_MARK, s, theme::ink());
    }
    if !row.orphan {
        super::row_names::draw_switches(canvas, view, layout, (k, &row.id), page.first_row);
    }
}

/// The ground of a row's band, and of a lane's values.
pub(super) fn band_color() -> Rgb {
    theme::mix(theme::bg(), theme::WHITE, BAND_LIGHT)
}

/// The ground of a row's switch: a round button.
pub(super) fn draw_switch(canvas: &mut Canvas, r: Rect, color: Rgb, s: Scale) {
    fill_rounded(canvas, r, theme::ink(), r.h / 2);
    fill_rounded(canvas, r.inset(s.px()), color, r.h / 2 - s.px());
}

/// Clip `i` in `r`: a card in `color` with its pattern's notes, or its name
/// when the measures are too narrow for them,
/// ringed when selected, the grip of its right edge under the pointer.
pub(super) fn draw_clip(
    canvas: &mut Canvas,
    view: &SongView,
    layout: &SongLayout,
    (i, r): (usize, Rect),
    (color, is_hovered): (Rgb, bool),
) {
    let s = layout.scale;
    let Some(clip) = view.song.and_then(|song| song.clips.get(i)) else { return };
    draw_card(canvas, r, color, view.selected_clips.contains(&i), s);
    if let Some(row) = view.rows.iter().find(|row| row.id == clip.pattern_id) {
        draw_repeats(canvas, view, layout, (i, r), (row.repeat_measures, color));
        let pattern = view.patterns.iter().find(|pattern| pattern.id == row.id);
        let pattern = pattern.filter(|_| layout.measure_width() >= NOTES_MEASURE * s);
        match pattern {
            Some(pattern) => draw_notes(canvas, view, layout, (i, r), (pattern, row.repeat_measures)),
            None => draw_clip_name(canvas, r, &row.name, color, s),
        }
    }
    if is_hovered {
        fill_rounded(canvas, Rect::new(r.right() - 4 * s, r.y + 3 * s, 2 * s, r.h - 6 * s), theme::ink(), s.px());
    }
}

/// The notes of `pattern`, `unit` measures long, all along clip `i` in `r`:
/// a dot per hit and a dash per held note, a line per kind of instrument.
fn draw_notes(
    canvas: &mut Canvas,
    view: &SongView,
    layout: &SongLayout,
    (i, r): (usize, Rect),
    (pattern, unit): (&Pattern, f64),
) {
    let s = layout.scale;
    let Some(clip) = view.song.and_then(|song| song.clips.get(i)) else { return };
    let (start, length) = view.shown_span(i, clip);
    let phase = clip.offset_measures.rem_euclid(unit);
    let line = f64::from(r.h - 2 * NOTES_MARGIN * s) / f64::from(NOTE_LINES);
    let (radius, left) = ((line * 0.32).max(0.8), layout.measure_x(f64::from(start), view.scroll.0));
    let measure = f64::from(layout.measure_width());
    let hits: Vec<(f64, f64, f64)> =
        pattern.tracks.iter().filter(|t| !t.mute).flat_map(|t| track_hits(t, pattern.beat_count())).collect();
    for (at, held, kind) in hits {
        let y = f64::from(r.y + NOTES_MARGIN * s) + (kind + 0.5) * line;
        let places = (0..).map(|k| (f64::from(k) + at) * unit - phase).take_while(|&place| place < length);
        for place in places.filter(|&place| place >= 0.0) {
            let from = f64::from(left) + place * measure + radius;
            let end = (from + (held * unit * measure - 2.0 * radius).max(0.0)).min(f64::from(r.right()) - radius);
            if from >= f64::from(r.x) && from <= end {
                canvas.fill_capsule((from, y), (end, y), radius, theme::ink());
            }
        }
    }
}

/// Where each hit of `track` is in its pattern of `beat_count` beats, how long
/// it is drawn (both as a share of the pattern) and its line in a clip.
fn track_hits(track: &Track, beat_count: i32) -> impl Iterator<Item = (f64, f64, f64)> + '_ {
    let steps_per_beat = track.steps_per_beat();
    let total = f64::from(beat_count.max(1) * steps_per_beat.max(1));
    let (line, is_held) = match instrument_family(&track.name) {
        InstrumentFamily::Bass | InstrumentFamily::Piano | InstrumentFamily::Organ => (0.0, true),
        InstrumentFamily::Hat | InstrumentFamily::Perc => (1.0, false),
        InstrumentFamily::Snare | InstrumentFamily::Clap | InstrumentFamily::Cowbell => (2.0, false),
        InstrumentFamily::Kick => (3.0, false),
    };
    track.notes.iter().flat_map(move |note: &Note| {
        let base = absolute_step(note.beat, note.step, steps_per_beat);
        let held = if is_held { note.held_steps() / total } else { 0.0 };
        played_steps(track, base, beat_ticks(beat_count)).into_iter().map(move |step| (step as f64 / total, held, line))
    })
}

/// The face of the instrument named `name`, in `color`, in the square `r`.
pub(super) fn draw_lane_face(canvas: &mut Canvas, r: Rect, name: &str, color: Rgb) {
    let half = f64::from(r.w) / 2.0;
    Character::of(name).draw_face(canvas, r.exact_center(), half - outline_width(half), color, Mood::Idle);
}

/// The DJ's head over the song's cursor at `x`, on the ruler whose top is `top`.
pub(super) fn draw_dj_head(canvas: &mut Canvas, x: i32, top: i32, s: Scale) {
    let u = f64::from(HEADER_HEIGHT * s) / 18.0;
    let (cx, foot, ink) = (f64::from(x), f64::from(top) + 17.0 * u, theme::ink());
    let outline = f64::from(s.px());
    let face =
        [(cx - 3.6 * u, foot - 9.0 * u), (cx + 3.6 * u, foot - 9.0 * u), (cx + 5.6 * u, foot), (cx - 5.6 * u, foot)];
    let hat = ((cx - 2.6 * u, foot - 10.4 * u), (cx + 2.6 * u, foot - 10.4 * u));
    let pompom = (cx, foot - 14.6 * u);
    for (grown, face_color, hat_color) in [(outline, ink, ink), (0.0, theme::WHITE, BEANIE)] {
        canvas.fill_polygon(&face, u + grown, face_color);
        canvas.fill_disc(pompom, 1.6 * u + grown, (hat_color, hat_color));
        canvas.fill_capsule(hat.0, hat.1, 2.8 * u + grown, hat_color);
    }
    draw_eyes(canvas, (cx, foot - 4.6 * u), 2.4 * u, theme::WHITE, Mood::Idle);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;

    #[test]
    fn a_hit_is_placed_in_its_pattern_on_the_line_of_its_instrument() {
        let json = r#"{"patterns":[{"beatCount":4,"tracks":[
            {"name":"KICK","beatCount":4,"notes":[{"beat":0},{"beat":2}]},
            {"name":"BASS","beatCount":4,"notes":[{"beat":1}]}]}]}"#;
        let library = Library::parse(json).unwrap().0;
        let hits = |t: usize| track_hits(&library.patterns[0].tracks[t], 4).collect::<Vec<_>>();
        assert_eq!(hits(0), [(0.0, 0.0, 3.0), (0.5, 0.0, 3.0)]);
        let bass = hits(1);
        assert_eq!((bass[0].0, bass[0].2), (0.25, 0.0));
        assert!(bass[0].1 > 0.0, "a dash, as long as the note is held");
    }
}
