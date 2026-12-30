//! Drawing the pedals: the floor and its tanks, the players that swim in
//! them, the board, the pedals with their faces, the cable and the speaker.

use super::{Pedal, PedalLayout, SEND_FACE_W, Tank};
use crate::canvas::{Canvas, fit, text_width};
use crate::character::{Character, Mood, draw_eyes};
use crate::editors::{FX_COUNT, FX_DEFS};
use crate::font;
use crate::note_look::note_gradient;
use crate::panel::hardware::{self, LCD_TEXT};
use crate::panel::{StageFace, fill_framed, fill_rounded};
use crate::rect::Rect;
use crate::stage_face;
use crate::theme::{self, Look, Rgb, TrackColor, WHITE, cartoon};
use crate::track_list::mood;
use crate::view::silent_color;

/// A track, as the pedals show it.
#[derive(Debug, Clone, Copy)]
pub struct Player<'a> {
    pub name: &'a str,
    pub is_silent: bool,
    pub level: f32,
    /// What it sends to the echo, then to the reverb, 0–1.
    pub sends: [f64; 2],
}

impl Player<'_> {
    /// Its colour, faded when it is silent.
    fn color(&self) -> Rgb {
        silent_color(TrackColor::of(self.name).color(), theme::muted(), self.is_silent)
    }

    fn mood(&self) -> Mood {
        mood(self.is_silent, self.level)
    }
}

/// What the pedals show.
#[derive(Debug)]
pub struct PedalView<'a> {
    pub players: &'a [Player<'a>],
    /// The track whose pedals they are.
    pub edited: Option<usize>,
    /// The effects that are on, in the order of `editors::FX_DEFS`.
    pub lit: [bool; FX_COUNT],
    /// The track whose sound ducks this one, while it does.
    pub ducker: Option<usize>,
}

/// The names of the tanks, and their water in the cartoon look.
const TANKS: [(&str, Rgb); 2] = [("ECHO", cartoon::BLUE), ("REVERB", cartoon::GREEN)];
/// The pedals' colours in the cartoon look, in the order of `editors::FX_DEFS`.
const COLORS: [Rgb; FX_COUNT] =
    [cartoon::PURPLE, cartoon::YELLOW, cartoon::BLUE, cartoon::RED, cartoon::CYAN, cartoon::ORANGE, cartoon::PINK];
/// How far the colour of a pedal that is off goes towards white.
const ASLEEP_PALE: f64 = 0.5;
/// How high the water is in a tank.
const WATER: f64 = 0.52;
/// How much of its place a swimmer takes, without and with all its send.
const SWIMMER: (f64, f64) = (0.45, 1.0);
/// The largest swimmer, and half the thickness of the cable (at scale 1).
const SWIMMER_RADIUS: f64 = 20.0;
const CABLE: f64 = 3.0;
/// The pieces a hanging cable is drawn in.
const CABLE_PIECES: i32 = 18;

/// Paint the pedals, under their controls.
pub fn draw(canvas: &mut Canvas, view: &PedalView, layout: &PedalLayout) {
    let painter = Painter { view, layout, unit: f64::from(layout.scale.px()) };
    painter.draw_tracks(canvas);
    stage_face::draw(canvas, layout.faces, StageFace::Pedals, layout.scale);
    hardware::draw_screen(canvas, layout.floor, layout.scale);
    painter.draw_ground(canvas);
    painter.draw_words(canvas);
    for i in 0..TANKS.len() {
        painter.draw_tank(canvas, i);
    }
    painter.draw_board(canvas);
    painter.draw_cables(canvas);
    for (i, pedal) in layout.pedals.iter().enumerate() {
        painter.draw_pedal(canvas, i, pedal);
    }
    painter.draw_leash(canvas);
    painter.draw_player(canvas);
    painter.draw_speaker(canvas);
}

/// Points of a curve from `from` to `to`, pulled towards `pull`.
fn curve(from: (f64, f64), pull: (f64, f64), to: (f64, f64)) -> impl Iterator<Item = (f64, f64)> {
    (0..=CABLE_PIECES).map(move |i| {
        let t = f64::from(i) / f64::from(CABLE_PIECES);
        let at = |a: f64, b: f64, c: f64| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c;
        (at(from.0, pull.0, to.0), at(from.1, pull.1, to.1))
    })
}

/// What the parts of a drawing share.
struct Painter<'a> {
    view: &'a PedalView<'a>,
    layout: &'a PedalLayout,
    /// A pixel at scale 1.
    unit: f64,
}

impl Painter<'_> {
    fn edited(&self) -> Option<&Player<'_>> {
        self.view.edited.and_then(|t| self.view.players.get(t))
    }

    /// The player `who`: its character, or a disc in the flat look.
    fn draw_face(&self, canvas: &mut Canvas, who: &Player, center: (f64, f64), radius: f64) {
        if theme::look() == Look::Cartoon {
            Character::of(who.name).draw_face(canvas, center, radius, who.color(), who.mood());
        } else {
            canvas.fill_disc(center, radius, note_gradient(who.color(), who.mood() == Mood::Playing));
        }
    }

    /// The row of the tracks: the one edited in the colour of the selection.
    fn draw_tracks(&self, canvas: &mut Canvas) {
        let s = self.layout.scale;
        for (t, (who, &r)) in self.view.players.iter().zip(&self.layout.tracks).enumerate() {
            let is_edited = self.view.edited == Some(t);
            let (ground, ink) = match (is_edited, theme::look()) {
                (true, Look::Cartoon) => (theme::ink(), WHITE),
                (true, Look::Flat) => (theme::selected_row(), theme::text()),
                (false, Look::Cartoon) => (who.color(), theme::ink()),
                (false, Look::Flat) => (theme::panel(), theme::text()),
            };
            let edge = if is_edited { theme::selection() } else { theme::ink() };
            fill_framed(canvas, (r, edge, 6 * s), s.px(), (ground, 6 * s - s.px()));
            let radius = f64::from(7 * s).min(f64::from(r.w) * 0.4);
            let face_w = (2.0 * radius) as i32 + 6 * s;
            let has_name = r.w > face_w + 12 * s;
            let x = if has_name { f64::from(r.x + face_w / 2 + s.px()) } else { r.exact_center().0 };
            self.draw_face(canvas, who, (x, r.exact_center().1), radius);
            if has_name {
                let name = fit(who.name, r.w - face_w - 5 * s, s);
                canvas.text(r.x + face_w + 2 * s, r.text_top(s), &name, s, ink);
            }
        }
    }

    /// The ground the board stands on, in the cartoon look.
    fn draw_ground(&self, canvas: &mut Canvas) {
        if theme::look() == Look::Flat {
            return;
        }
        let (floor, s) = (self.layout.floor.inset(3 * self.layout.scale), self.layout.scale);
        let top = self.layout.board.y - 16 * s;
        let color = theme::mix(cartoon::VIOLET, WHITE, 0.6);
        fill_rounded(canvas, Rect::new(floor.x, top, floor.w, floor.bottom() - top), color, 6 * s);
        canvas.fill_rect(floor.x, top, floor.w, 8 * s, color);
        canvas.fill_rect(floor.x, top, floor.w, 2 * s, theme::ink());
    }

    /// Beside the tanks, how the board is read.
    fn draw_words(&self, canvas: &mut Canvas) {
        let (floor, s) = (self.layout.floor, self.layout.scale);
        let lines = ["the sound goes", "left to right", "", "asleep = off:", "step on it,", "it wakes up"];
        for (i, line) in (0..).zip(lines) {
            canvas.text(floor.x + 12 * s, floor.y + (18 + 12 * i) * s, line, s, LCD_TEXT);
        }
    }

    /// Tank `i`: its water, those who send to it, the larger the more, and
    /// the plate of what the track edited sends.
    fn draw_tank(&self, canvas: &mut Canvas, i: usize) {
        let (Some(tank), Some(&(name, water)), s) = (self.layout.tanks.get(i), TANKS.get(i), self.layout.scale) else {
            return;
        };
        let r = tank.area;
        let (glass, water) = match theme::look() {
            Look::Flat => {
                let screen = hardware::screen_color();
                (theme::mix(screen, WHITE, 0.05), theme::mix(screen, theme::control(), 0.22))
            }
            Look::Cartoon => (theme::mix(water, theme::ink(), 0.62), water),
        };
        fill_framed(canvas, (r, theme::ink(), 10 * s), 2 * s.px(), (glass, 8 * s));
        let inside = r.inset(2 * s.px());
        let surface = inside.bottom() - (f64::from(inside.h) * WATER) as i32;
        fill_rounded(canvas, Rect::new(inside.x, surface, inside.w, inside.bottom() - surface), water, 8 * s);
        canvas.fill_rect(inside.x, surface, inside.w, 8 * s, water);
        self.draw_waves(canvas, inside, surface, glass);
        canvas.text(r.x + 10 * s, r.y + 9 * s, name, s, WHITE);
        let shared = r.x + 18 * s + text_width(name, s);
        canvas.text(shared, r.y + 9 * s, "shared by all", s, theme::mix(glass, WHITE, 0.6));
        for knob in &tank.knobs {
            // The knobs' words are the cards' colour: on a card of their own.
            hardware::draw_card(
                canvas,
                Rect::new(knob.x + s.px(), knob.y - 4 * s, knob.w - 2 * s.px(), knob.h + 6 * s),
                None,
                false,
                s,
            );
        }
        self.draw_swimmers(canvas, tank, i);
        self.draw_send(canvas, tank);
    }

    /// The waves of the water of `inside`, cut out of its `surface` in the colour of the glass.
    fn draw_waves(&self, canvas: &mut Canvas, inside: Rect, surface: i32, glass: Rgb) {
        let radius = 9.0 * self.unit;
        let count = (f64::from(inside.w) / (2.0 * radius)) as i32;
        let each = f64::from(inside.w) / f64::from(count.max(1));
        for i in 0..count {
            let x = f64::from(inside.x) + each * (f64::from(i) + 0.5);
            // The lower part of a disc whose middle is over the surface.
            canvas.fill_arc((x, f64::from(surface) - radius * 0.6), (0.0, radius), (0.0, 180.0), glass);
        }
    }

    /// The other tracks that send to tank `i`, side by side in its water.
    fn draw_swimmers(&self, canvas: &mut Canvas, tank: &Tank, i: usize) {
        let is_in = |&(t, who): &(usize, &Player)| who.sends[i] > 0.0 && self.view.edited != Some(t);
        let swimmers: Vec<_> = self.view.players.iter().enumerate().filter(is_in).collect();
        let water = tank.water(self.layout.scale);
        let each = f64::from(water.w) / (swimmers.len().max(1) as f64);
        let most = (SWIMMER_RADIUS * self.unit).min(each / 2.2).min(f64::from(water.h) / 2.4);
        for (place, (_, who)) in swimmers.into_iter().enumerate() {
            let radius = most * (SWIMMER.0 + (SWIMMER.1 - SWIMMER.0) * who.sends[i].clamp(0.0, 1.0));
            let x = f64::from(water.x) + each * (place as f64 + 0.5);
            self.draw_face(canvas, who, (x, f64::from(water.y) + f64::from(water.h) * 0.58), radius);
        }
    }

    /// The plate under the send of the track edited, its face at its left.
    fn draw_send(&self, canvas: &mut Canvas, tank: &Tank) {
        let s = self.layout.scale;
        hardware::draw_card(canvas, tank.plate, None, false, s);
        if let Some(who) = self.edited() {
            let center = (f64::from(tank.plate.x + SEND_FACE_W * s / 2), tank.plate.exact_center().1);
            self.draw_face(canvas, who, center, 8.0 * self.unit);
        }
    }

    fn draw_board(&self, canvas: &mut Canvas) {
        let (r, s) = (self.layout.board, self.layout.scale);
        let board = match theme::look() {
            Look::Flat => theme::mix(hardware::screen_color(), WHITE, 0.08),
            Look::Cartoon => theme::mix(cartoon::VIOLET, theme::ink(), 0.6),
        };
        fill_framed(canvas, (r, theme::ink(), 8 * s), 2 * s.px(), (board, 6 * s));
        for i in 1..=3 {
            let y = r.y + r.h * i / 4;
            canvas.fill_rect(r.x + 2 * s, y, r.w - 4 * s, 2 * s, theme::mix(board, theme::ink(), 0.4));
        }
    }

    /// The cable, from the player through the pedals to the speaker.
    fn draw_cables(&self, canvas: &mut Canvas) {
        let color = self.edited().map_or(theme::muted(), |who| TrackColor::of(who.name).color());
        let (pedals, unit) = (&self.layout.pedals, self.unit);
        let plug = |r: Rect| f64::from(r.y) + 14.0 * unit;
        let ((x, y), radius) = self.layout.player();
        let first = pedals[0].body;
        let into = (f64::from(first.x) + unit, plug(first));
        self.draw_cable(canvas, curve((x, y - radius * 0.4), (x, into.1 - 30.0 * unit), into), color);
        for pair in pedals.windows(2) {
            let (from, to) = (pair[0].body, pair[1].body);
            let ends = [(f64::from(from.right()), plug(from)), (f64::from(to.x), plug(to))];
            self.draw_cable(canvas, ends.into_iter(), color);
        }
        let (last, speaker) = (pedals[FX_COUNT - 1].body, self.layout.speaker);
        let from = (f64::from(last.right()) - unit, plug(last));
        let into = (speaker.exact_center().0, f64::from(speaker.y) + 2.0 * unit);
        self.draw_cable(canvas, curve(from, (into.0, from.1 - 10.0 * unit), into), color);
    }

    /// A cable along `points`, outlined.
    fn draw_cable(&self, canvas: &mut Canvas, points: impl Iterator<Item = (f64, f64)>, color: Rgb) {
        let points: Vec<_> = points.collect();
        for (radius, color) in [(CABLE + 1.2, theme::ink()), (CABLE, color)] {
            for pair in points.windows(2) {
                canvas.fill_capsule(pair[0], pair[1], radius * self.unit, color);
            }
        }
    }

    /// Pedal `i`: its body, its face, awake when it is on, its footswitch, and its name under it.
    fn draw_pedal(&self, canvas: &mut Canvas, i: usize, pedal: &Pedal) {
        let (s, is_on) = (self.layout.scale, self.view.lit[i]);
        let (r, color) = (pedal.body, if is_on { COLORS[i] } else { theme::mix(COLORS[i], WHITE, ASLEEP_PALE) });
        if theme::look() == Look::Cartoon {
            // It stands on the board: its shadow under it.
            fill_rounded(canvas, Rect::new(r.x, r.y, r.w, r.h + 5 * s), theme::ink(), 9 * s);
            fill_framed(canvas, (r, theme::ink(), 9 * s), 2 * s.px(), (color, 7 * s));
        } else {
            hardware::draw_card(canvas, r, None, !is_on, s);
        }
        if theme::look() == Look::Cartoon {
            // The knobs' words are the cards' colour, unreadable on some pedals.
            let knobs = pedal.knobs;
            let plate = Rect::new(knobs.x - 2 * s, knobs.y - 4 * s, knobs.w + 4 * s, knobs.h + 6 * s);
            hardware::draw_card(canvas, plate, None, !is_on, s);
        }
        let mood = match self.edited().map(Player::mood) {
            _ if !is_on => Mood::Asleep,
            Some(Mood::Playing) => Mood::Playing,
            _ => Mood::Idle,
        };
        self.draw_pedal_face(canvas, pedal, (color, mood));
        self.draw_switch(canvas, pedal.switch, is_on);
        let name = FX_DEFS[i].label.to_uppercase();
        let name = fit(&name, r.w, s);
        canvas.text(r.x + (r.w - text_width(&name, s)) / 2, r.bottom() + 9 * s, &name, s, LCD_TEXT);
    }

    fn draw_pedal_face(&self, canvas: &mut Canvas, pedal: &Pedal, (color, mood): (Rgb, Mood)) {
        if theme::look() == Look::Flat {
            return;
        }
        let ((x, y), u) = (pedal.face.exact_center(), self.unit);
        let radius = (f64::from(pedal.face.h) * 0.3).min(f64::from(pedal.face.w) * 0.2);
        draw_eyes(canvas, (x, y - 6.0 * u), radius, color, mood);
        let mouth = y - 6.0 * u + radius * 1.5;
        let half = radius * 0.5;
        if mood == Mood::Asleep {
            canvas.fill_capsule((x - half * 0.6, mouth), (x + half * 0.6, mouth), u, theme::ink());
        } else {
            canvas.fill_capsule((x - half, mouth), (x, mouth + 2.0 * u), u, theme::ink());
            canvas.fill_capsule((x, mouth + 2.0 * u), (x + half, mouth), u, theme::ink());
        }
    }

    /// The footswitch in `r`: its light, its button and its word.
    fn draw_switch(&self, canvas: &mut Canvas, r: Rect, is_on: bool) {
        let (s, u) = (self.layout.scale, self.unit);
        let (x, y) = r.exact_center();
        let light = if is_on { theme::LIVE } else { theme::mix(theme::ink(), WHITE, 0.35) };
        for (radius, color) in [(4.5, theme::ink()), (3.3, light)] {
            canvas.fill_disc((x - 25.0 * u, y), radius * u, (color, color));
        }
        let ring = theme::mix(WHITE, theme::ink(), 0.2);
        for (radius, color) in [(15.5, theme::ink()), (13.5, ring), (9.5, theme::ink()), (8.5, WHITE)] {
            canvas.fill_disc((x, y), radius * u, (color, color));
        }
        let word = if is_on { "ON" } else { "OFF" };
        canvas.text((x + 19.0 * u) as i32, r.text_top(s), word, s, theme::text());
    }

    /// The player whose sound ducks this one, holding the last pedal on a leash.
    fn draw_leash(&self, canvas: &mut Canvas) {
        let Some(who) = self.view.ducker.and_then(|t| self.view.players.get(t)) else { return };
        let (center, radius) = self.layout.ducker();
        let last = self.layout.pedals[FX_COUNT - 1].body;
        let to = (last.exact_center().0, f64::from(last.y) + 2.0 * self.unit);
        let pull = (center.0, to.1 - 6.0 * self.unit);
        self.draw_cable(canvas, curve(center, pull, to), TrackColor::of(who.name).color());
        self.draw_face(canvas, who, center, radius);
        let s = self.layout.scale;
        let words = "ducks this one";
        let x = center.0 as i32 - text_width(words, s) / 2;
        let y = (center.1 - radius) as i32 - (font::SIZE + 8) * s;
        canvas.text(x, y, words, s, LCD_TEXT);
    }

    /// The player whose pedals they are, over its name.
    fn draw_player(&self, canvas: &mut Canvas) {
        let Some(who) = self.edited() else { return };
        let ((center, radius), plate, s) = (self.layout.player(), self.layout.plate, self.layout.scale);
        self.draw_face(canvas, who, center, radius);
        let (ground, ink) = hardware::plate_colors();
        let ground = if who.is_silent { theme::mix(ground, ink, 0.3) } else { ground };
        fill_framed(canvas, (plate, theme::ink(), 7 * s), s.px(), (ground, 7 * s - s.px()));
        let name = fit(who.name, plate.w - 8 * s, s);
        canvas.text(plate.x + (plate.w - text_width(&name, s)) / 2, plate.text_top(s), &name, s, ink);
    }

    fn draw_speaker(&self, canvas: &mut Canvas) {
        let (r, s) = (self.layout.speaker, self.layout.scale);
        hardware::draw_colored_card(canvas, r, cartoon::ORANGE, None, false, s);
        let top = self.layout.speaker_knobs[0].bottom() + 6 * s;
        let front = Rect::new(r.x + 6 * s, top, r.w - 12 * s, r.bottom() - 6 * s - top);
        hardware::draw_screen(canvas, front, s);
        let level = self.edited().map_or(0.0, |who| f64::from(who.level.clamp(0.0, 1.0)));
        let cone = f64::from(front.w.min(front.h)) * 0.44;
        let screen = hardware::screen_color();
        // The middle of its cone moves with the sound.
        for (share, light) in [(1.0, 0.35), (0.78, 0.12), (0.3 + 0.45 * level, 0.45)] {
            let color = theme::mix(screen, WHITE, light);
            canvas.fill_disc(front.exact_center(), cone * share, (color, color));
        }
    }
}
