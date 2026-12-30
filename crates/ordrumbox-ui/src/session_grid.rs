//! The pattern grid's layout and what is under the mouse, its right-click
//! menus (a track's name or buttons open the track menu, a step the notes
//! menu; what cannot run, paste with nothing copied or delete on an empty
//! step, is left out) and what they run (a track duplicated, a random note
//! added). A track's name dragged up or down moves the track to another row.
//! The instrument menus that name a track are `session_instrument_menu.rs`.

use crate::scale::Scale;
use ordrumbox_core::num;

use super::session_chord_menu::{ADD_CHORD, plays_chords};
use super::session_chrome::GridHold;
use super::session_labels::beat_label;
use super::session_selection::Clipboard;
use super::session_zone::zone_label;
use super::{CopyScope, Session};
use crate::command::Command;
use crate::gesture::is_drag_start;
use crate::menu;
use crate::menu_action::{GridAction, StepAction, TrackAction};
use crate::panel::{Dropdown, Id, SUBMENU_MARK};
use crate::track_state::TrackState;
use crate::track_switches::TrackBox;
use crate::view;
use crate::view::Spot;
use ordrumbox_core::Switch;
use ordrumbox_logic::block::{StepAt, step_start_units};
use ordrumbox_logic::composition::{Chord, Voicing};
use std::time::Instant;

/// A press on a track's name that may become a drag. Nothing is edited before
/// the release, so the move is one undo step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TrackDrag {
    track: usize,
    press: (i32, i32),
    y: i32,
    /// The pointer has really moved: this is no longer a click.
    is_started: bool,
    /// What it was pressed on; another edit cancels the drag.
    revision: u64,
}

impl Session {
    /// The grid's layout, when the grid is shown.
    pub(super) fn grid_layout(&self, size: (i32, i32, Scale)) -> Option<view::Layout> {
        if !self.is_grid_shown() {
            return None;
        }
        let pattern = self.pattern()?;
        Some(self.grid_place().layout(&self.body(size), size.2, pattern, self.status.len()))
    }

    /// Where the grid is: its beats, its lane's height, its first track row.
    pub(super) fn grid_place(&self) -> view::GridPlace {
        view::GridPlace {
            beat_window: self.chrome.beat_window,
            lane_height: self.chrome.lane_height,
            first_row: self.chrome.row_window.first(),
        }
    }

    /// What of the grid is at `(x, y)`.
    pub fn grid_spot_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<Spot> {
        self.grid_layout(size)?.spot_at(self.pattern()?, x, y)
    }

    /// A right-click on the grid opens its menu; whether it was the grid's.
    pub fn grid_menu(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        match self.grid_spot_at(size, x, y) {
            Some(Spot::Mute(t) | Spot::Solo(t) | Spot::Auto(t) | Spot::Lock(t) | Spot::Name(t) | Spot::Row(t)) => {
                self.select_track(t);
                self.track_menu(t, x, y);
            }
            Some(Spot::Cell { track, beat, step }) => {
                let note = self.grid_note_under(size, (track, beat, step), x);
                self.select_cell(StepAt { track, beat, step }, note);
                self.step_menu(track, beat, step, x, y);
            }
            Some(Spot::AddTrack) => self.add_track_menu(x, y),
            None => return false,
        }
        true
    }

    /// A track: rename, copy, paste after it, move up or down, duplicate,
    /// delete, mute, solo, evolve, lock, randomize, clear; add a track.
    pub(super) fn track_menu(&mut self, t: usize, x: i32, y: i32) {
        let Some(track) = self.track(t) else { return };
        use Command as C;
        let title = track.name.clone();
        let (state, switches) = (TrackState::of(track), self.shown_switch(t));
        let is_on = |switch| match switch {
            TrackBox::Mute => switches.mute,
            TrackBox::Solo => switches.solo,
            TrackBox::Auto => state == TrackState::Auto,
            TrackBox::Lock => state == TrackState::Locked,
        };
        let count = self.pattern().map_or(0, |p| p.tracks.len());
        let mut items =
            vec![(TrackAction::Rename, "Rename track", None), (TrackAction::Copy, "Copy track", Some(C::CopyTrack))];
        if matches!(self.selection.clipboard, Some(Clipboard::Track(_))) {
            items.push((TrackAction::Paste, "Paste track", Some(C::PasteTrack)));
        }
        if t > 0 {
            items.push((TrackAction::MoveUp, "Move up", None));
        }
        if t + 1 < count {
            items.push((TrackAction::MoveDown, "Move down", None));
        }
        items.extend([
            (TrackAction::Duplicate, "Duplicate track", None),
            (TrackAction::Delete, "Delete track", Some(C::RemoveTrack)),
            (TrackAction::Switch(TrackBox::Mute), if is_on(TrackBox::Mute) { "Unmute" } else { "Mute" }, Some(C::Mute)),
            (
                TrackAction::Switch(TrackBox::Solo),
                if is_on(TrackBox::Solo) { "Solo off" } else { "Solo" },
                Some(C::Solo),
            ),
            (
                TrackAction::Switch(TrackBox::Auto),
                if is_on(TrackBox::Auto) { "Evolve off" } else { "Evolve" },
                Some(C::TrackAuto),
            ),
            (
                TrackAction::Switch(TrackBox::Lock),
                if is_on(TrackBox::Lock) { "Unlock" } else { "Lock" },
                Some(C::LockTrack),
            ),
            (TrackAction::StepsPerBeatMenu, "Steps per beat", None),
            (TrackAction::LoopMenu, "Loop length", None),
            (TrackAction::Randomize, "Random notes", Some(C::RandomTrack)),
            (TrackAction::Clear, "Clear notes", None),
            (TrackAction::AddTrack, "Add track", None),
        ]);
        let lines = items.into_iter().map(|(action, label, key)| (GridAction::Track(t, action), label, key));
        self.open_grid_menu(title, lines, (x, y));
    }

    /// A step: copy its notes and delete them, or add one when it has none;
    /// paste on it, add a random note or, but on a drum, a chord.
    /// Inside the zone drawn, copy, cut and delete take the whole zone.
    pub(super) fn step_menu(&mut self, t: usize, beat: i32, step: i32, x: i32, y: i32) {
        let Some(track) = self.track(t) else { return };
        use Command as C;
        let mut title = format!("{} @ {}.{}", track.name, beat + 1, step + 1);
        let has_notes = track.notes.iter().any(|n| n.is_at(beat, step));
        let units = step_start_units(beat, step, track.steps_per_beat());
        let zone = self.selection.zone.filter(|z| z.holds(t, units));
        let mut items = match zone {
            Some(zone) => {
                title = format!("Zone: {}", zone_label(&zone));
                vec![
                    (StepAction::CopyZone, "Copy zone", Some(C::CopyStep)),
                    (StepAction::CutZone, "Cut zone", Some(C::Cut)),
                    (StepAction::DeleteZone, "Delete zone", Some(C::ClearStep)),
                ]
            }
            None if has_notes => vec![(StepAction::CopyNotes, "Copy notes", Some(C::CopyStep))],
            None => vec![(StepAction::AddNote, "Add note", None)],
        };
        let pasteable = match &self.selection.clipboard {
            Some(Clipboard::Step(notes)) => !notes.is_empty(),
            Some(Clipboard::Block(_)) => true,
            Some(Clipboard::Track(_) | Clipboard::Roll(_)) | None => false,
        };
        if pasteable {
            items.push((StepAction::PasteNotes, "Paste notes", Some(C::Paste)));
        }
        if has_notes && zone.is_none() {
            items.push((StepAction::DeleteNotes, "Delete notes", Some(C::ClearStep)));
        }
        items.push((StepAction::RandomNote, "Add random note", None));
        if plays_chords(track) {
            items.push((StepAction::ChordMenu, ADD_CHORD, None));
        }
        let at = StepAt { track: t, beat, step };
        let lines = items.into_iter().map(|(action, label, key)| (GridAction::Step(at, action), label, key));
        self.open_grid_menu(title, lines, (x, y));
    }

    /// The notes of `chord` from the track's own pitch added on step `at`
    /// (one undo step), the first selected.
    fn grid_chord(&mut self, at: StepAt, chord: Chord) {
        if self.write_chord(at, &Voicing::of(chord, 0.0)) {
            self.audition(at.track, self.selection.selected.map(|(_, n)| n));
        }
    }

    /// A grid menu under `title` at `(x, y)`: its lines, each an action, a
    /// label and the command of the menus that does the same, whose key it shows.
    fn open_grid_menu(
        &mut self,
        title: String,
        lines: impl Iterator<Item = (GridAction, &'static str, Option<Command>)>,
        (x, y): (i32, i32),
    ) {
        let (lines, shortcuts): (Vec<_>, Vec<_>) = lines
            .map(|(action, label, command)| {
                let key = command.map(menu::shortcut).unwrap_or_default().into_owned();
                let mark = if action.opens_submenu() { SUBMENU_MARK } else { "" };
                ((action, format!("{label}{mark}")), key)
            })
            .unzip();
        let menu = Dropdown::menu(Id::GridMenu, x, y, title, lines).with_shortcuts(shortcuts);
        self.chrome.widgets.open_dropdown(menu);
    }

    /// An action of a grid menu: the cursor goes to its track or step, and
    /// the action runs as its key would there. A menu it opens opens beside `menu`.
    pub(super) fn grid_menu_pick(&mut self, action: GridAction, menu: Dropdown) {
        let cursor = action.cursor();
        let t = cursor.track;
        if self.track(t).is_none() {
            return;
        }
        // The zone's actions keep it, and the cursor where it was.
        if let (GridAction::Step(_, step_action), Some(zone)) = (action, self.selection.zone) {
            match step_action {
                StepAction::CopyZone => return self.copy_zone(&zone),
                StepAction::CutZone => return self.cut_zone(&zone),
                StepAction::DeleteZone => return self.delete_zone(&zone),
                _ => {}
            }
        }
        // The menu's step or track, not a zone drawn before.
        self.selection.drop_grid_zone();
        match action {
            GridAction::Track(_, _) => self.select_track(t),
            GridAction::Step(at, _) => self.select_cell(at, None),
        }
        match action {
            GridAction::Track(_, track_action) => self.track_menu_pick(t, track_action, menu),
            GridAction::Step(_, StepAction::CopyNotes) => self.copy(CopyScope::Step),
            GridAction::Step(_, StepAction::PasteNotes) => self.paste(CopyScope::Step),
            GridAction::Step(_, StepAction::DeleteNotes) => self.delete_step(),
            GridAction::Step(_, StepAction::AddNote) => self.grid_add_note(cursor),
            GridAction::Step(_, StepAction::RandomNote) => self.add_random_note(t, cursor.beat, cursor.step),
            GridAction::Step(at, StepAction::ChordMenu) => {
                self.chord_submenu(menu, |chord| GridAction::Step(at, StepAction::AddChord(chord)));
            }
            GridAction::Step(_, StepAction::AddChord(chord)) => self.grid_chord(cursor, chord),
            GridAction::Step(_, StepAction::CopyZone | StepAction::CutZone | StepAction::DeleteZone) => {}
        }
    }

    /// An action of track `t`'s menu, the cursor on it.
    fn track_menu_pick(&mut self, t: usize, action: TrackAction, menu: Dropdown) {
        match action {
            TrackAction::Rename => self.track_name_submenu(Some(t), menu),
            TrackAction::Copy => self.copy(CopyScope::Track),
            TrackAction::Paste => self.paste(CopyScope::Track),
            TrackAction::MoveUp => self.move_track(t, t.saturating_sub(1)),
            TrackAction::MoveDown => self.move_track(t, t + 1),
            TrackAction::Duplicate => self.duplicate_track(t),
            TrackAction::Delete => self.remove_track(),
            TrackAction::Randomize => self.randomize_track(),
            TrackAction::Clear => self.clear_track(t),
            TrackAction::Switch(TrackBox::Mute) => self.switch_track(t, Switch::Mute),
            TrackAction::Switch(TrackBox::Solo) => self.switch_track(t, Switch::Solo),
            TrackAction::Switch(TrackBox::Auto) => self.toggle_track_state(Some(t), TrackState::Auto),
            TrackAction::Switch(TrackBox::Lock) => self.toggle_track_state(Some(t), TrackState::Locked),
            TrackAction::AddTrack => self.track_name_submenu(None, menu),
            TrackAction::StepsPerBeatMenu => self.steps_per_beat_submenu(t, menu),
            TrackAction::LoopMenu => self.loop_length_submenu(t, menu),
            TrackAction::StepsPerBeat(n) => self.set_track_steps_per_beat(t, n),
            TrackAction::LoopSteps(n) => self.set_track_loop_steps(t, n),
        }
    }

    /// Move track `from` to row `to`; the cursor and the selection follow
    /// the tracks they were on.
    pub(super) fn move_track(&mut self, from: usize, to: usize) {
        if !self.editor.move_track(self.pattern_index, from, to) {
            return;
        }
        let Some(to) = self.pattern().map(|p| to.min(p.tracks.len() - 1)) else { return };
        self.selection.follow_tracks(|t| num::moved_index(t, from, to));
        self.chrome.hover = None;
        self.edited();
    }

    // ─── Dragging a track ────────────────────────────────────────────────────

    /// A press on the name of track `t` (already clicked: the cursor is on
    /// it): on the second press soon enough, the piano roll opens on the
    /// track; else the press may become a drag.
    pub fn press_track_name(&mut self, t: usize, x: i32, y: i32) {
        if !self.open_roll_on_second_press(t) {
            self.press_track_drag(t, x, y);
        }
    }

    /// The name of track `t` pressed, in any view: the second press soon
    /// enough opens the piano roll on the track. Whether it was that one.
    pub(super) fn open_roll_on_second_press(&mut self, t: usize) -> bool {
        let is_second = self.chrome.last_name_press.is_double(t, Instant::now());
        if is_second && !self.piano_roll_open() {
            self.toggle_piano_roll();
        }
        is_second
    }

    /// A press on the name of track `t`.
    fn press_track_drag(&mut self, t: usize, x: i32, y: i32) {
        let drag = TrackDrag { track: t, press: (x, y), y, is_started: false, revision: self.editor.revision() };
        self.chrome.grid_hold = Some(GridHold::Track(drag));
    }

    /// The drag under way, unless the pattern may have changed under it.
    fn live_track_drag(&self) -> Option<TrackDrag> {
        match self.chrome.grid_hold {
            Some(GridHold::Track(d)) if d.is_started && d.revision == self.editor.revision() => Some(d),
            _ => None,
        }
    }

    /// The track dragged and the row it would take.
    pub(super) fn track_drop(&self, size: (i32, i32, Scale)) -> Option<(usize, usize)> {
        let drag = self.live_track_drag()?;
        Some((drag.track, self.grid_layout(size)?.drop_row(drag.y)))
    }

    /// The mouse moved with a name pressed; whether to redraw.
    pub(super) fn track_drag_move(&mut self, x: i32, y: i32) -> bool {
        let Some(GridHold::Track(drag)) = &mut self.chrome.grid_hold else { return false };
        drag.y = y;
        drag.is_started |= is_drag_start(drag.press, x, y);
        drag.is_started
    }

    /// The press released: a drag moves its track; whether it was one.
    pub fn track_release(&mut self, size: (i32, i32, Scale)) -> bool {
        let drop = self.track_drop(size);
        // Whatever else the grid holds is `mouse_up`'s to end.
        if matches!(self.chrome.grid_hold, Some(GridHold::Track(_))) {
            self.chrome.grid_hold = None;
        }
        let Some((from, to)) = drop else { return false };
        self.move_track(from, to);
        true
    }

    /// A copy of track `t` right after it.
    fn duplicate_track(&mut self, t: usize) {
        let p = self.pattern_index;
        let Some(source) = self.track(t).cloned() else { return };
        match self.editor.paste_track(p, Some(t + 1), &source) {
            Ok(copy) => {
                self.selection.put_cursor(StepAt { track: copy, beat: 0, step: 0 });
                self.edited();
                let name = self.track_name(copy);
                self.message = format!("duplicated track as \"{name}\"");
            }
            Err(e) => self.message = e,
        }
    }

    /// A note at a random pitch within the track's pitch range (whole
    /// semitones; at 0 the track's own pitch), selected.
    fn add_random_note(&mut self, t: usize, beat: i32, step: i32) {
        let Some(track) = self.track(t) else { return };
        let (name, range) = (track.name.clone(), track.pitch_range);
        let pitch = self.generators.rng.whole_within(range);
        let Some(n) = self.editor.add_note(self.pattern_index, t, beat, step, pitch) else { return };
        self.selection.selected = Some((t, n));
        self.edited();
        self.audition(t, Some(n));
        self.message = format!("added note (pitch {}) on {name} at {}", num::text(pitch), beat_label(beat, step));
    }
}

#[cfg(test)]
#[path = "session_grid/tests.rs"]
mod tests;
