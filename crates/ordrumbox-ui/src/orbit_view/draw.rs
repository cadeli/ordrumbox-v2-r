//! Drawing Orbit: the record and its rings, the notes on them, the arm over
//! what plays, and the lines of the list.

use std::f64::consts::PI;

use ordrumbox_core::pattern_engine::loop_restart_step;
use ordrumbox_core::steps::{absolute_step, beat_ticks};
use ordrumbox_core::{Pattern, Track};
use ordrumbox_logic::block::{StepAt, Zone, note_units};

use super::{NotePlace, OrbitLayout, RIM};
use crate::canvas::{Canvas, text_width};
use crate::character::{Character, outline_width};
use crate::font;
use crate::image::{Face, FaceCache};
use crate::note_look::note_color;
use crate::note_look::note_gradient;
use crate::panel::hardware::{self, LCD_TEXT};
use crate::theme::{self, Look, Rgb, TrackColor, WHITE};
use crate::track_list::LineState;
use crate::view::{Heard, repeats, silent_color};

/// What Orbit shows.
#[derive(Debug)]
pub struct OrbitView<'a> {
    pub pattern: &'a Pattern,
    pub cursor: Option<StepAt>,
    /// The track edited, ringed in the list.
    pub focused: Option<usize>,
    /// The note selected: its track, and its index in it.
    pub selected: Option<(usize, usize)>,
    /// The zone selected, whose notes are ringed.
    pub zone: Option<Zone>,
    /// Where it plays, in beats from the pattern's first.
    pub played_beats: Option<f64>,
    /// Each track's level, and which are heard.
    pub levels: &'a [f32],
    pub heard: Heard<'a>,
    /// The faces, at the sizes they are drawn at.
    pub crew: &'a FaceCache,
}

impl OrbitView<'_> {
    fn is_focused(&self, t: usize) -> bool {
        self.focused == Some(t)
    }

    /// Whether note `n` of `track`, the pattern's track `t`, is selected.
    fn is_selected(&self, (t, track): (usize, &Track), n: usize) -> bool {
        let in_zone = |zone: Zone| zone.holds(t, note_units(&track.notes[n], track.steps_per_beat()));
        self.selected == Some((t, n)) || self.zone.is_some_and(in_zone)
    }
}

/// How much of its track's colour a ring has: in the flat look, that of the
/// track edited there, and a silent one in either look.
const FLAT_RING: f64 = 0.3;
const FLAT_FOCUSED: f64 = 0.48;
const SILENT_RING: f64 = 0.25;
/// How much of its track's colour a ring has in the cartoon look, the rest white.
const CARTOON_RING: f64 = 0.5;
/// How far a step's dot goes from the ring's colour to the ink, or to white.
const DOT_SHARE: f64 = 0.45;
/// The radius of a step's dot, and of a beat's (at scale 1); the least room, in dots, a step's needs.
const DOT: f64 = 1.0;
const BEAT_DOT: f64 = 2.2;
const DOT_ROOM: f64 = 6.0;
/// How big the softest note is next to the loudest, and a repeat next to a note.
const SOFTEST: f64 = 0.5;
const REPEAT: f64 = 0.55;
/// The glow behind the arm: its length in degrees, and its opacity.
const TRAIL: f64 = 40.0;
const TRAIL_OPACITY: u8 = 70;
/// How high the DJ jumps on each beat, in parts of the middle's radius.
const JUMP: f64 = 0.1;
/// The part of the middle the DJ's record takes.
const DJ: f64 = 0.9;

/// Paint Orbit under its controls.
pub fn draw(canvas: &mut Canvas, view: &OrbitView, layout: &OrbitLayout) {
    let painter = Painter { view, layout, unit: f64::from(layout.scale.px()) };
    hardware::draw_screen(canvas, layout.stage, layout.scale);
    for t in layout.tracks().rev() {
        painter.draw_ring(canvas, t);
    }
    painter.draw_middle(canvas);
    painter.draw_trail(canvas);
    painter.draw_beat_numbers(canvas);
    for t in layout.tracks() {
        if let Some(track) = view.pattern.tracks.get(t) {
            painter.draw_steps(canvas, t, track);
            painter.draw_notes(canvas, t, track);
            let state = LineState {
                is_focused: view.is_focused(t),
                is_silent: view.heard.is_silent(t),
                level: view.levels.get(t).copied().unwrap_or(0.0),
            };
            layout.list.draw_row(canvas, (t, &track.name), state, painter.line_color(t));
        }
    }
    painter.draw_arm(canvas);
}

/// What the parts of a drawing share.
struct Painter<'a> {
    view: &'a OrbitView<'a>,
    layout: &'a OrbitLayout,
    /// A pixel at scale 1.
    unit: f64,
}

impl Painter<'_> {
    fn pattern_ticks(&self) -> i64 {
        beat_ticks(self.layout.turn.total_beats)
    }

    /// The colours of track `t`.
    fn colors(&self, t: usize) -> TrackColor {
        TrackColor::of(self.view.pattern.tracks.get(t).map_or("", |track| &track.name))
    }

    /// The colour of the ring of track `t`: in the cartoon look, paler than
    /// its notes, as the grid's rows, so that they stand out on it.
    fn ring_color(&self, t: usize) -> Rgb {
        if theme::look() == Look::Cartoon && !self.view.heard.is_silent(t) {
            return theme::mix(WHITE, self.colors(t).color(), CARTOON_RING);
        }
        self.line_color(t)
    }

    /// The colour of the line of track `t` in the list.
    fn line_color(&self, t: usize) -> Rgb {
        let share = match theme::look() {
            _ if self.view.heard.is_silent(t) => SILENT_RING,
            Look::Cartoon => 1.0,
            Look::Flat if self.view.is_focused(t) => FLAT_FOCUSED,
            Look::Flat => FLAT_RING,
        };
        theme::mix(hardware::screen_color(), self.colors(t).color(), share)
    }

    /// The ring of track `t` and all it goes round, painted over by the rings inside.
    fn draw_ring(&self, canvas: &mut Canvas, t: usize) {
        let color = self.ring_color(t);
        let line = (t - self.layout.tracks().start + 1) as f64;
        canvas.fill_disc(self.layout.center, self.layout.hub + self.layout.ring * line, (color, color));
    }

    /// The middle, with the DJ, who jumps on each beat; and the end of the
    /// turn when the pattern stops before it.
    fn draw_middle(&self, canvas: &mut Canvas) {
        let (layout, turn) = (self.layout, self.layout.turn);
        let ground = hardware::screen_color();
        let left = (turn.first_beat + turn.beats - turn.total_beats).max(0);
        let empty = 360.0 * f64::from(left) / f64::from(turn.beats.max(1));
        canvas.fill_arc(layout.center, (0.0, layout.rim() + self.unit), (270.0 - empty, empty), ground);
        canvas.fill_disc(layout.center, layout.hub, (ground, ground));
        let jump = self.view.played_beats.map_or(0.0, |beats| (beats.fract() * PI).sin() * JUMP * layout.hub);
        // Whole pixels: the face is resampled once per size.
        let size = (2.0 * layout.hub * DJ) as i32;
        let (x, y) = (layout.center.0 as i32 - size / 2, (layout.center.1 - jump) as i32 - size / 2);
        canvas.draw_resampled(x, y, &self.view.crew.face(Face::Bred(0), usize::try_from(size).unwrap_or(0)));
    }

    /// How far along the turn it plays, when it plays there.
    fn played(&self) -> Option<f64> {
        let turn = self.layout.turn;
        let along = (self.view.played_beats? - f64::from(turn.first_beat)) / f64::from(turn.beats.max(1));
        (0.0..1.0).contains(&along).then_some(along)
    }

    fn draw_trail(&self, canvas: &mut Canvas) {
        let Some(along) = self.played() else { return };
        let end = along * 360.0 - 90.0;
        let radii = (self.layout.hub, self.layout.rim());
        canvas.shade_arc(self.layout.center, radii, (end - TRAIL, TRAIL), (WHITE, TRAIL_OPACITY));
    }

    /// The arm, from the middle to past the last ring, and its weight.
    fn draw_arm(&self, canvas: &mut Canvas) {
        let Some(along) = self.played() else { return };
        let (from, to) = (self.layout.point(self.layout.hub, along), self.layout.point(self.layout.rim(), along));
        let ink = theme::ink();
        canvas.fill_capsule(from, to, 2.5 * self.unit, ink);
        canvas.fill_capsule(from, to, 1.5 * self.unit, LCD_TEXT);
        for (radius, color) in [(7.0, ink), (6.0, theme::VALUE), (2.0, ink)] {
            canvas.fill_disc(to, radius * self.unit, (color, color));
        }
    }

    /// The number of each beat round the record.
    fn draw_beat_numbers(&self, canvas: &mut Canvas) {
        let (layout, s) = (self.layout, self.layout.scale);
        let turn = layout.turn;
        let radius = layout.rim() + f64::from(RIM * s) * 0.55;
        for beat in turn.first_beat..(turn.first_beat + turn.beats).min(turn.total_beats) {
            let along = f64::from(beat - turn.first_beat) / f64::from(turn.beats);
            let (x, y) = layout.point(radius, along);
            let text = (beat + 1).to_string();
            let (x, y) = (x as i32 - text_width(&text, s) / 2, y as i32 - font::SIZE * s / 2);
            canvas.text(x, y, &text, s, LCD_TEXT);
        }
    }

    /// The dots of the steps of a ring, the beats' bigger, and a line where its loop starts over.
    fn draw_steps(&self, canvas: &mut Canvas, t: usize, track: &Track) {
        let turn = self.layout.turn;
        let steps_per_beat = i64::from(track.steps_per_beat());
        let ring = self.ring_color(t);
        let toward = if theme::look() == Look::Cartoon && !self.view.heard.is_silent(t) { theme::ink() } else { WHITE };
        let color = theme::mix(ring, toward, DOT_SHARE);
        let first = i64::from(turn.first_beat) * steps_per_beat;
        let last = i64::from((turn.first_beat + turn.beats).min(turn.total_beats)) * steps_per_beat;
        for step in first..last {
            let Some(place) = self.layout.note_place((t, track), step, (0, 1)) else { continue };
            let is_beat = step % steps_per_beat == 0;
            if is_beat || place.radius > DOT_ROOM / 2.0 * self.unit {
                let radius = if is_beat { BEAT_DOT } else { DOT } * self.unit;
                canvas.fill_disc(place.center, radius.min(place.radius), (color, color));
            }
        }
        let restart = loop_restart_step(track, self.pattern_ticks()).and_then(|step| self.layout.along(track, step));
        if let Some(along) = restart {
            // Between the last step of the loop and its first one again.
            let along = along - 0.5 / f64::from(turn.beats * track.steps_per_beat());
            let inside = self.layout.hub + self.layout.ring * (t - self.layout.tracks().start) as f64;
            let end = |radius: f64| self.layout.point(radius, along);
            let width = 1.2 * self.unit;
            canvas.fill_capsule(end(inside + width), end(inside + self.layout.ring - width), width, LCD_TEXT);
        }
    }

    /// The notes of a ring, its repeats under them, and the cursor.
    fn draw_notes(&self, canvas: &mut Canvas, t: usize, track: &Track) {
        let (steps_per_beat, colors) = (track.steps_per_beat(), self.colors(t));
        let is_silent = self.view.heard.is_silent(t);
        let shade = |color: Rgb| silent_color(color, self.ring_color(t), is_silent);
        if let Some(cursor) = self.view.cursor.filter(|cursor| cursor.track == t) {
            let step = absolute_step(cursor.beat, cursor.step, steps_per_beat);
            if let Some(place) = self.layout.note_place((t, track), step, (0, 1)) {
                self.draw_halo(canvas, place, LCD_TEXT);
                let color = self.ring_color(t);
                canvas.fill_disc(place.center, place.radius, (color, color));
            }
        }
        for repeat in repeats(track, self.pattern_ticks()) {
            if let Some(place) = self.layout.note_place((t, track), repeat.step, (0, 1)) {
                let is_heard = !is_silent && self.is_heard(track, repeat.step);
                let small = NotePlace { radius: place.radius * REPEAT, ..place };
                self.draw_note(
                    canvas,
                    track,
                    small,
                    (shade(repeat.color(note_color(repeat.note, colors))), 1.0),
                    is_heard,
                );
            }
        }
        let steps: Vec<i64> = track.notes.iter().map(|n| absolute_step(n.beat, n.step, steps_per_beat)).collect();
        for (n, note) in track.notes.iter().enumerate() {
            let count = steps.iter().filter(|&&step| step == steps[n]).count();
            let i = steps[..n].iter().filter(|&&step| step == steps[n]).count();
            let Some(place) = self.layout.note_place((t, track), steps[n], (i, count)) else { continue };
            if self.view.is_selected((t, track), n) {
                self.draw_halo(canvas, place, WHITE);
            }
            let velocity = note.velocity.clamp(0.0, 1.0);
            let color = shade(theme::note(note_color(note, colors), velocity));
            let size = SOFTEST + (1.0 - SOFTEST) * velocity;
            self.draw_note(canvas, track, place, (color, size), !is_silent && self.is_heard(track, steps[n]));
        }
    }

    /// Whether step `step` of `track` is the one playing.
    fn is_heard(&self, track: &Track, step: i64) -> bool {
        let played = self.view.played_beats.map(|beats| (beats * f64::from(track.steps_per_beat())).floor() as i64);
        played == Some(step)
    }

    /// A ring of `color` round `place`.
    fn draw_halo(&self, canvas: &mut Canvas, place: NotePlace, color: Rgb) {
        canvas.fill_disc(place.center, place.radius + 2.0 * self.unit, (color, color));
    }

    /// A note, or a repeat, `size` of its place: the track's character, or a
    /// disc in the flat look; at its biggest on a white disc while it is heard.
    fn draw_note(
        &self,
        canvas: &mut Canvas,
        track: &Track,
        place: NotePlace,
        (color, size): (Rgb, f64),
        is_heard: bool,
    ) {
        /// The smallest radius, in pixels, a character reads at: that of the
        /// place, so that a chord is not half of each.
        const MIN_CHARACTER: f64 = 5.0;
        let radius = place.radius * if is_heard { 1.0 } else { size };
        if is_heard {
            self.draw_halo(canvas, place, WHITE);
        }
        if theme::look() == Look::Cartoon && place.radius >= MIN_CHARACTER {
            let inside = radius - outline_width(radius) / 2.0;
            Character::of(&track.name).draw(canvas, place.center, inside, color);
        } else {
            canvas.fill_disc(place.center, radius, note_gradient(color, is_heard));
        }
    }
}
