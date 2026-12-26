//! The session's side of the stage (Ctrl+9): the tracks placed by their pan
//! and their volume, their reverb and echo sends pulled from their halo and
//! their ghosts. It sets what the mixer sets, the song's lanes included.

use super::session_automation_live::MixerMove;
use super::session_chrome::GridHold;
use super::session_panel::PanelLayout;
use super::session_types::{MainEditor, Workspace};
use super::{Session, session_types::WheelMode};
use crate::canvas::Canvas;
use crate::gesture::is_drag_start;
use crate::mixer::TrackKnob;
use crate::panel::Rect;
use crate::scale::Scale;
use crate::stage_view::{self, Grip, Player, SENDS, StageLayout, StageSpot, StageView};
use crate::ui_input::PointerShape;
use crate::view::{self, MuteSolo, Spot};
use crate::{editors, frame};
use ordrumbox_core::json::Value;
use ordrumbox_core::{AutomationTarget, Switch};
use ordrumbox_logic::UndoStep;
use std::time::Instant;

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

    /// The stage in the main editor's region of a window of `size`, when it is shown.
    pub(super) fn stage_layout(&self, size: (i32, i32, Scale)) -> Option<StageLayout> {
        let pattern = self.pattern().filter(|_| self.is_stage_open())?;
        let (scale, body) = (size.2, self.body(size));
        let (left, top) = (frame::margin(scale), frame::body_top(scale));
        let area = Rect::new(left, top, (body.main_w - 2 * left).max(1), (body.main_bottom - top).max(1));
        Some(StageLayout::new(area, (pattern.tracks.len(), self.chrome.row_window.first()), scale))
    }

    /// Track `t` on the stage, as the song's lanes set it while it plays.
    pub(super) fn player(&self, t: usize) -> Option<Player> {
        let track = self.track(t)?;
        let shown = |key: &str| TrackKnob::of(key).map_or(0.0, |knob| self.shown_track_knob(t, track, knob));
        let volume = self.automated_now(t, AutomationTarget::Volume).unwrap_or(track.volume);
        let [echo, reverb] = SENDS.map(shown);
        Some(Player { pan: shown("pan"), volume, echo, reverb })
    }

    /// Every track of the pattern on the stage.
    pub(super) fn players(&self) -> Vec<Player> {
        (0..self.pattern().map_or(0, |pattern| pattern.tracks.len())).filter_map(|t| self.player(t)).collect()
    }

    /// The controls of the stage's list.
    pub(super) fn stage_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale)) {
        let Some(stage) = self.stage_layout(size) else { return };
        layout.items.extend(stage.items(&self.players(), &self.every_switch(), self.output_panel.is_binaural()));
        layout.items.push(self.stage_switch(stage.switch()).on_card());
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
        let view = StageView {
            names: &names,
            players: &self.players(),
            switches: &self.every_switch(),
            levels,
            focused: self.editor_track(),
            dj_pose: self.dj_pose(),
            images: &self.scaled_images,
        };
        stage_view::draw(canvas, &view, &layout);
    }

    /// What of the stage is at `(x, y)`.
    pub(super) fn stage_spot_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<StageSpot> {
        self.stage_layout(size)?.spot_at(&self.players(), self.editor_track(), (x, y))
    }

    /// A press at `(x, y)`: a track is selected, heard and held (a drag
    /// places it, a second press mutes it), as is a grip of the selected one
    /// (a second press sets its send to 0); the DJ plays or stops. Whether it
    /// was on one.
    pub fn stage_press(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32)) -> bool {
        let (track, grip) = match self.stage_spot_at(size, x, y) {
            Some(StageSpot::Line(t)) => {
                self.click(Spot::Name(t));
                return true;
            }
            Some(StageSpot::Dj) => {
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
            self.click(Spot::Name(track));
        }
        let (Some(layout), Some(player)) = (self.stage_layout(size), self.player(track)) else { return true };
        let (grip_x, grip_y) = layout.grip(player, grip);
        let offset = (grip_x - f64::from(x), grip_y - f64::from(y));
        let drag = StageDrag { track, grip, press: (x, y), offset, is_started: false };
        self.editor.start_gesture();
        self.chrome.grid_hold = Some(GridHold::Stage(drag));
        true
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
        let (Some(layout), Some(player)) = (self.stage_layout(size), self.player(drag.track)) else { return false };
        // A drag is no first press of a double one.
        self.chrome.last_stage_press.forget();
        self.chrome.grid_hold = Some(GridHold::Stage(StageDrag { is_started: true, ..drag }));
        let to = (f64::from(x) + drag.offset.0, f64::from(y) + drag.offset.1);
        self.set_player(drag.track, drag.grip, layout.moved(player, drag.grip, to))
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
        let list = layout.list();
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
            StageSpot::Player(..) | StageSpot::Dj => None,
        }
    }

    /// The tooltip of track `t`, by its line or by its player, where the mouse is.
    pub(super) fn draw_stage_tooltip(&self, canvas: &mut Canvas, layout: &StageLayout, t: usize) {
        let (x, y) = self.chrome.widgets.pointer;
        let (Some(track), Some(player)) = (self.track(t), self.player(t)) else { return };
        let row = layout.list().row(t).filter(|row| row.contains(x, y));
        let rect = row.unwrap_or_else(|| layout.player_box(player));
        let lines = editors::track_tooltip(track, &self.track_sound_label(t));
        view::draw_tooltip_lines(canvas, &lines, rect, self.chrome.panel_size.2);
    }

    /// The pointer's shape over the stage: a player and its grips move.
    pub(super) fn stage_pointer_shape(&self, size: (i32, i32, Scale), x: i32, y: i32) -> PointerShape {
        match self.stage_spot_at(size, x, y) {
            Some(StageSpot::Player(..)) => PointerShape::Move,
            _ => PointerShape::Arrow,
        }
    }

    /// What the mouse does on what is under it on the stage.
    pub(super) fn stage_hint_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<&'static str> {
        Some(match self.stage_spot_at(size, x, y)? {
            StageSpot::Line(_) => "TRACK   click: edit it, hear it   right-click: track menu",
            StageSpot::Player(_, Grip::Body) => {
                "PLAYER   drag: pan and volume   click: edit it, hear it   double-click: mute   right-click: track menu"
            }
            StageSpot::Player(_, Grip::Halo) => "HALO   drag up or down: the reverb send   double-click: none",
            StageSpot::Player(_, Grip::Ghost) => "GHOSTS   drag along: the echo send   double-click: none",
            StageSpot::Dj => "THE DJ   click: play or stop",
        })
    }
}

#[cfg(test)]
#[path = "session_stage/tests.rs"]
mod tests;
