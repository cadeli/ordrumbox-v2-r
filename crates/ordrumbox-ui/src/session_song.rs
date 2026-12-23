//! The session's side of the song panel: its state, opening it (which
//! chooses the song mode), the song select, its buttons and the cursor;
//! Space plays the song while the song mode is chosen. Its widgets are in
//! `session_song_cards.rs`.
//!
//! Projects are saved to `songs/` in the user data folder and, with Save as
//! and Export, to a folder picked, as `.odbox` files.
//!
//! The mouse is in `session_song_mouse.rs`, the menus and the edits they
//! lead to in `session_song_menu.rs`, project files in
//! `session_project_files.rs`.

use ordrumbox_core::automation::AutomationLane;
use ordrumbox_core::json::Value;
use ordrumbox_core::{Song, SongClip};
use ordrumbox_engine::Mode;

use super::Session;
use super::session_panel::PanelLayout;
use super::session_song_automation::{LanePaint, LaneResize};
use super::session_song_loop::LoopDrag;
use super::session_song_value::LanePress;
use super::session_song_zoom::BarDrag;
use super::session_types::{MainEditor, Workspace};
use crate::gesture::LastClick;
use crate::panel::{Id, Item, Kind, Rect};
use crate::scale::Scale;
use crate::song_button::SongButton;
use crate::song_view::{self, MeasureZoom, Row, SongLayout, SongSpot, SongView};
use crate::theme;

/// The message of Delete without a song.
const NO_SONG_TO_REMOVE: &str = "no song to remove";

/// What a drag on the song panel carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DragSource {
    /// A clip, held `grab` measures after its start.
    Clip { clip: usize, grab: u32 },
    /// A clip's right edge.
    ClipEnd(usize),
    /// The hill of a clip, over the ruler: pulled, it sets the clip's energy.
    Hill(usize),
    /// A row of the song, held by its name.
    Row(usize),
    /// A rectangle drawn from the bare grid, on this row and measure: it
    /// selects the clips it touches.
    Lasso { row: usize, measure: u32 },
}

/// A press on the song panel that may become a drag. Nothing is edited before
/// the release, so a drag is one undo step and playback hears only the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SongDrag {
    pub(super) source: DragSource,
    pub(super) press: (i32, i32),
    /// Where the pointer is.
    pub(super) x: i32,
    pub(super) y: i32,
    /// The pointer has really moved: this is no longer a click.
    pub(super) is_started: bool,
    /// Shift is held: a clip's end moves by beats.
    pub(super) is_fine: bool,
    /// What it was pressed on; another edit or song cancels the drag.
    pub(super) revision: u64,
    pub(super) song: usize,
}

/// The song panel's scrolls and what the mouse holds in it.
#[derive(Debug, Default)]
pub(super) struct SongPanel {
    /// First measure and first row of the song shown.
    pub(super) scroll: (u32, usize),
    pub(super) drag: Option<SongDrag>,
    /// The song's scroll bar held by the mouse.
    bar_drag: Option<BarDrag>,
    /// How wide a measure is drawn (`session_song_zoom.rs`).
    pub(super) zoom: MeasureZoom,
    /// The last clip pressed and when, for double-clicks.
    pub(super) last_clip_click: LastClick<usize>,
    /// An automation lane being painted (`session_song_automation.rs`).
    pub(super) paint: Option<LanePaint>,
    /// The view stays where it was scrolled while the song plays, instead of
    /// following the playhead.
    pub(super) is_scroll_free: bool,
    /// The grid keeps the pattern of the clip opened while the song plays,
    /// instead of following the one it plays.
    pub(super) is_pattern_pinned: bool,
    /// The clips selected before a lasso held with Shift (`session_song_lasso.rs`).
    pub(super) lasso_base: Vec<usize>,
    /// A lane pressed with the right button, not dragged yet (`session_song_value.rs`).
    pub(super) lane_press: Option<LanePress>,
    /// The ruler pressed: the song's loop set or moved (`session_song_loop.rs`).
    pub(super) loop_drag: Option<LoopDrag>,
    /// An automation lane's bottom edge held.
    pub(super) lane_resize: Option<LaneResize>,
    /// What of the panel is under the pointer: drawn lighter, with the mark of its menu.
    pub(super) hovered: Option<SongSpot>,
    /// The clips selected, each by its pattern and its first measure
    /// (`session_song_clip.rs`).
    pub(super) selected_clips: Vec<(String, u32)>,
    /// The clips copied, their starts counted from the first one's.
    pub(super) clipboard: Vec<SongClip>,
    /// The cell of the bare grid last pressed and when, for double-clicks.
    pub(super) last_cell_click: LastClick<(usize, u32)>,
}

impl SongPanel {
    /// A pattern, a clip or a row is held by the mouse, a lane painted or the ruler pressed.
    pub(super) fn is_dragging(&self) -> bool {
        self.drag.is_some()
            || self.paint.is_some()
            || self.loop_drag.is_some()
            || self.lane_resize.is_some()
            || self.lane_press.is_some()
    }

    /// The scroll bar held by the mouse, if any.
    pub(super) fn held_bar(&self) -> Option<BarDrag> {
        self.bar_drag
    }

    /// The scroll bar pressed: held by the mouse until released.
    pub(super) fn hold_bar(&mut self, bar: BarDrag) {
        self.bar_drag = Some(bar);
    }

    pub(super) fn release_bar(&mut self) {
        self.bar_drag = None;
    }

    /// Drop whatever the mouse holds, without finishing it (the view changed):
    /// what a drag or a paint already did stays, one undo step.
    pub(super) fn abandon(&mut self) {
        self.drag = None;
        self.bar_drag = None;
        self.paint = None;
        self.loop_drag = None;
        self.lane_resize = None;
        self.lane_press = None;
    }

    /// The clip under the mouse (its tooltip).
    pub(super) fn hovered_clip(&self) -> Option<usize> {
        match self.hovered {
            Some(SongSpot::Clip(c) | SongSpot::ClipEnd(c)) => Some(c),
            _ => None,
        }
    }

    /// The step of an automation lane under the mouse, `(lane, step)` (its tooltip).
    pub(super) fn hovered_lane(&self) -> Option<(usize, u32)> {
        match self.hovered {
            Some(SongSpot::LaneStep { lane, step }) => Some((lane, step)),
            _ => None,
        }
    }

    /// The view changed: nothing is hovered any more, and what the mouse
    /// held is dropped ([`Self::abandon`]).
    pub(super) fn leave(&mut self) {
        self.hovered = None;
        self.abandon();
    }

    /// The grid shows the pattern the song plays again.
    pub(super) fn unpin_pattern(&mut self) {
        self.is_pattern_pinned = false;
    }

    /// The grid follows the song again: its view, and the pattern it plays.
    pub(super) fn follow_playhead(&mut self) {
        self.is_scroll_free = false;
        self.is_pattern_pinned = false;
    }

    /// The song shown from its first measure and row.
    pub(super) fn scroll_to_start(&mut self) {
        self.scroll = (0, 0);
    }
}

/// What is shown for a song without a name.
const UNTITLED: &str = "Untitled";

impl Session {
    // ─── State ───────────────────────────────────────────────────────────────

    /// The song panel is shown (the kit editor opens over it).
    pub fn is_song_view_open(&self) -> bool {
        self.main_editor() == MainEditor::Song
    }

    /// F3, View > Song: the song panel in the place of the grid, or back.
    /// The view only: the mode switch alone chooses what Space, BPM and REC
    /// act on, so a pattern playing is not interrupted.
    pub fn toggle_song_view(&mut self) {
        if self.workspace == Workspace::Song {
            return self.set_workspace(Workspace::Grid);
        }
        let is_pattern_playing = self.is_playing() && !self.is_song_playing();
        self.set_workspace(Workspace::Song);
        if is_pattern_playing {
            self.message = "the pattern plays on: the SONG switch (top left) plays the song".into();
        }
    }

    pub(super) fn song(&self) -> Option<&Song> {
        self.editor.library().songs.get(self.editor.selected_song())
    }

    /// Automation lane `lane` of the song shown.
    pub(super) fn song_lane(&self, lane: usize) -> Option<&AutomationLane> {
        self.song()?.automations.get(lane)
    }

    /// The library header's name, else "Untitled".
    pub(super) fn project_name(&self) -> String {
        let name = self.editor.library().info.get("name").and_then(Value::as_str).unwrap_or_default();
        if name.is_empty() { UNTITLED.to_owned() } else { name.to_owned() }
    }

    pub(super) fn info(&self, key: &str) -> String {
        self.editor.library().info.get(key).and_then(Value::to_text).unwrap_or_default()
    }

    pub(super) fn song_rows(&self) -> Vec<Row> {
        self.song().map(|s| song_view::rows(s, &self.editor.library().patterns)).unwrap_or_default()
    }

    /// The song playing now, if the selected one plays.
    pub(super) fn is_song_playing(&self) -> bool {
        self.playback.plays(Mode::Song(self.editor.selected_song()))
    }

    /// Where the cursor is, in measures: where the song
    /// plays, through its last measure too, else the measure play starts from,
    /// inside the song.
    pub(super) fn song_cursor_measure(&self) -> f64 {
        let Some(song) = self.song() else { return 0.0 };
        match self.playback.tick() {
            Some(tick) if self.is_song_playing() => song.measure_at_tick(tick),
            _ => f64::from(self.transport.song_cursor).min(last_measure(song)),
        }
    }

    /// The measure the playhead is on: where the song
    /// plays, else the cursor. What a pattern is added at from the lists.
    pub(super) fn playhead_measure(&self) -> u32 {
        let last = self.song().map_or(0.0, last_measure);
        self.song_cursor_measure().floor().min(last) as u32
    }

    /// The rows the song's grid scrolls through: the patterns', the
    /// add-pattern button's, and the automation lanes'.
    pub(super) fn song_grid_rows(&self) -> usize {
        self.song_grid_rows_of(self.song_rows().len())
    }

    /// The rows the grid scrolls through, for `row_count` rows of clips: those,
    /// the row that adds one, the automation lanes'; none without a song.
    fn song_grid_rows_of(&self, row_count: usize) -> usize {
        if self.song().is_none() {
            return 0;
        }
        row_count + 1 + self.song_lane_rows()
    }

    /// First measure and first row shown (of `row_count`, the rows the grid
    /// scrolls through): while the song plays and the view follows it, the
    /// page the cursor is on;
    /// else where the wheel left them.
    pub(super) fn song_scroll(&self, layout: &SongLayout, row_count: usize) -> (u32, usize) {
        if self.song().is_none() {
            return (0, 0);
        }
        let visible = layout.visible_measures();
        let last = self.song_measure_total(layout).saturating_sub(visible);
        let x = if self.is_song_playing() && !self.song_panel.is_scroll_free {
            (self.song_cursor_measure() as u32 / visible * visible).min(last)
        } else {
            self.song_panel.scroll.0.min(last)
        };
        (x, self.song_panel.scroll.1.min(row_count.saturating_sub(layout.visible_rows())))
    }

    /// Measures the song's grid spans: the song, and the room to drop on.
    pub(super) fn song_measure_total(&self, layout: &SongLayout) -> u32 {
        self.song().map_or(0, |song| song.length_measures().ceil() as u32 + self.song_room(layout))
    }

    pub(super) fn song_layout(&self, size: (i32, i32, Scale)) -> SongLayout {
        let body = self.body(size);
        SongLayout::new(body.main_w, body.editor_h, size.2, self.status.len(), self.song_panel.zoom)
    }

    /// `query` asked of the song panel's layout and what it shows, at window `size`.
    pub(super) fn with_song_view<R>(
        &self,
        size: (i32, i32, Scale),
        query: impl FnOnce(&SongLayout, &SongView<'_>) -> R,
    ) -> R {
        let layout = self.song_layout(size);
        let rows = self.song_rows();
        query(&layout, &self.song_view_data(&rows, &layout))
    }

    /// The spot of the song panel at `(x, y)`, at window `size`.
    pub(super) fn song_spot_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<SongSpot> {
        self.with_song_view(size, |layout, view| layout.spot_at(view, x, y))
    }

    /// What the song panel shows (its rows are `rows`).
    pub(super) fn song_view_data<'a>(&'a self, rows: &'a [Row], layout: &SongLayout) -> SongView<'a> {
        SongView {
            song: self.song(),
            rows,
            patterns: &self.editor.library().patterns,
            cursor: self.song_cursor_measure(),
            playing: self.is_song_playing(),
            scroll: self.song_scroll(layout, self.song_grid_rows_of(rows.len())),
            dragged_clips: self.song_dragged_clips(layout, rows.len()),
            resized_clip: self.song_resized_clip(layout, rows.len()),
            pulled_hill: self.song_pulled_hill(layout),
            row_drop: self.song_row_drop(layout, rows),
            room: self.song_room(layout),
            loop_region: self.song_loop_marks(),
            is_loop_on: self.song_loop_region().is_some(),
            zoom: self.song_panel.zoom,
            taken_back: self.taken_back_lanes(),
            selected_clips: self.selected_clips(),
            lasso: self.song_lasso(layout),
            hovered: self.song_panel.hovered,
            current_pattern: self.pattern().map(|pattern| pattern.id.as_str()),
        }
    }

    // ─── The header and the strip ───────────────────────────────────────────

    /// The song select in `rect`, in the header (or a text when there is none).
    pub(super) fn song_select(&self, layout: &mut PanelLayout, rect: Rect) {
        let songs = &self.editor.library().songs;
        if songs.is_empty() {
            let text = Kind::Text { text: "No song".into(), color: theme::muted() };
            layout.items.push(Item::new(None, rect, text));
            return;
        }
        let labels = songs.iter().map(|s| s.name.clone()).collect();
        let values = (0..songs.len()).map(|i| i.to_string()).collect();
        let selected = self.editor.selected_song().min(songs.len() - 1);
        layout.items.push(Item::new(Some(Id::SongList), rect, Kind::Select { values, labels, selected }));
    }

    /// A column button pressed.
    pub(super) fn song_button(&mut self, button: SongButton) {
        match button {
            SongButton::Duplicate => self.duplicate_song(),
            SongButton::New => {
                self.show_entry(Id::SongButton(SongButton::New), None, "New song name:".into(), String::new());
            }
            SongButton::Rename => match self.song().map(|song| song.name.clone()) {
                Some(name) => self.show_entry(Id::SongButton(SongButton::Rename), None, "Song name:".into(), name),
                None => self.message = "no song to rename".into(),
            },
            SongButton::Delete => {
                if self.song().is_some() {
                    self.undoable(Self::remove_song);
                } else {
                    self.message = NO_SONG_TO_REMOVE.into();
                }
            }
            arrange => self.arrange_button(arrange),
        }
    }

    /// The song select: song `index`.
    /// A song playing switches to it, from the cursor.
    pub(super) fn select_song(&mut self, index: usize) {
        let playing = self.is_song_playing();
        let selected = self.editor.set_selected_song(index);
        self.song_panel.scroll = (0, 0);
        self.song_panel.follow_playhead();
        if playing {
            self.playback.play_from(&self.editor, Mode::Song(selected), self.song_start());
        }
        if let Some(song) = self.song() {
            self.message = format!("song {} ({} measures)", song.name, song.length_measures());
        }
    }

    /// A new song named `name`, selected; a song playing stops, as it is
    /// not the one shown any more and the new one has nothing to play.
    pub(super) fn add_song(&mut self, name: &str) {
        let was_playing = self.is_song_playing();
        if was_playing {
            self.playback.stop();
        }
        self.editor.add_song(name);
        self.song_panel.scroll = (0, 0);
        self.edited();
        if was_playing {
            self.message += " (the song that played stopped)";
        }
    }

    pub(super) fn remove_song(&mut self) {
        let selected = self.editor.selected_song();
        if selected < self.editor.library().songs.len() {
            self.playback.remove_song(selected);
        }
        let name = self.song().map(|song| song.name.clone()).unwrap_or_default();
        if self.editor.remove_song(None) {
            self.song_panel.scroll = (0, 0);
            self.edited();
            self.message = format!("removed the song \"{name}\"");
        } else {
            self.message = NO_SONG_TO_REMOVE.into();
        }
    }

    // ─── The cursor ──────────────────────────────────────────────────────────

    /// Aim the cursor at `measure`: play starts there, and
    /// a song playing goes there at once.
    pub(super) fn set_song_cursor(&mut self, measure: u32) {
        self.transport.song_cursor = measure;
        if self.is_song_playing()
            && let Some(controller) = self.playback.controller_mut()
        {
            controller.jump(self.editor.library(), u64::from(measure));
        }
    }

    /// ← →: the cursor a measure back or on, inside the song.
    pub fn move_song_cursor(&mut self, delta: i64) {
        let Some(song) = self.song() else { return };
        let last = last_measure(song) as i64;
        let measure = (self.song_cursor_measure().floor() as i64 + delta).clamp(0, last);
        self.set_song_cursor(measure as u32);
        self.message = format!("cursor at measure {}", measure + 1);
    }

    /// The measure the selected song plays from: the cursor, where it is
    /// shown, inside the song.
    pub(super) fn song_start(&self) -> u64 {
        let last = self.song().map_or(0.0, last_measure);
        u64::from(self.transport.song_cursor).min(last as u64)
    }
}

/// The last measure of `song`, from 0: it starts inside a song that ends inside a measure.
fn last_measure(song: &Song) -> f64 {
    (song.length_measures().ceil() - 1.0).max(0.0)
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::session_panel::PanelKey;
    use super::*;
    use crate::command::Command;
    use crate::menu_action::MenuAction;
    use ordrumbox_core::Library;

    use crate::test_support::SIZE;

    pub(crate) fn session() -> Session {
        let (library, _) = Library::parse(
            r#"{"infos":{"name":"lib"},"songs":[{"name":"s","clips":[{"pattern":"b","startMeasure":0,"measureCount":2}]}],
                "patterns":[{"name":"a","beatCount":3},{"name":"b"}]}"#,
        )
        .unwrap();
        let mut session = Session::for_tests(library);
        session.toggle_song_view();
        session
    }

    /// Where `wanted` is on the song panel, scanning it.
    pub(crate) fn find_spot(s: &Session, wanted: impl Fn(crate::song_view::SongSpot) -> bool) -> (i32, i32) {
        let layout = s.song_layout(SIZE);
        let rows = s.song_rows();
        let view = s.song_view_data(&rows, &layout);
        let g = layout.grid;
        (g.y..g.y + g.h)
            .flat_map(|y| (g.x..g.x + g.w).map(move |x| (x, y)))
            .find(|&(x, y)| layout.spot_at(&view, x, y).is_some_and(&wanted))
            .expect("on the panel")
    }

    /// The menu open: its actions.
    pub(crate) fn menu(session: &Session) -> Vec<MenuAction> {
        session.chrome.widgets.dropdown().map(|d| d.actions().to_vec()).unwrap_or_default()
    }

    /// `text` typed in the open entry, then Enter.
    pub(crate) fn type_entry(session: &mut Session, text: &str) {
        *session.chrome.widgets.entry_mut().expect("an entry").text_mut().unwrap() = text.into();
        session.panel_key(SIZE, PanelKey::Enter, false, false);
    }

    pub(crate) fn clips(session: &Session) -> Vec<(String, u32, f64)> {
        let song = session.song().unwrap();
        song.clips.iter().map(|c| (c.pattern_id.clone(), c.start_measure, c.length_measures)).collect()
    }

    #[test]
    fn names_descriptions_and_songs() {
        let mut s = session();
        assert_eq!(s.project_name(), "lib");
        s.commit_text(Id::ProjectName, "   ");
        assert_eq!(s.project_name(), "lib");
        s.commit_text(Id::ProjectName, "  My song ");
        s.commit_text(Id::ProjectDescription, " about ");
        assert_eq!((s.project_name().as_str(), s.info("description").as_str()), ("My song", "about"));
        s.undo();
        assert_eq!((s.project_name().as_str(), s.info("description").as_str()), ("My song", ""));
        s.undo();
        assert_eq!(s.project_name(), "lib");
        s.redo();
        s.redo();
        // New and Delete.
        s.song_button(SongButton::New);
        type_entry(&mut s, "Second");
        assert_eq!((s.editor.selected_song(), s.song().unwrap().name.as_str()), (1, "Second"));
        s.select_song(0);
        s.song_button(SongButton::Delete);
        assert_eq!((s.editor.selected_song(), s.editor.library().songs.len()), (0, 1));
    }
    #[test]
    fn the_menus_reach_the_song_panel_commands() {
        let mut s = session();
        s.toggle_song_view(); // back to the grid
        s.set_size(SIZE);
        // The Load list opens under the header, not in a corner.
        let anchor = s.project_list_anchor();
        assert!(anchor.x > 100 && anchor.y > 0, "{anchor:?}");
        s.toggle_song_view();
        s.run(Command::SongDescription);
        type_entry(&mut s, "A tune");
        assert_eq!(s.song().unwrap().description, "A tune");
        s.run(Command::DuplicateSong);
        assert_eq!((s.editor.selected_song(), s.song().unwrap().name.as_str()), (1, "s copy"));
        s.undo();
        s.run(Command::RenameProject);
        assert_eq!(s.chrome.widgets.entry().map(|e| e.id()), Some(Id::ProjectName));
        type_entry(&mut s, "From the menu");
        assert_eq!(s.project_name(), "From the menu");
        s.run(Command::NewSong);
        type_entry(&mut s, "Third");
        s.run(Command::PreviousSong);
        assert_eq!(s.editor.selected_song(), 0);
    }
}
