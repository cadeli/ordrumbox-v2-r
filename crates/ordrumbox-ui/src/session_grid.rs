//! The pattern grid's right-click menus: a
//! track's name or buttons open the track menu, a step the notes menu. What
//! cannot run (paste with nothing copied, delete on an empty step) is left out.
//! A track's name dragged up or down moves the track to another row.

use crate::scale::Scale;
use ordrumbox_core::instruments::catalog;
use ordrumbox_core::num;

use crate::panel::SUBMENU_MARK;

use super::Session;
use super::session_chrome::GridHold;
use super::session_labels::{beat_label, notes_label};
use super::session_panel::DOUBLE_CLICK;
use super::session_selection::Clipboard;
use super::session_song::DRAG_START_PX;
use super::session_types::Workspace;
use super::session_zone::zone_label;
use crate::menu_action::{GridAction, InstrumentAction, StepAction, TrackAction};
use crate::panel::{Dropdown, Id};
use crate::view::Spot;
use crate::{menu, view};
use ordrumbox_logic::block::{StepAt, step_start_units};
use ordrumbox_logic::composition::Chord;
use std::time::Instant;

/// A press on a track's name that may become a drag. Nothing is edited before
/// the release, so the move is one undo step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TrackDrag {
    track: usize,
    press: (i32, i32),
    y: i32,
    /// The pointer has really moved: this is no longer a click.
    started: bool,
    /// What it was pressed on; another edit cancels the drag.
    revision: u64,
}

/// The lines of an instrument menu that open a category's instruments
/// ([`Session::category_submenu`]): actions and labels.
pub(super) fn category_lines() -> Vec<(InstrumentAction, String)> {
    category_lines_where(|_| true)
}

/// The lines of an instrument menu whose categories hold an instrument that
/// `keep` keeps; the others are left out.
pub(super) fn category_lines_where(keep: impl Fn(&str) -> bool) -> Vec<(InstrumentAction, String)> {
    catalog()
        .categories
        .iter()
        .enumerate()
        .filter(|(_, (_, ids))| ids.iter().any(|id| keep(id)))
        .map(|(i, (category, _))| (InstrumentAction::Category(i), format!("{category}{SUBMENU_MARK}")))
        .collect()
}

/// Every instrument that `keep` keeps, one line each, whatever its category:
/// what a filter typed in the instrument menus searches.
pub(super) fn instrument_lines_where(keep: impl Fn(&str) -> bool) -> Vec<(InstrumentAction, String)> {
    let ids = catalog().categories.iter().flat_map(|(_, ids)| ids.iter());
    ids.filter(|id| keep(id)).map(|id| (InstrumentAction::Instrument(id.clone()), id.clone())).collect()
}

/// The grid menu's line that adds `chord`.
const fn chord_label(chord: Chord) -> &'static str {
    match chord {
        Chord::Minor => "Add minor chord",
        Chord::Major => "Add major chord",
        Chord::Diminished => "Add diminished chord",
        Chord::Major7 => "Add major7 chord",
        Chord::Minor7 => "Add minor7 chord",
        Chord::Sus4 => "Add sus4 chord",
        Chord::Seventh => "Add seventh chord",
    }
}

impl Session {
    /// The grid's layout, when the grid is shown.
    pub(super) fn grid_layout(&self, size: (i32, i32, Scale)) -> Option<view::Layout> {
        if self.workspace != Workspace::Grid || self.kit_editor.is_open() {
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
            Some(Spot::Mute(t) | Spot::Solo(t) | Spot::Auto(t) | Spot::Lock(t) | Spot::Name(t)) => {
                self.track_menu(t, x, y);
            }
            Some(Spot::Cell { track, beat, step }) => self.step_menu(track, beat, step, x, y),
            Some(Spot::AddTrack) => self.add_track_menu(x, y),
            None => return false,
        }
        true
    }

    // ─── Naming a track ──────────────────────────────────────────────────────

    /// The "add track" menus at `(x, y)`: first the instrument categories.
    pub(super) fn add_track_menu(&mut self, x: i32, y: i32) {
        self.track_name_menu(None, |id, title, lines| Dropdown::menu(id, x, y, title, lines));
    }

    /// The "add track" menus under the button that adds a track (a click on
    /// it, Pattern > Add track), or under the menu bar when the grid is not shown.
    pub(super) fn add_track_menu_at_button(&mut self) {
        let size = self.chrome.panel_size;
        let scale = size.2;
        let (x, y) = self.grid_layout(size).map_or((8 * scale, menu::bar_height(scale) + 2 * scale), |layout| {
            let button = layout.add_track_rect();
            (button.x, button.y + button.h)
        });
        self.add_track_menu(x, y);
    }

    /// The instrument categories that name a new track (`target` `None`) or
    /// rename track `t` (`Some(t)`, with a line to type any name), as `open`
    /// makes the menu of them.
    fn track_name_menu(
        &mut self,
        target: Option<usize>,
        open: impl FnOnce(Id, String, Vec<(InstrumentAction, String)>) -> Dropdown,
    ) {
        if self.pattern().is_none() {
            return;
        }
        if target.is_none()
            && let Err(e) = self.editor.room_for_tracks(self.pattern_index, 1)
        {
            self.message = e;
            return;
        }
        let mut lines = category_lines();
        let title = match target {
            Some(t) => {
                let Some(track) = self.track(t) else { return };
                lines.push((InstrumentAction::FreeName, "Free name...".to_owned()));
                format!("Rename {}", track.name)
            }
            None => "Add track".to_owned(),
        };
        let menu = open(Id::TrackNameMenu(target), title, lines).with_search(instrument_lines_where(|_| true), None);
        self.chrome.widgets.open_dropdown(menu);
    }

    /// A line of the instrument menus, picked in `menu`: a category opens the
    /// list of its instruments beside it, an instrument names the track,
    /// "Free name" asks for the name.
    pub(super) fn track_name_menu_pick(&mut self, target: Option<usize>, action: InstrumentAction, menu: Dropdown) {
        match (action, target) {
            (InstrumentAction::Category(index), _) => {
                self.category_submenu(Id::TrackNameMenu(target), index, menu, |_| true);
            }
            (InstrumentAction::Instrument(name), None) => self.add_track_named(&name),
            (InstrumentAction::Instrument(name), Some(t)) => self.commit_text(Id::TrackName(t), &name),
            (InstrumentAction::FreeName, Some(t)) => self.text_entry(Id::TrackName(t)),
            (InstrumentAction::FreeName, None) => {}
        }
    }

    /// The list of the instruments of category `index` that `keep` keeps,
    /// beside the instrument menu `menu` (of id `id`).
    pub(super) fn category_submenu(&mut self, id: Id, index: usize, menu: Dropdown, keep: impl Fn(&str) -> bool) {
        let Some((category, ids)) = catalog().categories.get(index) else { return };
        let lines = ids.iter().filter(|id| keep(id)).map(|id| (InstrumentAction::Instrument(id.clone()), id.clone()));
        let submenu = Dropdown::submenu(menu, self.chrome.panel_size, id, (*category).to_owned(), lines);
        self.chrome.widgets.open_dropdown(submenu);
    }

    /// A track: rename, copy, paste after it, move up or down, duplicate,
    /// delete, randomize, clear; add a track.
    fn track_menu(&mut self, t: usize, x: i32, y: i32) {
        let Some(track) = self.track(t) else { return };
        let title = track.name.clone();
        let count = self.pattern().map_or(0, |p| p.tracks.len());
        let mut items =
            vec![(TrackAction::Rename, "Rename track >", ""), (TrackAction::Copy, "Copy track", "Ctrl+Shift+C")];
        if matches!(self.selection.clipboard, Some(Clipboard::Track(_))) {
            items.push((TrackAction::Paste, "Paste track", "Ctrl+Shift+V"));
        }
        if t > 0 {
            items.push((TrackAction::MoveUp, "Move up", ""));
        }
        if t + 1 < count {
            items.push((TrackAction::MoveDown, "Move down", ""));
        }
        items.extend([
            (TrackAction::Duplicate, "Duplicate track", ""),
            (TrackAction::Delete, "Delete track", "Ctrl+Backspace"),
            (TrackAction::StepsPerBeatMenu, "Steps per beat >", ""),
            (TrackAction::LoopMenu, "Loop length >", ""),
            (TrackAction::Randomize, "Randomize", "Shift+X"),
            (TrackAction::Clear, "Clear notes", ""),
            (TrackAction::AddTrack, "Add track >", ""),
        ]);
        let lines = items.into_iter().map(|(action, label, key)| (GridAction::Track(t, action), label, key));
        self.open_grid_menu(title, lines, (x, y));
    }

    /// A step: copy its notes, paste on it, delete them, add a random note.
    /// Inside the zone drawn, copy, cut and delete take the whole zone.
    fn step_menu(&mut self, t: usize, beat: i32, step: i32, x: i32, y: i32) {
        let Some(track) = self.track(t) else { return };
        let mut title = format!("{} @ {}.{}", track.name, beat + 1, step + 1);
        let has_notes = track.notes.iter().any(|n| n.beat == beat && n.step == step);
        let units = step_start_units(beat, step, track.steps_per_beat);
        let zone = self.selection.zone.filter(|z| z.holds(t, units));
        let mut items = match zone {
            Some(zone) => {
                title = format!("Zone — {}", zone_label(&zone));
                vec![
                    (StepAction::CopyZone, "Copy zone", "Ctrl+C"),
                    (StepAction::CutZone, "Cut zone", "Ctrl+X"),
                    (StepAction::DeleteZone, "Delete zone", "Delete"),
                ]
            }
            None => vec![(StepAction::CopyNotes, "Copy notes", "Ctrl+C")],
        };
        let pasteable = match &self.selection.clipboard {
            Some(Clipboard::Step(notes)) => !notes.is_empty(),
            Some(Clipboard::Block(_)) => true,
            Some(Clipboard::Track(_) | Clipboard::Roll(_)) | None => false,
        };
        if pasteable {
            items.push((StepAction::PasteNotes, "Paste notes", "Ctrl+V"));
        }
        if has_notes && zone.is_none() {
            items.push((StepAction::DeleteNotes, "Delete notes", "Delete"));
        }
        items.push((StepAction::RandomNote, "Add random note", ""));
        items.extend(Chord::ALL.map(|chord| (StepAction::AddChord(chord), chord_label(chord), "")));
        let at = StepAt { track: t, beat, step };
        let lines = items.into_iter().map(|(action, label, key)| (GridAction::Step(at, action), label, key));
        self.open_grid_menu(title, lines, (x, y));
    }

    /// The notes of `chord` from the track's own pitch added on step `at`
    /// (one undo step), the first selected.
    fn grid_chord(&mut self, at: StepAt, chord: Chord) {
        let added = self.editor.add_chord(self.pattern_index, at.track, at.beat, at.step, 0.0, chord);
        let Some(&first) = added.first() else {
            self.message = "Chord already present".into();
            return;
        };
        self.edited();
        self.selection.selected = Some((at.track, first));
        self.audition(at.track, Some(first));
        let name = self.track(at.track).map(|track| track.name.clone()).unwrap_or_default();
        let place = beat_label(at.beat, at.step);
        self.message = format!("Added {} chord ({}) - {name} @ {place}", chord.name(), notes_label(added.len()));
    }

    /// A grid menu under `title` at `(x, y)`: its lines, each an action, a
    /// label and the key that does the same (empty: none).
    fn open_grid_menu(
        &mut self,
        title: String,
        lines: impl Iterator<Item = (GridAction, &'static str, &'static str)>,
        (x, y): (i32, i32),
    ) {
        let (lines, keys): (Vec<_>, Vec<_>) =
            lines.map(|(action, label, key)| ((action, label.to_owned()), key)).unzip();
        let shortcuts = crate::menu::shown_shortcuts(&keys);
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
        self.selection.zone = None;
        self.selection.cursor = Some(cursor);
        match action {
            GridAction::Track(_, track_action) => self.track_menu_pick(t, track_action, menu),
            GridAction::Step(_, StepAction::CopyNotes) => self.copy(false),
            GridAction::Step(_, StepAction::PasteNotes) => self.paste(false),
            GridAction::Step(_, StepAction::DeleteNotes) => self.delete_step(),
            GridAction::Step(_, StepAction::RandomNote) => self.add_random_note(t, cursor.beat, cursor.step),
            GridAction::Step(_, StepAction::AddChord(chord)) => self.grid_chord(cursor, chord),
            GridAction::Step(_, StepAction::CopyZone | StepAction::CutZone | StepAction::DeleteZone) => {}
        }
    }

    /// An action of track `t`'s menu, the cursor on it.
    fn track_menu_pick(&mut self, t: usize, action: TrackAction, menu: Dropdown) {
        match action {
            TrackAction::Rename => self.track_name_submenu(Some(t), menu),
            TrackAction::Copy => self.copy(true),
            TrackAction::Paste => self.paste(true),
            TrackAction::MoveUp => self.move_track(t, t.saturating_sub(1)),
            TrackAction::MoveDown => self.move_track(t, t + 1),
            TrackAction::Duplicate => self.duplicate_track(t),
            TrackAction::Delete => self.remove_track(),
            TrackAction::Randomize => self.randomize_track(),
            TrackAction::Clear => self.clear_track(t),
            TrackAction::AddTrack => self.track_name_submenu(None, menu),
            TrackAction::StepsPerBeatMenu => self.steps_per_beat_submenu(t, menu),
            TrackAction::LoopMenu => self.loop_length_submenu(t, menu),
            TrackAction::StepsPerBeat(n) => self.set_track_steps_per_beat(t, n),
            TrackAction::LoopLength(n) => self.set_track_loop_length(t, n),
        }
    }

    /// The instrument menus beside the grid menu `menu`.
    fn track_name_submenu(&mut self, target: Option<usize>, menu: Dropdown) {
        let size = self.chrome.panel_size;
        self.track_name_menu(target, |id, title, lines| Dropdown::submenu(menu, size, id, title, lines));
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
        let now = Instant::now();
        let last = self.chrome.last_name_press.replace((t, now));
        if last.is_some_and(|(last, at)| last == t && now - at < DOUBLE_CLICK) {
            self.chrome.last_name_press = None;
            if !self.piano_roll_open() {
                self.toggle_piano_roll();
            }
            return;
        }
        self.press_track_drag(t, x, y);
    }

    /// A press on the name of track `t`.
    fn press_track_drag(&mut self, t: usize, x: i32, y: i32) {
        let drag = TrackDrag { track: t, press: (x, y), y, started: false, revision: self.editor.revision() };
        self.chrome.grid_hold = Some(GridHold::Track(drag));
    }

    /// The drag under way, unless the pattern may have changed under it.
    fn live_track_drag(&self) -> Option<TrackDrag> {
        match self.chrome.grid_hold {
            Some(GridHold::Track(d)) if d.started && d.revision == self.editor.revision() => Some(d),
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
        let (dx, dy) = (x - drag.press.0, y - drag.press.1);
        drag.started |= dx.abs() >= DRAG_START_PX || dy.abs() >= DRAG_START_PX;
        drag.started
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
        match self.editor.paste_track(p, t + 1, &source) {
            Ok(copy) => {
                self.selection.put_cursor(StepAt { track: copy, beat: 0, step: 0 });
                self.edited();
                let name = self.track(copy).map(|track| track.name.clone()).unwrap_or_default();
                self.message = format!("Duplicated track as \"{name}\"");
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
        self.message = format!("Added note (pitch {}) - {name} @ {}", num::text(pitch), beat_label(beat, step));
    }
}

#[cfg(test)]
mod tests {
    use super::super::OverlayKey;
    use super::super::session_overlay::Overlay;
    use super::super::session_panel::PanelKey;
    use super::*;
    use crate::kits::KitSet;
    use crate::menu::Command;
    use crate::scroll_thumb::Edge;
    use ordrumbox_core::Library;

    use crate::test_support::{SIZE, click};

    fn session() -> Session {
        let (library, _) =
            Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]},{"name":"SNARE"}]}]}"#)
                .unwrap();
        let mut session = Session::new(library, KitSet::empty(), Vec::new());
        session.set_size(SIZE);
        session
    }

    #[test]
    fn a_random_note_stays_within_the_track_s_range() {
        let text = r#"{"patterns":[{"tracks":[{"name":"SNARE","pitchRange":0},{"name":"HAT","pitchRange":2.5}]}]}"#;
        let (library, _) = Library::parse(text).unwrap();
        let mut s = Session::new(library, KitSet::empty(), Vec::new());
        for (t, range) in [(0, 0.0), (1, 2.0)] {
            for beat in 0..4 {
                s.add_random_note(t, beat, 0);
                let (_, n) = s.selection.selected.unwrap();
                let pitch = s.editor.library().patterns[0].tracks[t].notes[n].pitch;
                assert!(pitch.fract() == 0.0 && pitch.abs() <= range, "track {t}: {pitch}");
            }
        }
    }

    #[test]
    fn the_history_panel_scrolls_and_closes() {
        let mut s = session();
        for i in 0..200 {
            s.message = format!("action {i}");
            s.note_actions();
        }
        s.open_history();
        let scroll = |s: &Session| match s.chrome.overlay {
            Some(Overlay::History { scroll }) => scroll,
            _ => panic!("the history panel is open"),
        };
        s.overlay_key(OverlayKey::Move(-3));
        assert_eq!(scroll(&s), 0);
        s.overlay_key(OverlayKey::Move(3));
        assert_eq!(scroll(&s), 3);
        s.overlay_key(OverlayKey::Edge(Edge::End));
        let last = scroll(&s);
        assert!(last > 0);
        s.overlay_key(OverlayKey::Move(1));
        assert_eq!(scroll(&s), last);
        s.overlay_click(SIZE.0, SIZE.1, SIZE.2, SIZE.0 / 2, SIZE.1 / 2);
        assert!(s.overlay_open(), "a click inside keeps it open");
        s.overlay_click(SIZE.0, SIZE.1, SIZE.2, 1, 1);
        assert!(!s.overlay_open());
    }

    #[test]
    fn no_control_is_on_the_info_line() {
        let s = session();
        let (width, height, scale) = SIZE;
        let layout = s.panel_layout(width, height, scale);
        let y = crate::frame::info_line(height, scale);
        for y in y..y + 10 * scale {
            assert!(crate::frame::on_info_line(y, height, scale));
            for x in 0..width {
                assert!(crate::panel::item_at(&layout.items, x, y).is_none(), "a control at {x}, {y}");
            }
        }
    }

    /// The menu open, its labels.
    fn labels(s: &Session) -> Vec<String> {
        s.chrome.widgets.dropdown().map(|d| d.labels.clone()).unwrap_or_default()
    }

    /// Pick the line labelled `label` of the open menu, as a click does.
    fn pick(s: &mut Session, label: &str) {
        let d = s.chrome.widgets.dropdown().expect("a menu");
        let i = d.labels.iter().position(|l| l == label).unwrap_or_else(|| panic!("{label} in {:?}", d.labels));
        s.pick(i);
    }

    /// The titles of the menus shown, the top one last.
    fn menu_titles(s: &Session) -> Vec<String> {
        let mut titles = Vec::new();
        let mut menu = s.chrome.widgets.dropdown();
        while let Some(m) = menu {
            titles.insert(0, m.title.clone().unwrap_or_default());
            menu = m.parent.as_deref();
        }
        titles
    }

    fn track_names(s: &Session) -> Vec<String> {
        s.pattern().unwrap().tracks.iter().map(|t| t.name.clone()).collect()
    }

    #[test]
    fn the_add_track_menus_name_the_track_after_the_instrument() {
        let mut s = session();
        let before = s.pattern().unwrap().tracks.len();
        s.add_track_menu(30, 40);
        assert_eq!(labels(&s).len(), catalog().categories.len());
        pick(&mut s, "Hats & cymbals >");
        assert_eq!(labels(&s), ["CHH", "CHHK", "OHH", "CYM", "CRASH", "RIDE"]);
        assert_eq!(menu_titles(&s), ["Add track", "Hats & cymbals"], "the categories stay shown");
        pick(&mut s, "OHH");
        assert!(s.chrome.widgets.dropdown().is_none(), "every menu closes");
        assert_eq!(track_names(&s).len(), before + 1);
        assert_eq!(track_names(&s)[before], "OHH");
        assert_eq!(s.selection.cursor.map(|c| c.track), Some(before));
    }

    #[test]
    fn a_submenu_opens_beside_its_menu_and_goes_back_to_it() {
        let mut s = session();
        let (width, height, scale) = SIZE;
        s.add_track_menu(30, 40);
        pick(&mut s, "Toms >");
        let d = s.chrome.widgets.dropdown().unwrap();
        let (parent, child) = (d.parent.as_ref().unwrap().rect(width, height, scale), d.rect(width, height, scale));
        assert_eq!(child.x, parent.x + parent.w, "on the right of the categories");
        // A click on another category of the menu above: its instruments instead.
        let hats = catalog().categories.iter().position(|(c, _)| c == "Hats & cymbals").unwrap();
        let y = parent.y + 2 * scale + (hats as i32 + 1) * 12 * scale + scale.px();
        assert!(click(&mut s, parent.x + 4, y));
        assert_eq!(menu_titles(&s), ["Add track", "Hats & cymbals"]);
        // Left (or Escape) goes back a menu, Right opens the highlighted category again.
        s.panel_key(SIZE, PanelKey::Left, false, false);
        assert_eq!(menu_titles(&s), ["Add track"]);
        s.panel_key(SIZE, PanelKey::Right, false, false);
        assert_eq!(menu_titles(&s), ["Add track", "Hats & cymbals"]);
        s.panel_key(SIZE, PanelKey::Escape, false, false);
        s.panel_key(SIZE, PanelKey::Escape, false, false);
        assert!(s.chrome.widgets.dropdown().is_none());
        // Near the right edge, it opens on the left.
        s.add_track_menu(width, 40);
        pick(&mut s, "Toms >");
        let d = s.chrome.widgets.dropdown().unwrap();
        let (parent, child) = (d.parent.as_ref().unwrap().rect(width, height, scale), d.rect(width, height, scale));
        assert_eq!(child.x + child.w, parent.x);
    }

    #[test]
    fn the_track_menu_pattern_menu_and_shortcut_add_tracks() {
        let mut s = session();
        let before = s.pattern().unwrap().tracks.len();
        s.track_menu(0, 10, 10);
        pick(&mut s, "Add track >");
        pick(&mut s, "Toms >");
        assert_eq!(menu_titles(&s), ["KICK", "Add track", "Toms"]);
        pick(&mut s, "LO_TOM");
        s.run(Command::ChooseTrack);
        pick(&mut s, "Bass & keys >");
        pick(&mut s, "PIANO");
        s.run(Command::AddTrack);
        assert!(s.chrome.widgets.dropdown().is_none(), "the shortcut asks nothing");
        assert_eq!(track_names(&s)[before..], ["LO_TOM", "PIANO", "KICK 2"], "a name taken gets a number");
    }

    #[test]
    fn rename_track_offers_the_instruments_or_a_free_name() {
        let mut s = session();
        let before = s.pattern().unwrap().tracks.len();
        s.track_menu(1, 10, 10);
        pick(&mut s, "Rename track >");
        assert_eq!(labels(&s).last().map(String::as_str), Some("Free name..."));
        pick(&mut s, "Percussion >");
        pick(&mut s, "COWBELL");
        assert_eq!(track_names(&s)[1], "COWBELL");
        assert_eq!(track_names(&s).len(), before, "renamed, not added");
        s.track_menu(1, 10, 10);
        pick(&mut s, "Rename track >");
        pick(&mut s, "Free name...");
        assert!(s.chrome.widgets.dropdown().is_none());
        assert_eq!(s.chrome.widgets.entry().map(|e| (e.id, e.text())), Some((Id::TrackName(1), "COWBELL")));
    }

    #[test]
    fn the_track_menu_copies_duplicates_and_deletes() {
        let mut s = session();
        let count = s.pattern().unwrap().tracks.len();
        s.track_menu(0, 10, 10);
        assert!(!labels(&s).contains(&"Paste track".to_owned()), "nothing copied yet");
        pick(&mut s, "Duplicate track");
        assert_eq!(s.pattern().unwrap().tracks.len(), count + 1);
        assert!(s.message.starts_with("Duplicated track as"), "{}", s.message);
        s.track_menu(0, 10, 10);
        pick(&mut s, "Copy track");
        s.track_menu(0, 10, 10);
        pick(&mut s, "Paste track");
        assert_eq!(s.pattern().unwrap().tracks.len(), count + 2);
        s.track_menu(1, 10, 10);
        pick(&mut s, "Delete track");
        assert_eq!(s.pattern().unwrap().tracks.len(), count + 1);
    }

    #[test]
    fn the_track_menu_moves_up_and_down() {
        let mut s = session();
        let names = |s: &Session| s.pattern().unwrap().tracks.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        s.track_menu(0, 10, 10);
        assert!(!labels(&s).contains(&"Move up".to_owned()), "the first track goes no higher");
        s.selection.cursor = Some(StepAt { track: 0, beat: 1, step: 0 });
        pick(&mut s, "Move down");
        assert_eq!(names(&s), ["SNARE", "KICK"]);
        assert_eq!(s.selection.cursor.map(|c| c.track), Some(1), "the cursor follows the track");
        assert_eq!(s.message, "Move track KICK");
        s.track_menu(1, 10, 10);
        assert!(!labels(&s).contains(&"Move down".to_owned()), "the last track goes no lower");
        pick(&mut s, "Move up");
        assert_eq!(names(&s), ["KICK", "SNARE"]);
    }

    #[test]
    fn a_click_adds_a_note_then_selects_it_and_delete_removes_it() {
        let mut s = session();
        let count = |s: &Session| s.pattern().unwrap().tracks[0].notes.iter().filter(|n| n.beat == 3).count();
        let cell = Spot::Cell { track: 0, beat: 3, step: 0 };
        s.click(cell);
        assert_eq!(count(&s), 1, "on");
        s.click(cell);
        assert_eq!(count(&s), 1, "a second click keeps it");
        assert!(s.selection.selected.is_some_and(|(t, _)| t == 0));
        // Of a step holding two notes, Delete removes the selected one, in one undo step.
        s.editor.add_note(0, 0, 3, 0, 7.0);
        s.delete_selection();
        assert_eq!(count(&s), 1);
        assert!(s.chrome.overlay.is_none(), "no confirmation");
        s.run(Command::Undo);
        assert_eq!(count(&s), 2);
        // Shift+click: selected for the note editor, nothing removed.
        s.select_step_note(0, 3, 0);
        assert!(s.selection.selected.is_some_and(|(t, _)| t == 0));
        assert_eq!(count(&s), 2);
        assert_eq!(s.selection.cursor, Some(StepAt { track: 0, beat: 3, step: 0 }));
    }

    #[test]
    fn the_button_under_the_rows_adds_a_track() {
        let mut s = session();
        let before = s.pattern().unwrap().tracks.len();
        let rect = s.grid_layout(SIZE).expect("the grid is shown").add_track_rect();
        let last = s.grid_layout(SIZE).unwrap().row_top(before - 1);
        assert!(rect.y > last, "under the last row");
        let spot = s.grid_spot_at(SIZE, rect.x + rect.w / 2, rect.y + rect.h / 2);
        assert_eq!(spot, Some(Spot::AddTrack));
        s.click(Spot::AddTrack);
        assert_eq!(s.pattern().unwrap().tracks.len(), before, "it asks for the instrument first");
        pick(&mut s, "Kick & snare >");
        pick(&mut s, "SNARE");
        assert_eq!(s.pattern().unwrap().tracks.len(), before + 1);
        assert_eq!(s.selection.cursor.map(|c| c.track), Some(before), "the cursor goes to the new track");
        let rect = s.grid_layout(SIZE).unwrap().add_track_rect();
        assert_eq!(s.grid_spot_at(SIZE, rect.x + 1, rect.y + 1), Some(Spot::AddTrack), "it moves down with the rows");
    }

    #[test]
    fn a_double_click_on_a_track_name_opens_the_piano_roll_on_it() {
        let mut s = session();
        // Two presses on two names: no double-click.
        for t in [0, 1] {
            s.click(Spot::Name(t));
            s.press_track_name(t, 10, 10);
            s.track_release(SIZE);
        }
        assert!(!s.piano_roll_open());
        // The second press on the same name, soon after.
        s.click(Spot::Name(1));
        s.press_track_name(1, 10, 10);
        assert!(s.piano_roll_open());
        assert_eq!(s.editor_track(), Some(1));
        assert!(s.chrome.grid_hold.is_none(), "no drag starts");
    }

    #[test]
    fn a_track_dragged_by_its_name_moves() {
        let mut s = session();
        let layout = s.grid_layout(SIZE).expect("the grid is shown");
        let pattern = s.pattern().unwrap().clone();
        let at = |t: usize| {
            (0..SIZE.1)
                .flat_map(|y| (0..SIZE.0).map(move |x| (x, y)))
                .find(|&(x, y)| layout.spot_at(&pattern, x, y) == Some(Spot::Name(t)))
                .expect("a track name")
        };
        let ((x0, y0), (x1, y1)) = (at(0), at(1));
        s.click(Spot::Name(0));
        s.press_track_drag(0, x0, y0);
        assert!(!s.track_drag_move(x0, y0 + 1), "a small move is still a click");
        assert!(s.track_drag_move(x1, y1));
        assert_eq!(s.track_drop(SIZE), Some((0, 1)));
        assert!(s.track_release(SIZE));
        let names: Vec<_> = s.pattern().unwrap().tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["SNARE", "KICK"]);
        assert_eq!(s.selection.cursor.map(|c| c.track), Some(1));
        s.press_track_drag(1, x1, y1);
        assert!(!s.track_release(SIZE), "a click moves nothing");
        s.undo();
        assert_eq!(s.pattern().unwrap().tracks[0].name, "KICK");
    }

    #[test]
    fn the_step_menu_adds_copies_pastes_and_deletes() {
        let mut s = session();
        s.editor.clean_track(s.pattern_index, 0);
        s.step_menu(0, 1, 0, 10, 10);
        assert_eq!(labels(&s)[..2], ["Copy notes", "Add random note"]);
        assert_eq!(labels(&s).len(), 2 + Chord::ALL.len());
        pick(&mut s, "Add random note");
        let note = s.track(0).unwrap().notes[0].clone();
        assert_eq!((note.beat, note.step), (1, 0));
        let range = s.track(0).unwrap().pitch_range.max(1.0);
        assert!(note.pitch.abs() <= range, "{}", note.pitch);
        s.step_menu(0, 1, 0, 10, 10);
        pick(&mut s, "Copy notes");
        s.step_menu(0, 2, 0, 10, 10);
        pick(&mut s, "Paste notes");
        assert_eq!(s.track(0).unwrap().notes.len(), 2);
        s.step_menu(0, 1, 0, 10, 10);
        pick(&mut s, "Delete notes");
        assert_eq!(s.track(0).unwrap().notes.len(), 1);
        assert_eq!(s.message, format!("Deleted 1 note - KICK @ beat 2.1 ({}+Z: undo)", crate::menu::command_label()));
    }

    #[test]
    fn the_track_menu_sets_the_steps_per_beat_and_the_loop_length() {
        let mut s = session();
        s.track_menu(0, 10, 10);
        pick(&mut s, "Steps per beat >");
        assert!(labels(&s).contains(&"4 (16ths) *".to_owned()), "the current one is marked: {:?}", labels(&s));
        pick(&mut s, "3 (triplets)");
        assert_eq!(s.track(0).unwrap().steps_per_beat, 3);
        s.track_menu(0, 10, 10);
        pick(&mut s, "Loop length >");
        assert_eq!(labels(&s)[0], "Whole track (12 steps) *");
        pick(&mut s, "5 steps");
        assert_eq!(s.track(0).unwrap().loop_steps, Some(5));
        s.undo();
        assert_eq!(s.track(0).unwrap().loop_steps, None, "one undo step");
        s.undo();
        assert_eq!(s.track(0).unwrap().steps_per_beat, 4);
    }

    #[test]
    fn a_right_click_on_a_name_or_a_step_opens_its_menu() {
        let mut s = session();
        let layout = s.grid_layout(SIZE).expect("the grid is shown");
        let pattern = s.pattern().unwrap().clone();
        let (mut name, mut cell) = (None, None);
        for y in 0..SIZE.1 {
            for x in 0..SIZE.0 {
                match layout.spot_at(&pattern, x, y) {
                    Some(Spot::Name(0)) if name.is_none() => name = Some((x, y)),
                    Some(Spot::Cell { track: 0, .. }) if cell.is_none() => cell = Some((x, y)),
                    _ => {}
                }
            }
        }
        let (x, y) = name.expect("a track name");
        assert!(s.grid_menu(SIZE, x, y));
        assert_eq!(s.chrome.widgets.dropdown().and_then(|d| d.title.clone()), Some(pattern.tracks[0].name.clone()));
        let (x, y) = cell.expect("a step");
        assert!(s.grid_menu(SIZE, x, y));
        assert!(labels(&s).contains(&"Add random note".to_owned()));
        assert!(!s.grid_menu(SIZE, 0, 0), "the menu bar is not the grid");
    }
}
