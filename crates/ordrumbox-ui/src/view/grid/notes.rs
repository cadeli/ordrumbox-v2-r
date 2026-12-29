//! The notes of the grid in their cells: a block as high as the note is
//! loud, or, in the cartoon look, the track's character, as big as the note
//! is loud; the repeats, the note selected and the step being played.

use super::{TrackSteps, stroke};
use crate::canvas::Canvas;
use crate::character::{Character, outline_width};
use crate::note_look::{PLAYING_LIGHT, draw_ghost, draw_note_shape, note_gradient};
use crate::panel::Rect;
use crate::theme::{self, Look, Rgb, TrackColor};
use crate::view::{note_slice, silent_color};
use ordrumbox_core::steps::absolute_step;
use ordrumbox_core::{Note, RetriggerSpacing, Track};

/// The smallest share of a cell a note fills, so the softest stays visible.
const MIN_NOTE_FILL: f64 = 0.25;
/// How big the softest note's character is, and a repeat's, next to the loudest note's.
const MIN_SHAPE: f64 = 0.45;
const GHOST_SHAPE: f64 = 0.4;
/// The smallest radius, in pixels, a note is drawn as a character at: a
/// narrower cell shows a block, which reads better.
const MIN_RADIUS: f64 = 6.0;

/// What the notes of a track look like.
#[derive(Debug, Clone, Copy)]
pub(in crate::view) struct NoteLook {
    colors: TrackColor,
    /// The shape of its notes in the cartoon look.
    character: Option<Character>,
    /// Its notes pale: the track is not heard.
    is_silent: bool,
}

impl NoteLook {
    pub(in crate::view) fn new(track: &Track) -> Self {
        let character = (theme::look() == Look::Cartoon).then(|| Character::of(&track.name));
        Self { colors: TrackColor::of(&track.name), character, is_silent: false }
    }

    /// The look of a track not heard when it `is_silent`: its notes pale.
    pub(super) fn silent(self, is_silent: bool) -> Self {
        Self { is_silent, ..self }
    }

    /// The look of the `count` notes stacked in `cell`: all blocks when the
    /// narrowest is, so that a chord is never half of each.
    pub(super) fn stacked(self, cell: Rect, count: usize, gap: i32) -> Self {
        let narrowest = (0..count).map(|i| note_slice(cell, i, count, gap)).min_by_key(|slice| slice.w);
        let character = narrowest.map_or(self.character, |slice| self.shape(slice).map(|(character, _)| character));
        Self { character, ..self }
    }

    /// The character the notes of `cell` are drawn as, and its largest
    /// radius; `None` for blocks.
    fn shape(self, cell: Rect) -> Option<(Character, f64)> {
        let half = f64::from(cell.w.min(cell.h)) / 2.0;
        let radius = half - outline_width(half);
        self.character.filter(|_| radius >= MIN_RADIUS).map(|character| (character, radius))
    }

    /// A note in its cell: its colour fades with its velocity but in the cartoon look.
    pub(in crate::view) fn draw_note(self, canvas: &mut Canvas, cell: Rect, note: &Note, gap: i32) {
        let velocity = note.velocity.clamp(0.0, 1.0);
        let color = silent_color(theme::note(note_color(note, self.colors), velocity), theme::cell(), self.is_silent);
        if let Some((character, radius)) = self.shape(cell) {
            let size = MIN_SHAPE + (1.0 - MIN_SHAPE) * velocity;
            return character.draw(canvas, middle(cell), radius * size, color);
        }
        let fill = ((f64::from(cell.h) * velocity.max(MIN_NOTE_FILL)).round() as i32).clamp(1, cell.h);
        let r = Rect::new(cell.x, cell.bottom() - fill, cell.w, fill);
        draw_note_shape(canvas, r, note_gradient(color, false), 2 * gap);
    }

    /// A repeat of a note, in `color`: smaller than any note.
    pub(super) fn draw_repeat(self, canvas: &mut Canvas, cell: Rect, color: Rgb, gap: i32) {
        match self.shape(cell) {
            Some((character, radius)) => character.draw(canvas, middle(cell), radius * GHOST_SHAPE, color),
            None => draw_ghost(canvas, cell, color, gap),
        }
    }

    /// A note or a repeat in `color` while its step plays: its cell white, and
    /// its character at its biggest, or its block whole; lit in the flat look.
    fn draw_playing(self, canvas: &mut Canvas, cell: Rect, color: Rgb, gap: i32) {
        if let Some((character, radius)) = self.shape(cell) {
            canvas.fill_rect(cell.x, cell.y, cell.w, cell.h, theme::WHITE);
            return character.draw(canvas, middle(cell), radius, color);
        }
        if theme::look() == Look::Cartoon {
            canvas.fill_rect(cell.x - gap, cell.y - 2 * gap, cell.w + 2 * gap, cell.h + 4 * gap, theme::WHITE);
            return draw_note_shape(canvas, cell, note_gradient(color, false), 2 * gap);
        }
        let flash = theme::mix(color, theme::WHITE, PLAYING_LIGHT);
        let glow = theme::mix(flash, theme::bg(), 0.5);
        canvas.fill_rect(cell.x - 2 * gap, cell.y - 2 * gap, cell.w + 4 * gap, cell.h + 4 * gap, glow);
        canvas.fill_rounded_gradient(cell.x, cell.y, cell.w, cell.h, note_gradient(flash, true), 2 * gap);
    }
}

/// The centre of `cell`, between pixels when it is even.
fn middle(cell: Rect) -> (f64, f64) {
    (f64::from(cell.x) + f64::from(cell.w) / 2.0, f64::from(cell.y) + f64::from(cell.h) / 2.0)
}

/// The colour of a note that is not plain, from its own properties: one that
/// makes hits of its own (retrigger, euclidean) is [`theme::GENERATED`], one
/// that may not play (probability, every Nth loop) [`theme::CHANCE`].
fn marked_color(note: &Note) -> Option<Rgb> {
    if note.euclidean_pulses > 0 || note.retrigger_count > 1 || note.retrigger_spacing != RetriggerSpacing::default() {
        Some(theme::GENERATED)
    } else {
        (note.probability < 1.0 || note.cycle > 1).then_some(theme::CHANCE)
    }
}

/// Base colour of a note in the flat look, the same in every view: a plain
/// one is [`theme::LIVE`].
pub(crate) fn flat_note_color(note: &Note) -> Rgb {
    marked_color(note).unwrap_or(theme::LIVE)
}

/// Base colour of a note of a track of `colors` in the grid and in Orbit: that of
/// [`flat_note_color`], but a plain one has its track's in the cartoon look.
pub(crate) fn note_color(note: &Note, colors: TrackColor) -> Rgb {
    marked_color(note).unwrap_or_else(|| colors.step_note(theme::LIVE))
}

/// A ring round note `n`: round its share of the cell when notes are stacked.
pub(super) fn draw_selected_note(
    canvas: &mut Canvas,
    track: &Track,
    grid: &TrackSteps,
    by_step: &[Vec<usize>],
    n: usize,
) {
    let Some(note) = track.notes.get(n) else { return };
    let local = grid.local(absolute_step(note.beat, note.step, grid.steps_per_beat));
    let Some(notes) = usize::try_from(local).ok().and_then(|s| by_step.get(s)) else { return };
    let Some(i) = notes.iter().position(|&other| other == n) else { return };
    let slice = note_slice(grid.cell(local), i, notes.len(), grid.gap());
    stroke(canvas, slice, (2 * grid.layout.scale).max(1).min((slice.w / 2).max(1)), theme::selection());
}

/// Flash (with glow) the cell being played, when a note or a ghost is on it.
pub(super) fn flash_playing(
    canvas: &mut Canvas,
    grid: &TrackSteps,
    fraction: f64,
    (track, by_step): (&Track, &[Vec<usize>]),
    has_ghost: impl Fn(i64) -> bool,
) {
    let current = (fraction * grid.steps as f64).floor() as i64;
    if !grid.on_page(current) {
        return;
    }
    let notes: Vec<&Note> = usize::try_from(current)
        .ok()
        .and_then(|c| by_step.get(c))
        .into_iter()
        .flatten()
        .filter_map(|&n| track.notes.get(n))
        .collect();
    if notes.is_empty() && !has_ghost(current) {
        return;
    }
    let (cell, gap) = (grid.cell(current), grid.gap());
    if notes.is_empty() {
        return grid.look.draw_playing(canvas, cell, grid.look.colors.face(theme::cell()), gap);
    }
    let look = grid.look.stacked(cell, notes.len(), gap);
    for (i, note) in notes.iter().enumerate() {
        let color = theme::note(note_color(note, grid.look.colors), note.velocity);
        look.draw_playing(canvas, note_slice(cell, i, notes.len(), gap), color, gap);
    }
}
