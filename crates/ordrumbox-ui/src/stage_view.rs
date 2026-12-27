//! The stage: the tracks as players standing in front of the listener, from
//! left to right by their pan, from the back to the front by their volume,
//! in a halo as large as their reverb and with ghosts as far as their echo;
//! beside it, unless it is folded, a line per track with its switches and its
//! two sends. Over the drawer of pads (`jam_view.rs`) it is the same stage, lower.

use crate::canvas::{fit, text_width};
use crate::control::Style;
use crate::image;
use crate::mixer::TrackKnob;
use crate::panel::{Id, Item, Kind, Rect, Skin};
use crate::scale::Scale;
use crate::track_list::TrackList;
use crate::view::MuteSolo;

mod draw;
mod performer;
mod strip;
pub use draw::{StageView, draw};
pub use performer::Performer;
pub use strip::{LiveState, LiveStrip, Strip};

/// The sends set in the list, left to right: the track's settings.
pub const SENDS: [&str; 2] = ["echoSend", "reverbSend"];
/// The space between two controls of the list (at scale 1).
const GAP: i32 = 4;
/// The line of text at the top of the stage (at scale 1).
const TEXT_LINE: i32 = 18;
/// The radius of a player at the front: a part of the stage's height and of
/// its width, whichever is less, for as many players as `CROWD`; less past them.
const OF_HEIGHT: f64 = 0.095;
const OF_WIDTH: f64 = 0.065;
const CROWD: f64 = 12.0;
/// The smallest a player at the front gets (at scale 1).
const MIN_RADIUS: i32 = 9;
/// How big a player at the back is next to one at the front.
const AT_THE_BACK: f64 = 0.55;
/// How much further down the back's ends are than its middle, in parts of the stage's depth.
const BOW: f64 = 0.24;
/// The radius of the halo without and with all its reverb, and how far the
/// last ghost is without and with all its echo, in radii of the player.
const HALO: (f64, f64) = (1.2, 1.9);
const GHOSTS: (f64, f64) = (1.3, 3.2);
/// The room under a player at the front for its name (at scale 1).
const NAME_ROOM: i32 = 22;
/// The plate of a name: how far under the player's feet, its height, the room
/// of its speaker, and the longest name it shows (at scale 1).
const PLATE_GAP: i32 = 3;
const PLATE_H: i32 = 16;
const SPEAKER_W: i32 = 24;
const MOST_NAME: i32 = 66;
/// Where the feet of a player are under its middle, in its radius.
const FEET: f64 = 1.02;
/// The radius of a grip, and how far from it a press still takes it (at scale 1).
const GRIP: f64 = 4.0;
const GRIP_REACH: f64 = 8.0;
/// The step of what a drag sets.
const STEPS_PER_UNIT: f64 = 100.0;

/// What the stage shows of a track: its settings, as they play now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Player {
    /// From -1, left, to 1, right.
    pub pan: f64,
    /// From 0 to 1, as the two sends.
    pub volume: f64,
    pub echo: f64,
    pub reverb: f64,
}

/// What of a player the mouse takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    /// The player: its pan and its volume.
    Body,
    /// The edge of its halo: its reverb.
    Halo,
    /// Its last ghost: its echo.
    Ghost,
}

/// What of the stage is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageSpot {
    /// A track's line in the list.
    Line(usize),
    Player(usize, Grip),
    /// Who plays at the back.
    Musician,
}

/// A player's place: its centre and its radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub center: (f64, f64),
    pub radius: f64,
}

/// What the stage is laid out in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageGround {
    pub area: Rect,
    /// The list is shown at the left of the stage.
    pub has_list: bool,
    /// The drawer of pads is open under it.
    pub has_pads: bool,
}

/// Where the stage's parts are.
#[derive(Debug, Clone, PartialEq)]
pub struct StageLayout {
    scale: Scale,
    list: Option<TrackList>,
    stage: Rect,
    pub strip: Strip,
    /// The middle, and how far from it a pan goes.
    middle: f64,
    half: f64,
    /// Where the silent and the loudest players of the middle stand.
    back: f64,
    front: f64,
    /// The radius of a player at the front.
    radius: f64,
}

impl StageLayout {
    /// The stage and its list in `ground`, the list on the tracks from `first_track` on.
    #[must_use]
    pub fn new(ground: StageGround, (track_count, first_track): (usize, usize), scale: Scale) -> Self {
        let split = ground.has_list.then(|| TrackList::split(ground.area, scale));
        let (list, stage) = split.map_or((None, ground.area), |(list, stage)| (Some(list), stage));
        let px = |units: i32| f64::from(units * scale);
        let (w, h) = (f64::from(stage.w), f64::from(stage.h));
        let crowd = (CROWD / (track_count.max(1) as f64)).sqrt().min(1.0);
        let radius = ((h * OF_HEIGHT).min(w * OF_WIDTH) * crowd).max(px(MIN_RADIUS));
        let reach = radius * HALO.1 + px(GRIP as i32);
        let back = f64::from(stage.y) + px(TEXT_LINE + strip::STRIP_H) + reach * AT_THE_BACK;
        let front = f64::from(stage.bottom()) - reach.max(radius + px(NAME_ROOM));
        let middle = f64::from(stage.x) + w / 2.0;
        Self {
            scale,
            list: list.map(|area| TrackList::new(area, (track_count, first_track), track_count, scale)),
            stage,
            strip: Strip::new(stage, musician_place(stage, radius, scale), ground.has_pads, scale),
            middle,
            half: (w / 2.0 - reach).max(1.0),
            back,
            front: front.max(back + 1.0),
            radius,
        }
    }

    /// The list, unless it is folded.
    #[must_use]
    pub const fn list(&self) -> Option<&TrackList> {
        self.list.as_ref()
    }

    /// How much further down than in the middle the back is at `pan`.
    fn bow(&self, pan: f64) -> f64 {
        (self.front - self.back) * BOW * pan * pan
    }

    /// How far down a player of `volume` stands at `pan`.
    fn depth(&self, pan: f64, volume: f64) -> f64 {
        let back = self.back + self.bow(pan);
        back + (self.front - back) * volume
    }

    /// Where `player` stands.
    #[must_use]
    pub fn place(&self, player: Player) -> Place {
        let (pan, volume) = (player.pan.clamp(-1.0, 1.0), player.volume.clamp(0.0, 1.0));
        Place {
            center: (self.middle + self.half * pan, self.depth(pan, volume)),
            radius: self.radius * (AT_THE_BACK + (1.0 - AT_THE_BACK) * volume),
        }
    }

    /// The radius of the halo of `player`.
    fn halo(&self, player: Player) -> f64 {
        self.place(player).radius * (HALO.0 + (HALO.1 - HALO.0) * player.reverb.clamp(0.0, 1.0))
    }

    /// How far the last ghost of `player` is, toward the middle of the stage: negative to the left.
    fn ghost(&self, player: Player) -> f64 {
        let reach = self.place(player).radius * (GHOSTS.0 + (GHOSTS.1 - GHOSTS.0) * player.echo.clamp(0.0, 1.0));
        reach * ghost_side(player)
    }

    /// Where `grip` of `player` is.
    #[must_use]
    pub fn grip(&self, player: Player, grip: Grip) -> (f64, f64) {
        let (x, y) = self.place(player).center;
        match grip {
            Grip::Body => (x, y),
            Grip::Halo => (x, y - self.halo(player)),
            Grip::Ghost => (x + self.ghost(player), y),
        }
    }

    /// `player` once its `grip` is moved to `(x, y)`.
    #[must_use]
    pub fn moved(&self, player: Player, grip: Grip, (x, y): (f64, f64)) -> Player {
        let Place { center, radius } = self.place(player);
        let share = |distance: f64, (from, to): (f64, f64)| rounded((distance / radius - from) / (to - from), 0.0);
        match grip {
            Grip::Body => {
                let pan = rounded((x - self.middle) / self.half, -1.0);
                let back = self.back + self.bow(pan);
                Player { pan, volume: rounded((y - back) / (self.front - back), 0.0), ..player }
            }
            Grip::Halo => Player { reverb: share(center.1 - y, HALO), ..player },
            Grip::Ghost => Player { echo: share((x - center.0) * ghost_side(player), GHOSTS), ..player },
        }
    }

    /// The tracks of `players` from the back to the front, the focused one before them all.
    pub(crate) fn from_the_back(players: &[Player], focused: Option<usize>) -> Vec<usize> {
        let mut order: Vec<usize> = (0..players.len()).collect();
        let key = |t: usize| (focused == Some(t), players[t].volume);
        order.sort_by(|&a, &b| key(a).0.cmp(&key(b).0).then(key(a).1.total_cmp(&key(b).1)));
        order
    }

    /// The musician's place, at the back of the stage.
    fn musician(&self) -> Rect {
        musician_place(self.stage, self.radius, self.scale)
    }

    /// The plate under `player` with its `name`, on the stage whole: a click on it mutes the track.
    #[must_use]
    pub fn plate(&self, player: Player, name: &str) -> Rect {
        let s = self.scale;
        let Place { center: (x, y), radius } = self.place(player);
        let w = text_width(&plate_name(name, s), s) + (SPEAKER_W + 6) * s;
        let most = (self.stage.right() - w - 2 * s).max(self.stage.x);
        let x = (x as i32 - w / 2).clamp(self.stage.x + (2 * s).min(most - self.stage.x), most);
        Rect::new(x, (y + radius * FEET) as i32 + PLATE_GAP * s, w, PLATE_H * s)
    }

    /// What is at `(x, y)`: the grips of the focused player first, then what is the furthest in front.
    #[must_use]
    pub fn spot_at(&self, players: &[Player], focused: Option<usize>, (x, y): (i32, i32)) -> Option<StageSpot> {
        if let Some(t) = self.list().and_then(|list| list.track_at(x, y)) {
            return Some(StageSpot::Line(t));
        }
        let within = |(cx, cy): (f64, f64), reach: f64| (f64::from(x) - cx).hypot(f64::from(y) - cy) <= reach;
        let reach = GRIP_REACH * f64::from(self.scale.px());
        if let Some((t, &player)) = focused.and_then(|t| Some((t, players.get(t)?))) {
            let held = [Grip::Halo, Grip::Ghost].into_iter().find(|&grip| within(self.grip(player, grip), reach));
            if let Some(grip) = held {
                return Some(StageSpot::Player(t, grip));
            }
        }
        let is_under = |t: &usize| {
            let place = self.place(players[*t]);
            within(place.center, place.radius)
        };
        let player = Self::from_the_back(players, focused).into_iter().rev().find(is_under);
        let musician = || self.musician().contains(x, y).then_some(StageSpot::Musician);
        player.map(|t| StageSpot::Player(t, Grip::Body)).or_else(musician)
    }

    /// The box round `player`, its tooltip's.
    #[must_use]
    pub fn player_box(&self, player: Player) -> Rect {
        let Place { center: (x, y), radius } = self.place(player);
        let side = (2.0 * radius) as i32;
        // Its plate is under it: the tooltip goes past it.
        Rect::new((x - radius) as i32, (y - radius) as i32, side, side + NAME_ROOM * self.scale)
    }

    /// The controls of the list: each track's switches and sends.
    #[must_use]
    pub fn items(&self, players: &[Player], switches: &[MuteSolo]) -> Vec<Item> {
        let mut items = Vec::new();
        let Some(list) = self.list() else { return items };
        for t in list.tracks() {
            let (Some(row), Some(player)) = (list.row(t), players.get(t)) else { continue };
            list.push_switches(&mut items, (t, row), switches.get(t).copied().unwrap_or_default());
            for (i, (key, value)) in SENDS.into_iter().zip([player.echo, player.reverb]).enumerate() {
                let Some(knob) = TrackKnob::of(key) else { continue };
                let spec = knob.spec.styled(Style::Slider);
                let kind = Kind::Value { spec, value, label: None, text: String::new(), lfo: false };
                items.push(Item::new(Some(Id::MixerKnob(t, key)), self.send(list, row, i), kind).skinned(Skin::Card));
            }
        }
        items
    }

    /// The slider of send `i` in the line `row` of the list.
    fn send(&self, list: &TrackList, row: Rect, i: usize) -> Rect {
        let room = list.controls(row);
        let w = (room.w - GAP * self.scale) / 2;
        let x = if i == 0 { room.x } else { room.right() - w };
        Rect::new(x, room.y, w, room.h)
    }
}

/// The place of the musician at the back of `stage`, among players of `radius` at the front.
fn musician_place(stage: Rect, radius: f64, s: Scale) -> Rect {
    let h = (radius * 2.6) as i32;
    let w = image::dj(image::DJ_REST).width_for(h);
    Rect::new(stage.x + (stage.w - w) / 2, stage.y + TEXT_LINE * s, w, h)
}

/// What the plate of `name` has room for.
fn plate_name(name: &str, s: Scale) -> String {
    fit(name, MOST_NAME * s, s)
}

/// The side the ghosts of `player` go to, the one with the most room: -1 left, 1 right.
fn ghost_side(player: Player) -> f64 {
    if player.pan > 0.0 { -1.0 } else { 1.0 }
}

/// `value` from `least` to 1, on the steps a drag or a key sets.
pub fn rounded(value: f64, least: f64) -> f64 {
    // `+ 0.0`: no minus zero.
    (value.clamp(least, 1.0) * STEPS_PER_UNIT).round() / STEPS_PER_UNIT + 0.0
}

#[cfg(test)]
mod tests;
