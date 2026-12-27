//! The menu bar: every command of the app, always at the top of the window,
//! with its shortcut, greyed out when it cannot run, ticked when it is on.
//!
//! Drawn by the app itself (no native menus: the app has no GUI toolkit).
//! Mouse: a click opens a menu, moving over the titles switches menus, a
//! click runs a command. Keyboard: F10 or Alt opens the first menu, arrows
//! move, Enter runs, Escape closes.

use std::borrow::Cow;

use ordrumbox_core::num::step_index;

use crate::command::Command;
use crate::edge::Edge;

/// One line of a menu.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Command {
        label: String,
        shortcut: Cow<'static, str>,
        command: Command,
        enabled: bool,
        /// `Some` for an on/off command.
        checked: Option<bool>,
    },
    Separator,
}

impl Item {
    /// The command it runs, if it is an enabled command.
    #[must_use]
    pub fn runnable(&self) -> Option<Command> {
        match self {
            Self::Command { command, enabled: true, .. } => Some(*command),
            _ => None,
        }
    }

    /// What the item is called, `None` for a separator.
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Command { label, .. } => Some(label),
            Self::Separator => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub title: &'static str,
    pub items: Vec<Item>,
}

/// The switches of the track the menus act on, as their check marks show them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FocusTrack {
    pub auto_mode: bool,
    pub mute: bool,
    pub solo: bool,
    /// Locked: nothing changes its notes or its sound.
    pub is_locked: bool,
}

/// What Ctrl+C copied, as the Edit menu sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    /// Notes: of a step, a zone or the piano roll.
    Notes,
    Track,
}

/// What the menus depend on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuState {
    pub can_save: bool,
    pub can_render: bool,
    pub has_pattern: bool,
    pub undo: Option<String>,
    pub redo: Option<String>,
    pub has_cursor: bool,
    /// The clips of the song shown, those selected, and whether some are
    /// copied: what the Edit menu acts on in the song panel.
    pub clip_count: usize,
    pub selected_clip_count: usize,
    pub has_clip_clipboard: bool,
    /// The track the cursor or selection is on.
    pub focus_track: Option<FocusTrack>,
    /// The track Mute, Solo and Hear act on: the focused one, else the one the view shows as edited.
    pub switched_track: Option<FocusTrack>,
    pub can_remove_track: bool,
    /// The pattern shown is not the last of the library, which stays.
    pub can_remove_pattern: bool,
    /// What Ctrl+C copied, if anything.
    pub copied: Option<Copied>,
    /// A zone drawn over the grid (Shift+drag).
    pub has_zone: bool,
    pub has_selection: bool,
    pub is_playing: bool,
    /// A pattern plays (not a song): Perform's triggers can be armed.
    pub is_pattern_playing: bool,
    /// The pattern plays in Perform mode by itself.
    pub is_perform_auto: bool,
    pub is_metronome_on: bool,
    pub is_binaural: bool,
    /// The song's loop plays.
    pub is_loop_on: bool,
    /// The mixer writes the song's automation while it plays.
    pub is_recording_automation: bool,
    /// Some automation lanes were taken back by a control.
    pub has_overridden: bool,
    pub is_recording: bool,
    pub keeps_record_timing: bool,
    pub is_fullscreen: bool,
    pub has_songs: bool,
    /// EVOLVE lit: the pattern's unlocked tracks play in auto mode.
    pub is_auto_all: bool,
    pub kit_count: usize,
    pub is_kit_editor_open: bool,
    pub is_track_editor_shown: bool,
    pub is_note_editor_shown: bool,
    /// The view shown edits notes: the note editor has its place under it.
    pub edits_notes: bool,
    pub is_grid_shown: bool,
    /// Messages pop up as toasts (View > Toasts).
    pub shows_toasts: bool,
    pub is_song_view_open: bool,
    pub is_piano_roll_open: bool,
    pub is_synth_open: bool,
    pub is_mixer_open: bool,
    pub is_orbit_open: bool,
    pub is_stage_open: bool,
    pub is_jam_open: bool,
    /// A folder to save projects in (Save project).
    pub can_save_project: bool,
    /// Project files saved (Open project).
    pub has_saved_projects: bool,
    /// The kit editor has a sample selected.
    pub has_kit_sample: bool,
    /// An update check under way.
    pub is_checking_updates: bool,
    /// The version of a newer release found.
    pub newer_release: Option<String>,
    /// The assets' starter library can be loaded (Load the starter library).
    pub has_starter: bool,
    /// Demo styles to browse (Demos).
    pub has_demos: bool,
    /// A user data folder to back up, restore, change or open.
    pub has_user_folder: bool,
}

// ─── Open menu ───────────────────────────────────────────────────────────────

/// Which menu is open, and which of its items is highlighted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Open {
    pub menu: usize,
    pub item: Option<usize>,
}

impl Open {
    /// Menu `menu`, nothing highlighted (opened by the mouse).
    #[must_use]
    pub const fn new(menu: usize) -> Self {
        Self { menu, item: None }
    }

    /// Menu `menu`, its first runnable item highlighted (opened by the keyboard).
    #[must_use]
    pub fn with_first_item(menus: &[Menu], menu: usize) -> Self {
        Self { menu, item: first_runnable(&menus[menu]) }
    }

    /// The menu `delta` to the right (wrapping).
    #[must_use]
    pub fn switch(self, menus: &[Menu], delta: isize) -> Self {
        let menu = step_index(self.menu, delta, menus.len());
        Self::with_first_item(menus, menu)
    }

    /// The runnable item `delta` down (wrapping).
    #[must_use]
    pub fn step(self, menus: &[Menu], delta: isize) -> Self {
        let items = &menus[self.menu].items;
        let n = items.len();
        // Nothing highlighted: down starts at the first item, up at the last.
        let start = self.item.unwrap_or(if delta > 0 { n.saturating_sub(1) } else { 0 });
        let mut tried = (0..n).scan(start, |i, _| {
            *i = step_index(*i, delta, n);
            Some(*i)
        });
        tried.find(|&i| items[i].runnable().is_some()).map_or(self, |i| Self { item: Some(i), ..self })
    }

    /// The first (Home) or the last (End) runnable item.
    #[must_use]
    pub fn step_to(self, menus: &[Menu], edge: Edge) -> Self {
        let runnable = |item: &Item| item.runnable().is_some();
        let items = menus[self.menu].items.iter();
        let found = match edge {
            Edge::Start => items.clone().position(runnable),
            Edge::End => items.clone().rposition(runnable),
        };
        found.map_or(self, |i| Self { item: Some(i), ..self })
    }

    /// The first runnable item whose label starts with `letter`, in any case,
    /// after the highlighted one (wrapping: a repeat goes on to the next).
    #[must_use]
    pub fn jump(self, menus: &[Menu], letter: char) -> Self {
        let items = &menus[self.menu].items;
        let n = items.len();
        let start = self.item.map_or(0, |i| (i + 1) % n);
        let starts_with_letter =
            |label: &str| label.chars().next().is_some_and(|c| c.to_lowercase().eq(letter.to_lowercase()));
        for skip in 0..n {
            let i = (start + skip) % n;
            let item = &items[i];
            if item.runnable().is_some() && item.label().is_some_and(starts_with_letter) {
                return Self { item: Some(i), ..self };
            }
        }
        self
    }

    /// The highlighted command, if it can run.
    #[must_use]
    pub fn command(self, menus: &[Menu]) -> Option<Command> {
        menus.get(self.menu)?.items.get(self.item?)?.runnable()
    }
}

fn first_runnable(menu: &Menu) -> Option<usize> {
    menu.items.iter().position(|i| i.runnable().is_some())
}

#[path = "menu/build.rs"]
mod build;
#[path = "menu/draw.rs"]
mod draw;
#[path = "menu/search.rs"]
pub mod search;
#[path = "menu/shortcut.rs"]
mod shortcut;
pub use build::menus;
pub use draw::{LibraryState, Spot, bar_height, draw, draw_library, spot_at};
pub use shortcut::{STUTTER_F, TRIGGER_F, command_label, shortcut, shown, shown_shortcuts, stutter_written, written};

#[cfg(test)]
#[path = "menu/tests.rs"]
mod tests;
