//! The characters of JAM held by the mouse: dragged up or down, a character
//! sets its track's volume, as high as it stands; let go where it was
//! pressed, it is muted, or heard again.

use ordrumbox_core::Switch;

use super::Session;
use super::session_chrome::GridHold;
use crate::gesture::is_drag_start;
use crate::scale::Scale;
use crate::stage_view::{self, Grip, Player};

/// A character pressed.
#[derive(Debug, Clone, Copy)]
pub(super) struct CharacterHold {
    track: usize,
    press: (i32, i32),
    /// Its volume when it was pressed.
    volume: f64,
    /// The pointer left the press: no click.
    is_started: bool,
}

impl Session {
    /// How high each character of JAM stands, from 0 to 1: its track's
    /// volume, as a knob of a MIDI controller lowers it.
    pub(super) fn character_heights(&self) -> Vec<f64> {
        let gains = &self.controls.mix().tracks;
        let gain = |t: usize| gains.get(t).map_or(1.0, |track| f64::from(track.gain));
        self.players().iter().enumerate().map(|(t, player)| player.volume * gain(t)).collect()
    }

    /// The character of track `t` pressed at `press`.
    pub(super) fn hold_character(&mut self, t: usize, press: (i32, i32)) {
        let Some(player) = self.player(t) else { return };
        self.editor.start_gesture();
        let hold = CharacterHold { track: t, press, volume: player.volume, is_started: false };
        self.chrome.grid_hold = Some(GridHold::Character(hold));
    }

    /// The pointer moved to `(x, y)` with a character held; whether to redraw.
    pub(super) fn character_move(&mut self, hold: CharacterHold, size: (i32, i32, Scale), (x, y): (i32, i32)) -> bool {
        if !hold.is_started && !is_drag_start(hold.press, x, y) {
            return false;
        }
        let (Some(layout), Some(player)) = (self.jam_layout(size), self.player(hold.track)) else { return false };
        self.chrome.grid_hold = Some(GridHold::Character(CharacterHold { is_started: true, ..hold }));
        let up = f64::from(hold.press.1 - y) / f64::from(layout.climb);
        let volume = stage_view::rounded(hold.volume + up, 0.0);
        let is_moved = self.set_player(hold.track, Grip::Body, Player { volume, ..player });
        if is_moved {
            self.say(format!("{}: volume {:.0} %", self.track_name(hold.track), volume * 100.0));
        }
        is_moved
    }

    /// The character let go: a click mutes its track, or lets it be heard.
    pub(super) fn character_release(&mut self, hold: CharacterHold) {
        if !hold.is_started {
            self.switch_track(hold.track, Switch::Mute);
        }
    }
}
