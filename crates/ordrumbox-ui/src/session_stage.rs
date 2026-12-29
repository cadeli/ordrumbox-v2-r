//! The session's side of the stage (Ctrl+6): the tracks placed by their pan
//! and their volume, their reverb and echo sends pulled from their halo and
//! their ghosts. It sets what the mixer sets, the song's lanes included. The
//! drawer of pads under it is JAM (`session_jam.rs`).

use super::session_automation_live::MixerMove;
use super::session_chrome::GridHold;
use super::session_draw::pose_at;
use super::session_jam_learn::Learn;
use super::session_panel::PanelLayout;
use super::session_types::{MainEditor, Workspace};
use super::{Session, session_types::WheelMode};
use crate::canvas::Canvas;
use crate::command::Command;
use crate::editors;
use crate::gesture::is_drag_start;
use crate::mixer::TrackKnob;
use crate::panel::{Id, Item, JamControl, Kind, TriggerLight};
use crate::scale::Scale;
use crate::stage_view::{self, Grip, Performer, Player, SENDS, StageGround, StageLayout, StageSpot, StageView};
use crate::ui_input::PointerShape;
use crate::view::{MuteSolo, Spot};
use ordrumbox_core::json::Value;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{AutomationTarget, Switch, Trigger};
use ordrumbox_logic::UndoStep;
use std::time::Instant;

/// The beats a musician plays before the next one takes his place.
const TURN_BEATS: u64 = 16;
/// How near the middle, and how near where it was pressed, a player's pan
/// stays: the volume is set without moving the sound.
const PAN_MAGNET: f64 = 0.04;
/// How far a key moves a track on the stage.
const KEY_STEP: f64 = 0.05;

/// A player pressed on the stage, or one of its grips.
#[derive(Debug, Clone, Copy)]
pub(super) struct StageDrag {
    track: usize,
    grip: Grip,
    press: (i32, i32),
    /// From the pointer to the grip's middle, kept while it moves.
    offset: (f64, f64),
    /// The pointer left the press: no click.
    is_started: bool,
    /// The pan it was pressed at, until the pointer goes further than its magnet.
    held_pan: Option<f64>,
}

/// What the stage shows round its players, and its MIDI button.
#[derive(Debug, Clone, Copy)]
pub(super) struct StagePanels {
    /// The MIDI button is lit: a control clicked is bound, not played.
    pub(super) learn: Option<Learn>,
    /// The drawer of pads is open.
    pub(super) has_pads: bool,
    /// The pedals are in its place, unless its pads are open.
    pub(super) has_pedals: bool,
    /// The list is shown, and is while the drawer is open.
    pub(super) has_list: bool,
    pub(super) has_list_over_pads: bool,
}

impl Default for StagePanels {
    fn default() -> Self {
        Self { learn: None, has_pads: false, has_pedals: false, has_list: true, has_list_over_pads: false }
    }
}

impl StagePanels {
    /// Whether the list is shown, the drawer as it is.
    const fn is_list_shown(self) -> bool {
        if self.has_pads { self.has_list_over_pads } else { self.has_list }
    }
}

/// The settings of `player` that `grip` moves.
fn settings_of(player: Player, grip: Grip) -> Vec<(&'static str, f64)> {
    let [echo, reverb] = SENDS;
    match grip {
        Grip::Body => vec![("pan", player.pan), (AutomationTarget::Volume.track_key(), player.volume)],
        Grip::Halo => vec![(reverb, player.reverb)],
        Grip::Ghost => vec![(echo, player.echo)],
    }
}

impl Session {
    /// The stage is shown (the kit editor opens over it).
    pub(super) fn is_stage_open(&self) -> bool {
        self.main_editor() == MainEditor::Stage
    }

    /// View > Stage: the stage in the place of the grid, or back.
    pub fn toggle_stage(&mut self) {
        let open = self.workspace == Workspace::Stage;
        self.set_workspace(if open { Workspace::Grid } else { Workspace::Stage });
    }

    /// The LIST button: the list folded, or shown again; over the pads and without them apart.
    pub(super) fn toggle_stage_list(&mut self) {
        let panels = &mut self.chrome.stage;
        let shown = if panels.has_pads { &mut panels.has_list_over_pads } else { &mut panels.has_list };
        *shown = !*shown;
        self.chrome.widgets.focus = None;
    }

    /// The stage in the main editor's region of a window of `size`, or over
    /// the pads, when it is shown.
    pub(super) fn stage_layout(&self, size: (i32, i32, Scale)) -> Option<StageLayout> {
        let pattern = self.pattern().filter(|_| self.is_stage_open() && !self.is_pedals_open())?;
        let scale = size.2;
        let editor = self.stage_area(size);
        let jam = self.jam_layout(size);
        let ground = StageGround {
            area: jam.as_ref().map_or(editor, |jam| jam.scene),
            has_list: self.chrome.stage.is_list_shown(),
            has_pads: jam.is_some(),
        };
        Some(StageLayout::new(ground, (pattern.tracks.len(), self.chrome.row_window.first()), scale))
    }

    /// Track `t` on the stage, as the song's lanes set it while it plays.
    pub(super) fn player(&self, t: usize) -> Option<Player> {
        let track = self.track(t)?;
        let shown = |key: &str| TrackKnob::of(key).map_or(0.0, |knob| self.shown_track_knob(t, track, knob));
        let volume = self.automated_now(t, AutomationTarget::Volume).unwrap_or(track.volume);
        let [echo, reverb] = SENDS.map(shown);
        Some(Player { pan: shown("pan"), volume, echo, reverb })
    }

    /// How much a knob of a MIDI controller leaves of the volume of track `t`, from 0 to 1.
    fn live_gain(&self, t: usize) -> f64 {
        self.controls.mix().tracks.get(t).map_or(1.0, |track| f64::from(track.gain))
    }

    /// Track `t` where the stage shows it: a knob of a MIDI controller sends it back.
    fn standing(&self, t: usize) -> Option<Player> {
        self.player(t).map(|player| Player { volume: player.volume * self.live_gain(t), ..player })
    }

    /// Every track of the pattern on the stage.
    pub(super) fn players(&self) -> Vec<Player> {
        (0..self.pattern().map_or(0, |pattern| pattern.tracks.len())).filter_map(|t| self.standing(t)).collect()
    }

    /// The controls of the stage: its list's, its strip's, the plates of the
    /// names, those in front last, and the pads'.
    pub(super) fn stage_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale)) {
        let (Some(stage), Some(pattern)) = (self.stage_layout(size), self.pattern()) else { return };
        let players = self.players();
        layout.items.extend(stage.items(&players, &self.every_switch()));
        let plates = StageLayout::from_the_back(&players, self.editor_track()).into_iter().map(|t| {
            let rect = stage.plate(players[t], &pattern.tracks[t].name);
            Item::new(Some(Id::Jam(JamControl::Track(t))), rect, Kind::Drawn)
        });
        layout.items.extend(plates);
        layout.items.extend(self.stage_strip_items(&stage));
        self.jam_items(layout, size, stage.strip.live);
    }

    /// The buttons of the stage's strip.
    fn stage_strip_items(&self, stage: &StageLayout) -> [Item; 5] {
        let (strip, panels) = (&stage.strip, self.chrome.stage);
        let button = |id: Id, rect, label: &str, on: bool| {
            Item::new(Some(id), rect, Kind::Button { label: label.into(), on }).on_card()
        };
        // Lit as TRACK and NOTE in the header: a panel that is shown.
        let panel = |control, rect, label: &str, active: bool| {
            Item::new(Some(Id::Jam(control)), rect, Kind::Nav { label: label.into(), active }).on_card()
        };
        [
            panel(JamControl::Pads, strip.pads, "JAM", panels.has_pads),
            panel(JamControl::List, strip.list, "LIST", panels.is_list_shown()),
            button(Id::Command(Command::Binaural), strip.binaural, "BINAURAL", self.output_panel.is_binaural()),
            panel(JamControl::Pedals, strip.pedals, "PEDALS", false),
            button(Id::Jam(JamControl::Learn), strip.learn, "LEARN", panels.learn.is_some()),
        ]
    }

    /// Each track's mute and solo, as shown.
    pub(super) fn every_switch(&self) -> Vec<MuteSolo> {
        (0..self.pattern().map_or(0, |pattern| pattern.tracks.len())).map(|t| self.shown_switch(t)).collect()
    }

    /// The stage painted, under its controls.
    pub(super) fn draw_stage(&self, canvas: &mut Canvas, scale: Scale, levels: &[f32]) {
        let size = (canvas.width(), canvas.height(), scale);
        let (Some(layout), Some(pattern)) = (self.stage_layout(size), self.pattern()) else { return };
        let names: Vec<&str> = pattern.tracks.iter().map(|track| track.name.as_str()).collect();
        let tick = self.playback.tick();
        let is_heard = |trigger: Trigger| self.trigger_light(trigger) == TriggerLight::Heard;
        let view = StageView {
            names: &names,
            players: &self.players(),
            switches: &self.every_switch(),
            levels,
            focused: self.editor_track(),
            live_muted: self.followed.muted,
            performer: Performer::of_turn(tick.map_or(0, |tick| tick / (TURN_BEATS * u64::from(TICK)))),
            pose: tick.map(pose_at),
            confetti: tick.filter(|_| is_heard(Trigger::Fill) || is_heard(Trigger::Drop)),
            live: self.live_state(),
            images: &self.scaled_images,
        };
        stage_view::draw(canvas, &view, &layout);
    }

    /// What of the stage is at `(x, y)`.
    pub(super) fn stage_spot_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<StageSpot> {
        self.stage_layout(size)?.spot_at(&self.players(), self.editor_track(), (x, y))
    }

    /// Whether `(x, y)` is on a grip of the selected track.
    pub(super) fn is_on_stage_grip(&self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        matches!(self.stage_spot_at(size, x, y), Some(StageSpot::Player(_, Grip::Halo | Grip::Ghost)))
    }

    /// A press at `(x, y)`: a track is selected, heard and held (a drag
    /// places it, a second press mutes it), as is a grip of the selected one
    /// (a second press sets its send to 0); the musician plays or stops. While
    /// MIDI is lit, it is chosen instead. Whether it was on one.
    pub fn stage_press(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32)) -> bool {
        let spot = self.stage_spot_at(size, x, y);
        let control = match spot {
            Some(StageSpot::Player(t, Grip::Body) | StageSpot::Line(t)) => Some(Id::Jam(JamControl::Track(t))),
            Some(StageSpot::Musician) => Some(Id::Transport),
            _ => None,
        };
        if control.is_some_and(|id| self.learn_press(id)) {
            return true;
        }
        let (track, grip) = match spot {
            Some(StageSpot::Line(t)) => {
                self.pick_player(t);
                self.open_roll_on_second_press(t);
                return true;
            }
            Some(StageSpot::Musician) => {
                self.toggle_play();
                return true;
            }
            Some(StageSpot::Player(t, grip)) => (t, grip),
            None => return false,
        };
        if self.chrome.last_stage_press.is_double((track, grip), Instant::now()) {
            self.stage_double_press(track, grip);
            return true;
        }
        if grip == Grip::Body {
            self.pick_player(track);
        }
        let (Some(layout), Some(player)) = (self.stage_layout(size), self.standing(track)) else { return true };
        let (grip_x, grip_y) = layout.grip(player, grip);
        let offset = (grip_x - f64::from(x), grip_y - f64::from(y));
        let drag = StageDrag { track, grip, press: (x, y), offset, is_started: false, held_pan: Some(player.pan) };
        self.editor.start_gesture();
        self.chrome.grid_hold = Some(GridHold::Stage(drag));
        true
    }

    /// Track `t` selected, and heard, but over the pads: a set plays there.
    fn pick_player(&mut self, t: usize) {
        if self.is_jam_open() {
            self.select_track(t);
        } else {
            self.click(Spot::Name(t));
        }
    }

    /// A second press on `grip` of track `t`: it goes to sleep or wakes up, or its send closes.
    fn stage_double_press(&mut self, t: usize, grip: Grip) {
        let Some(player) = self.player(t) else { return };
        if grip == Grip::Body {
            return self.switch_track(t, Switch::Mute);
        }
        self.set_player(t, grip, Player { echo: 0.0, reverb: 0.0, ..player });
    }

    /// The pointer moved to `(x, y)` with `drag` held; whether to redraw.
    pub(super) fn stage_drag_move(&mut self, drag: StageDrag, size: (i32, i32, Scale), (x, y): (i32, i32)) -> bool {
        if !drag.is_started && !is_drag_start(drag.press, x, y) {
            return false;
        }
        let (Some(layout), Some(player)) = (self.stage_layout(size), self.standing(drag.track)) else { return false };
        // A drag is no first press of a double one.
        self.chrome.last_stage_press.forget();
        let to = (f64::from(x) + drag.offset.0, f64::from(y) + drag.offset.1);
        let mut moved = layout.moved(player, drag.grip, to);
        let held_pan = drag.held_pan.filter(|pan| (moved.pan - pan).abs() <= PAN_MAGNET);
        self.chrome.grid_hold = Some(GridHold::Stage(StageDrag { is_started: true, held_pan, ..drag }));
        moved.pan = held_pan.unwrap_or(if moved.pan.abs() <= PAN_MAGNET { 0.0 } else { moved.pan });
        moved.volume = self.volume_standing(drag.track, moved.volume);
        self.set_player(drag.track, drag.grip, moved)
    }

    /// The volume of track `t` for it to stand at `volume`, under the knob of a MIDI controller.
    fn volume_standing(&self, t: usize, volume: f64) -> f64 {
        let gain = self.live_gain(t);
        if gain > 0.0 { stage_view::rounded(volume / gain, 0.0) } else { self.player(t).map_or(volume, |p| p.volume) }
    }

    /// The settings `grip` of track `t` moves, set as in `player`: one step
    /// of history for a whole drag. Those a lane sets go as the mixer's do.
    /// Whether one of them changed.
    pub(super) fn set_player(&mut self, t: usize, grip: Grip, player: Player) -> bool {
        let Some(before) = self.player(t) else { return false };
        let is_moved = settings_of(before, grip) != settings_of(player, grip);
        if !is_moved {
            return false;
        }
        let (mut updates, mut taken_back) = (Vec::new(), None);
        for ((key, value), (_, old)) in settings_of(player, grip).into_iter().zip(settings_of(before, grip)) {
            if value == old {
                // Its own value, not its lane's: the same settings at each move, one step.
                updates.extend(self.track(t).and_then(|track| Some((key, track.field(key)?))));
                continue;
            }
            let target = AutomationTarget::from_track_key(key);
            let moved = target.map_or(MixerMove::Untouched, |target| self.automate_from_mixer(t, target, value));
            if !moved.is_handled() {
                updates.push((key, Value::Number(value)));
            }
            if moved == MixerMove::TakenBack {
                taken_back = target;
            }
        }
        let what = match grip {
            Grip::Body => "Place of",
            Grip::Halo => "Reverb on",
            Grip::Ghost => "Echo on",
        };
        let description = format!("{what} {}", self.track_name(t));
        self.update_track(t, &updates, &description, UndoStep::Joined);
        if let Some(target) = taken_back {
            self.say_taken_back(t, target);
        }
        true
    }

    /// The edited track moved by `(across, down)` steps of a key: to the
    /// right or to the front.
    pub fn stage_nudge(&mut self, (across, down): (f64, f64)) {
        let Some((t, player)) = self.editor_track().and_then(|t| Some((t, self.player(t)?))) else { return };
        let pan = stage_view::rounded(player.pan + across * KEY_STEP, -1.0);
        let volume = stage_view::rounded(player.volume + down * KEY_STEP, 0.0);
        self.set_player(t, Grip::Body, Player { pan, volume, ..player });
    }

    /// A right-click opens the menu of the track under it; whether there is one.
    pub fn stage_menu(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(StageSpot::Line(t) | StageSpot::Player(t, _)) = self.stage_spot_at(size, x, y) else { return false };
        self.select_track(t);
        self.track_menu(t, x, y);
        true
    }

    /// The wheel over the stage's list scrolls it when its tracks do not all fit; whether it was over it.
    pub fn stage_wheel(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32), lines: isize, mode: WheelMode) -> bool {
        let Some(layout) = self.stage_layout(size) else { return false };
        let Some(list) = layout.list() else { return false };
        let (tracks, total) = (list.tracks(), list.track_count());
        if lines == 0 || mode != WheelMode::Plain || tracks.len() == total || !list.contains(x, y) {
            return false;
        }
        self.chrome.row_window.scroll_to(tracks.start, tracks.len(), total);
        self.chrome.row_window.scroll_by(-lines, tracks.len(), total);
        true
    }

    /// The track under the mouse on the stage, for its tooltip.
    pub(super) fn stage_hover_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<Spot> {
        match self.stage_spot_at(size, x, y)? {
            StageSpot::Line(t) | StageSpot::Player(t, Grip::Body) => Some(Spot::Name(t)),
            StageSpot::Player(..) | StageSpot::Musician => None,
        }
    }

    /// The tooltip of track `t`, by its line or by its player, where the mouse is.
    pub(super) fn draw_stage_tooltip(&self, canvas: &mut Canvas, layout: &StageLayout, t: usize) {
        let (x, y) = self.chrome.widgets.pointer;
        let (Some(track), Some(player)) = (self.track(t), self.standing(t)) else { return };
        let row = layout.list().and_then(|list| list.row(t)).filter(|row| row.contains(x, y));
        let rect = row.unwrap_or_else(|| layout.player_box(player));
        let lines = editors::track_tooltip(track, &self.track_sound_label(t));
        self.draw_tip(canvas, &lines, rect, self.chrome.panel_size.2);
    }

    /// The pointer's shape over the stage: a player and its grips move, as does the surface.
    pub(super) fn stage_pointer_shape(&self, size: (i32, i32, Scale), x: i32, y: i32) -> PointerShape {
        match self.stage_spot_at(size, x, y) {
            Some(StageSpot::Player(..)) => PointerShape::Move,
            None if self.is_on_surface(size, x, y) => PointerShape::Move,
            _ => PointerShape::Arrow,
        }
    }

    /// What the mouse does on what is under it on the stage.
    pub(super) fn stage_hint_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<&'static str> {
        if self.is_on_surface(size, x, y) {
            return Some("SURFACE   drag across: the filter of the whole mix   up: its echo   let go: back to normal");
        }
        Some(match self.stage_spot_at(size, x, y)? {
            StageSpot::Line(_) => {
                "TRACK   click: edit it, hear it   double-click: piano roll   right-click: track menu"
            }
            StageSpot::Player(_, Grip::Body) => {
                "PLAYER   drag: pan and volume   click: edit it, hear it   double-click: mute   right-click: track menu"
            }
            StageSpot::Player(_, Grip::Halo) => "HALO   drag up or down: the reverb send   double-click: none",
            StageSpot::Player(_, Grip::Ghost) => "GHOSTS   drag along: the echo send   double-click: none",
            StageSpot::Musician => "THE BAND   click: play or stop",
        })
    }
}

#[cfg(test)]
#[path = "session_stage/tests.rs"]
mod tests;
