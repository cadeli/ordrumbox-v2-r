//! Drawing the stage: its floor, lighter where the players are louder, the
//! DJ at the back, the players with their halos and ghosts, and the lines of
//! the list.

use ordrumbox_core::automation::pan_label;

use super::{
    FEET, GHOSTS, GRIP, Grip, LiveState, Performer, Place, Player, SENDS, SPEAKER_W, StageLayout, TEXT_LINE, performer,
    plate_name, strip,
};
use crate::canvas::{Canvas, fit, small_char_width, text_width};
use crate::character::{Character, Mood};
use crate::font;
use crate::image::ScaledCache;
use crate::mixer::TrackKnob;
use crate::note_look::note_gradient;
use crate::panel::{StageFace, fill_rounded, hardware};
use crate::rect::Rect;
use crate::stage_face;
use crate::theme::{self, Look, Rgb, TrackColor, WHITE, cartoon};
use crate::track_list::{LineState, TrackList, mood};
use crate::track_switches::MuteSolo;
use crate::view::{Heard, silent_color};

/// What the stage shows.
#[derive(Debug)]
pub struct StageView<'a> {
    /// Each track: its name, what it is set to, its switches and its level.
    pub names: &'a [&'a str],
    pub players: &'a [Player],
    pub switches: &'a [MuteSolo],
    pub levels: &'a [f32],
    /// The track the track editor edits.
    pub focused: Option<usize>,
    /// The tracks a MIDI controller mutes, a bit each.
    pub live_muted: u64,
    /// Who plays at the back, and its pose while something plays.
    pub performer: Performer,
    pub pose: Option<usize>,
    /// The tick that plays, while a fill or a drop is heard.
    pub confetti: Option<u64>,
    pub live: LiveState,
    /// Where the musician is made at the height drawn.
    pub images: &'a ScaledCache,
}

impl StageView<'_> {
    /// Which tracks are heard.
    fn heard(&self) -> Heard<'_> {
        Heard { switches: self.switches, live_muted: self.live_muted }
    }

    fn level(&self, t: usize) -> f32 {
        self.levels.get(t).copied().unwrap_or(0.0)
    }
}

/// How many steps the floor has from the back to the front.
const FLOOR_STEPS: i32 = 4;
/// The ghosts of an echo, from the player on: how much smaller, and how much of the player's colour each has.
const GHOST_LOOKS: [(f64, f64); 3] = [(0.8, 0.6), (0.66, 0.4), (0.52, 0.24)];
/// The opacity of a halo with all its reverb.
const HALO_OPACITY: f64 = 110.0;
/// How high a player jumps at full level, in its radius.
const JUMP: f64 = 0.35;

/// Paint the stage under the controls of its strip and of its list.
pub fn draw(canvas: &mut Canvas, view: &StageView, layout: &StageLayout) {
    let painter = Painter { view, layout, unit: f64::from(layout.scale.px()) };
    hardware::draw_screen(canvas, layout.stage, layout.scale);
    painter.draw_floor(canvas);
    if let Some(tick) = view.confetti {
        performer::draw_confetti(canvas, layout.stage.inset(2 * layout.scale), tick, layout.scale.px());
    }
    painter.draw_musician(canvas);
    let order = StageLayout::from_the_back(view.players, view.focused);
    for &t in &order {
        painter.draw_player(canvas, t);
    }
    // After every player: a name is read even behind one.
    for &t in &order {
        painter.draw_name(canvas, t);
    }
    if let Some(&player) = view.focused.and_then(|t| view.players.get(t)) {
        painter.draw_grip(canvas, layout.grip(player, Grip::Halo), "REVERB");
        painter.draw_grip(canvas, layout.grip(player, Grip::Ghost), "ECHO");
    }
    painter.draw_texts(canvas);
    strip::draw(canvas, layout, view.live);
    painter.draw_list(canvas, layout.list());
    stage_face::draw(canvas, layout.faces, StageFace::Tracks, layout.scale);
}

/// The colour of the floor, `share` of the way from the back to the front.
fn floor_color(share: f64) -> Rgb {
    match theme::look() {
        Look::Flat => theme::mix(hardware::screen_color(), WHITE, 0.05 + 0.12 * share),
        Look::Cartoon => theme::mix(cartoon::VIOLET, WHITE, 0.45 + 0.55 * share),
    }
}

/// Where the feet of a player are.
fn foot(place: Place) -> f64 {
    place.center.1 + place.radius * FEET
}

/// The colour of what is written on the floor.
fn floor_text() -> Rgb {
    match theme::look() {
        Look::Flat => hardware::LCD_TEXT,
        Look::Cartoon => theme::ink(),
    }
}

/// What the parts of a drawing share.
struct Painter<'a> {
    view: &'a StageView<'a>,
    layout: &'a StageLayout,
    /// A pixel at scale 1.
    unit: f64,
}

impl Painter<'_> {
    /// The floor, a step per share of the volume, each a shade lighter to the front.
    fn draw_floor(&self, canvas: &mut Canvas) {
        for step in 0..FLOOR_STEPS {
            let color = floor_color(f64::from(step) / f64::from(FLOOR_STEPS - 1));
            self.draw_floor_from(canvas, f64::from(step) / f64::from(FLOOR_STEPS), color);
        }
    }

    /// The floor from where players of `volume` stand on: whole runs, then
    /// its edge smoothed, a pixel per column.
    fn draw_floor_from(&self, canvas: &mut Canvas, volume: f64, color: Rgb) {
        // Inside the rounded corners of the screen.
        let floor = self.layout.stage.inset(3 * self.layout.scale);
        let edge_at = |x: i32| {
            let pan = (f64::from(x) + 0.5 - self.layout.middle) / self.layout.half;
            self.layout.depth(pan, volume)
        };
        let (mut left, mut right) = (floor.x + floor.w / 2, floor.x + floor.w / 2);
        for y in floor.y..floor.bottom() {
            // Wider at each row: the edge only goes down from the middle.
            while left > floor.x && edge_at(left - 1) <= f64::from(y) {
                left -= 1;
            }
            while right < floor.right() && edge_at(right) <= f64::from(y) {
                right += 1;
            }
            canvas.fill_rect(left, y, right - left, 1, color);
        }
        for x in floor.x..floor.right() {
            let edge = edge_at(x);
            let y = edge.floor();
            if (floor.y..floor.bottom()).contains(&(y as i32)) {
                canvas.shade_rect(x, y as i32, 1, 1, color, ((y + 1.0 - edge) * 255.0) as u8);
            }
        }
    }

    fn draw_musician(&self, canvas: &mut Canvas) {
        let place = self.layout.musician();
        let image = self.view.images.image(&self.view.performer.image(self.view.pose), place.h);
        canvas.draw_scaled(place.x, place.y, &image, u8::MAX);
    }

    fn track_color(&self, t: usize) -> Rgb {
        TrackColor::of(self.view.names.get(t).copied().unwrap_or("")).color()
    }

    /// The colour of track `t`, faded when it is silent.
    fn color(&self, t: usize) -> Rgb {
        silent_color(self.track_color(t), theme::muted(), self.view.heard().is_silent(t))
    }

    /// Player `t`: its halo, its ghosts, its shadow and itself.
    fn draw_player(&self, canvas: &mut Canvas, t: usize) {
        let Some(&player) = self.view.players.get(t) else { return };
        let name = self.view.names.get(t).copied().unwrap_or("");
        let (place, color) = (self.layout.place(player), self.color(t));
        let is_focused = self.view.focused == Some(t);
        self.draw_halo(canvas, (player, place), color, is_focused);
        self.draw_ghosts(canvas, (player, place), name, color);
        let Place { center: (x, y), radius } = place;
        let shadow = theme::mix(floor_color(player.volume), theme::BLACK, 0.25);
        let foot = foot(place);
        canvas.fill_capsule((x - radius * 0.55, foot), (x + radius * 0.55, foot), radius * 0.13, shadow);
        let mood = mood(self.view.heard().is_silent(t), self.view.level(t));
        let jump = f64::from(self.view.level(t).clamp(0.0, 1.0)) * JUMP * radius;
        let center = (x, if mood == Mood::Asleep { y } else { y - jump });
        if theme::look() == Look::Cartoon {
            Character::of(name).draw_face(canvas, center, radius * 0.92, color, mood);
        } else {
            canvas.fill_disc(center, radius * 0.92, note_gradient(color, mood == Mood::Playing));
        }
    }

    /// The halo of a player: as large and as bright as its reverb, its edge drawn when it is focused.
    fn draw_halo(&self, canvas: &mut Canvas, (player, place): (Player, Place), color: Rgb, is_focused: bool) {
        let radius = self.layout.halo(player);
        // Transparent, not a disc: what stands behind shows through.
        let opacity = (player.reverb.clamp(0.0, 1.0) * 0.6 + 0.4) * HALO_OPACITY;
        if player.reverb > 0.0 {
            canvas.shade_arc(place.center, (0.0, radius), (0.0, 360.0), (color, opacity as u8));
        }
        if is_focused {
            let line = self.unit * 1.2;
            canvas.shade_arc(place.center, (radius - line, radius + line), (0.0, 360.0), (floor_text(), 200));
        }
    }

    /// The ghosts of a player, the furthest first, as far as its echo.
    fn draw_ghosts(&self, canvas: &mut Canvas, (player, place): (Player, Place), name: &str, color: Rgb) {
        if player.echo <= 0.0 {
            return;
        }
        let reach = self.layout.ghost(player);
        for (i, (size, share)) in GHOST_LOOKS.into_iter().enumerate().rev() {
            let along = (i + 1) as f64 / GHOST_LOOKS.len() as f64;
            let center = (place.center.0 + reach * along, place.center.1);
            let color = theme::mix(floor_color(player.volume), color, share);
            let radius = place.radius * size;
            if theme::look() == Look::Cartoon {
                Character::of(name).draw_silhouette(canvas, center, radius, color);
            } else {
                canvas.fill_disc(center, radius, (color, color));
            }
        }
    }

    /// The name of player `t` under it, on its plate, beside a speaker: crossed when the track is muted.
    fn draw_name(&self, canvas: &mut Canvas, t: usize) {
        let (Some(name), Some(&player)) = (self.view.names.get(t), self.view.players.get(t)) else { return };
        let s = self.layout.scale;
        let plate = self.layout.plate(player, name);
        let (is_muted, is_focused) = (self.view.heard().is_muted(t), self.view.focused == Some(t));
        let (ground, ink) = match (is_muted, is_focused, theme::look()) {
            (true, ..) => (theme::mix(theme::ink(), self.track_color(t), 0.25), WHITE),
            (false, true, Look::Cartoon) => (theme::selection(), WHITE),
            _ => hardware::plate_colors(),
        };
        let edge = if is_focused { theme::selection() } else { theme::ink() };
        fill_rounded(canvas, plate, edge, 7 * s);
        fill_rounded(canvas, plate.inset(s.px() * 3 / 2), ground, 6 * s);
        self.draw_speaker(canvas, (plate.x + 7 * s, plate.y + plate.h / 2), is_muted, ink);
        canvas.text(plate.x + SPEAKER_W * s, plate.text_top(s), &plate_name(name, s), s, ink);
    }

    /// A speaker from `(x, middle)` on: its two waves, or a cross in their place.
    fn draw_speaker(&self, canvas: &mut Canvas, (x, middle): (i32, i32), is_muted: bool, color: Rgb) {
        let (s, u) = (self.layout.scale, self.unit);
        let at = |across: f64, down: f64| (f64::from(x) + across * u, f64::from(middle) + down * u);
        let horn = [at(0.0, -2.0), at(3.0, -2.0), at(7.0, -5.0), at(7.0, 5.0), at(3.0, 2.0), at(0.0, 2.0)];
        canvas.fill_polygon(&horn, 0.0, color);
        if is_muted {
            for side in [-3, 3] {
                canvas.line((x + 9 * s, middle + side * s), (x + 15 * s, middle - side * s), 2 * s.px(), color);
            }
            return;
        }
        for (across, half) in [(9, 2), (12, 4)] {
            canvas.fill_rect(x + across * s, middle - half * s, s.px() * 3 / 2, 2 * half * s, color);
        }
    }

    /// A grip, and over it what it sets.
    fn draw_grip(&self, canvas: &mut Canvas, center: (f64, f64), name: &str) {
        for (radius, color) in [(GRIP + 1.0, theme::ink()), (GRIP, theme::VALUE), (1.2, theme::ink())] {
            canvas.fill_disc(center, radius * self.unit, (color, color));
        }
        let s = self.layout.scale;
        // Pixels: rounding to the nearest is meant.
        let (x, y) = (center.0.round() as i32, (center.1 - (GRIP + 4.0) * self.unit).round() as i32);
        // On a plate of its own: the grip may be over any player.
        let (w, h) = (text_width(name, s) + 6 * s, (font::SIZE + 4) * s);
        let plate = Rect::new(x - w / 2, y - h, w, h);
        fill_rounded(canvas, plate, theme::ink(), 3 * s);
        canvas.text(plate.x + 3 * s, plate.text_top(s), name, s, WHITE);
    }

    /// The sides, and between them the settings of the focused track.
    fn draw_texts(&self, canvas: &mut Canvas) {
        let (stage, s) = (self.layout.stage, self.layout.scale);
        let inset = (TEXT_LINE - font::SIZE) / 2 * s;
        let top = stage.y + inset;
        let mut line = |text: &str, x: i32| canvas.text(x, top, text, s, hardware::LCD_TEXT);
        line("LEFT", stage.x + inset);
        line("RIGHT", stage.right() - inset - text_width("RIGHT", s));
        let text = self.view.focused.and_then(|t| self.settings(t));
        let text = text.unwrap_or_else(|| "no track on stage".to_owned());
        let text = fit(&text, stage.w - 2 * (text_width("RIGHT", s) + 2 * inset), s);
        line(&text, stage.x + (stage.w - text_width(&text, s)) / 2);
    }

    /// What track `t` is set to, in words of a fixed width.
    fn settings(&self, t: usize) -> Option<String> {
        let (name, player) = (self.view.names.get(t)?, self.view.players.get(t)?);
        let percent = |value: f64| (value * 100.0).round();
        Some(format!(
            "{name}   volume {:3} %   pan {:6}   reverb {:3} %   echo {:3} %",
            percent(player.volume),
            pan_label(player.pan),
            percent(player.reverb),
            percent(player.echo)
        ))
    }

    /// The lines of the list, and over them the names of the sends.
    fn draw_list(&self, canvas: &mut Canvas, list: &TrackList) {
        let s = self.layout.scale;
        for t in list.tracks() {
            let state = LineState {
                is_focused: self.view.focused == Some(t),
                is_silent: self.view.heard().is_silent(t),
                level: self.view.level(t),
            };
            let name = self.view.names.get(t).copied().unwrap_or("");
            list.draw_row(canvas, (t, name), state, self.track_color(t));
        }
        let head: Rect = list.head();
        for (i, knob) in SENDS.iter().filter_map(|key| TrackKnob::of(key)).enumerate() {
            let column = self.layout.send(head, i);
            let w = knob.label.chars().count() as i32 * small_char_width(s);
            canvas.small_text(column.x + (column.w - w) / 2, column.text_top(s), knob.label, s, theme::text());
        }
    }
}

const _: () = assert!(GHOSTS.0 > 1.0, "a grip is off its player");
