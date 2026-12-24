//! Drawing the stage: its floor, lighter where the players are louder, the
//! DJ at the back, the players with their halos and ghosts, and the lines of
//! the list.

use super::{GHOSTS, GRIP, Grip, Place, Player, SENDS, StageLayout, TEXT_LINE};
use crate::canvas::{Canvas, fit, small_char_width, text_width};
use crate::character::{Character, Mood};
use crate::font;
use crate::image::{self, ScaledCache};
use crate::mixer::TrackKnob;
use crate::note_look::note_gradient;
use crate::panel::{Rect, hardware};
use crate::theme::{self, Look, Rgb, WHITE, cartoon};
use crate::track_list::{LineState, mood};
use crate::view::MuteSolo;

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
    /// The DJ's pose (`image::dj`).
    pub dj_pose: usize,
    /// Where the DJ is made at the height drawn.
    pub images: &'a ScaledCache,
}

impl StageView<'_> {
    /// Whether track `t` is not to be heard: muted, or not among those soloed.
    fn is_silent(&self, t: usize) -> bool {
        let is_solo_on = self.switches.iter().any(|switches| switches.solo);
        self.switches.get(t).is_some_and(|switches| switches.mute || (is_solo_on && !switches.solo))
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
/// How much of its colour a silent player keeps.
const SILENT: f64 = 0.35;

/// Paint the stage under the controls of its list.
pub fn draw(canvas: &mut Canvas, view: &StageView, layout: &StageLayout) {
    let painter = Painter { view, layout, unit: f64::from(layout.scale.px()) };
    hardware::draw_screen(canvas, layout.stage, layout.scale);
    painter.draw_floor(canvas);
    painter.draw_dj(canvas);
    let order = StageLayout::from_the_back(view.players, view.focused);
    for &t in &order {
        painter.draw_player(canvas, t);
    }
    // After every player: a name is read even behind one.
    for &t in &order {
        painter.draw_name(canvas, t);
    }
    if let Some(&player) = view.focused.and_then(|t| view.players.get(t)) {
        painter.draw_grip(canvas, layout.grip(player, Grip::Halo));
        painter.draw_grip(canvas, layout.grip(player, Grip::Ghost));
    }
    painter.draw_texts(canvas);
    painter.draw_list(canvas);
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
    place.center.1 + place.radius * 1.02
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

    fn draw_dj(&self, canvas: &mut Canvas) {
        let dj = self.layout.dj();
        canvas.draw_scaled(dj.x, dj.y, &self.view.images.image(&image::dj(self.view.dj_pose), dj.h), u8::MAX);
    }

    /// The colour of track `t`, faded when it is silent.
    fn color(&self, t: usize) -> Rgb {
        let color = theme::track(t);
        if self.view.is_silent(t) { theme::mix(theme::muted(), color, SILENT) } else { color }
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
        let mood = mood(self.view.is_silent(t), self.view.level(t));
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

    /// The name of player `t` under it, on a plate of the floor's colour, or of the selection's when it is focused.
    fn draw_name(&self, canvas: &mut Canvas, t: usize) {
        let (Some(name), Some(&player)) = (self.view.names.get(t), self.view.players.get(t)) else { return };
        let (s, is_focused) = (self.layout.scale, self.view.focused == Some(t));
        let place = self.layout.place(player);
        let (x, foot) = (place.center.0, foot(place));
        let w = text_width(name, s);
        let (x, y) = (x as i32 - w / 2, foot as i32 + 4 * s);
        let plate = if is_focused { theme::selection() } else { floor_color(player.volume) };
        let h = font::SIZE * s + 2 * s;
        canvas.fill_rounded_gradient(x - 3 * s, y - s.px(), w + 6 * s, h, (plate, plate), 3 * s);
        let color = match theme::look() {
            Look::Flat if is_focused => theme::BLACK,
            Look::Cartoon if is_focused => WHITE,
            _ => floor_text(),
        };
        canvas.text(x, y, name, s, color);
    }

    fn draw_grip(&self, canvas: &mut Canvas, center: (f64, f64)) {
        for (radius, color) in [(GRIP + 1.0, theme::ink()), (GRIP, theme::VALUE), (1.2, theme::ink())] {
            canvas.fill_disc(center, radius * self.unit, (color, color));
        }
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
        let side = if player.pan < 0.0 {
            "left "
        } else if player.pan > 0.0 {
            "right"
        } else {
            "     "
        };
        let percent = |value: f64| (value * 100.0).round();
        Some(format!(
            "{name}   volume {:3} %   pan {:3} {side}   reverb {:3} %   echo {:3} %",
            percent(player.volume),
            percent(player.pan.abs()),
            percent(player.reverb),
            percent(player.echo)
        ))
    }

    /// The lines of the list, and over them the names of the sends.
    fn draw_list(&self, canvas: &mut Canvas) {
        let (list, s) = (self.layout.list(), self.layout.scale);
        for t in list.tracks() {
            let state = LineState {
                is_focused: self.view.focused == Some(t),
                is_muted: self.view.switches.get(t).is_some_and(|switches| switches.mute),
                level: self.view.level(t),
            };
            let name = self.view.names.get(t).copied().unwrap_or("");
            list.draw_row(canvas, (t, name), state, theme::track(t));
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
