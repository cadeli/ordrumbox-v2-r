//! The track menu's two submenus that set a track's steps per beat and its
//! loop length from the grid, without going to the track editor's Loop tab.

use super::Session;
use super::session_panel::number;
use crate::menu_action::{GridAction, TrackAction};
use crate::panel::{Dropdown, Id};
use ordrumbox_core::track::MAX_STEPS_PER_BEAT;

/// The most loop lengths the loop submenu lists below the whole track.
const MAX_LOOP_CHOICES: i32 = 32;

/// What a grid of `steps_per_beat` steps per beat is called in music.
const fn grid_name(steps_per_beat: i32) -> &'static str {
    match steps_per_beat {
        1 => "(quarters)",
        2 => "(8ths)",
        3 => "(triplets)",
        4 => "(16ths)",
        6 => "(sextuplets)",
        8 => "(32nds)",
        _ => "",
    }
}

/// `label`, marked when it is the track's current setting.
fn marked(label: String, current: bool) -> String {
    if current { format!("{label} *") } else { label }
}

impl Session {
    /// The steps-per-beat choices of track `t`, beside its menu `menu`.
    pub(super) fn steps_per_beat_submenu(&mut self, t: usize, menu: Dropdown) {
        let Some(track) = self.track(t) else { return };
        let current = track.steps_per_beat;
        let lines = (1..=MAX_STEPS_PER_BEAT).map(|n| {
            let label = marked(format!("{n} {}", grid_name(n)).trim_end().to_owned(), n == current);
            (GridAction::Track(t, TrackAction::StepsPerBeat(n)), label)
        });
        let title = format!("Steps per beat - {}", track.name);
        let submenu = Dropdown::submenu(menu, self.chrome.panel_size, Id::GridMenu, title, lines);
        self.chrome.widgets.open_dropdown(submenu);
    }

    /// The loop-length choices of track `t`, beside its menu `menu`: the
    /// whole track, then each shorter length.
    pub(super) fn loop_length_submenu(&mut self, t: usize, menu: Dropdown) {
        let Some(track) = self.track(t) else { return };
        let full = track.beat_count * track.steps_per_beat;
        let current = track.loop_steps.map_or(full, |l| l.clamp(1, full));
        let whole = (full, marked(format!("Whole track ({full} steps)"), current == full));
        let shorter =
            (1..full).rev().take(MAX_LOOP_CHOICES as usize).map(|n| (n, marked(format!("{n} steps"), n == current)));
        let lines = std::iter::once(whole)
            .chain(shorter)
            .map(|(n, label)| (GridAction::Track(t, TrackAction::LoopLength(n)), label));
        let title = format!("Loop length - {}", track.name);
        let submenu = Dropdown::submenu(menu, self.chrome.panel_size, Id::GridMenu, title, lines);
        self.chrome.widgets.open_dropdown(submenu);
    }

    /// Track `t` set to `steps_per_beat` steps per beat, one undo step.
    pub(super) fn set_track_steps_per_beat(&mut self, t: usize, steps_per_beat: i32) {
        if self.editor.set_steps_per_beat(self.pattern_index, t, f64::from(steps_per_beat), false) {
            self.edited();
            self.clamp_cursor_to_grid();
        }
    }

    /// Track `t`'s loop set to `steps` steps, one undo step.
    pub(super) fn set_track_loop_length(&mut self, t: usize, steps: i32) {
        let desc = format!("Loop length on {}", self.track_name(t));
        self.update_track(t, &[("loopLength", number(f64::from(steps)))], &desc, false);
    }
}
