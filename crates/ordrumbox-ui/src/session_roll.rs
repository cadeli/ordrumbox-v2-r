//! The session's side of the piano roll, on the track editor's track: a
//! click on an empty cell adds a note there, on a note selects it (and plays
//! it), a double-click on a note deletes it; dragging a note moves it in time
//! and pitch (`session_roll_move.rs`), one undo step per drag; a click on a
//! key plays it. Right-click menus: on the keyboard, clear the track or write
//! a chord progression from that key; on the grid, add or delete the note,
//! add a minor or major chord. Keys: arrows move the cursor (the page
//! follows), Shift+arrows grow a zone, Alt+arrows move the selected note (up,
//! down: its pitch; left, right: its time), Enter adds, selects or deletes at the cursor, Delete
//! deletes the selected note. The wheel scrolls the keyboard (Shift: the
//! pages; Ctrl: the zoom).

use ordrumbox_core::midi_keys::{MIDDLE_C, ROLL_KEY_COUNT, key_name};
use ordrumbox_core::note_positions::sub_positions;
use ordrumbox_core::pattern::DEFAULT_BEAT_COUNT;
use ordrumbox_core::pattern_engine::SpanResolver;
use ordrumbox_core::steps::{absolute_step, beat_of_step, step_to_beat, tick_to_step};
use ordrumbox_core::track::DEFAULT_STEPS_PER_BEAT;
use ordrumbox_core::{Note, Pattern, Rng, Track};
use ordrumbox_engine::Mode;
use ordrumbox_logic::block::StepAt;
use ordrumbox_logic::roll_block::RollZone;

use super::session_labels::beat_label;
use super::session_roll_bar::{bar_at, bar_hold};
use super::session_roll_length::RollLengthDrag;
use super::session_roll_move::RollDrag;
use super::session_roll_zone::{RollZoneDrag, roll_span};
use super::session_roll_zone_move::{RollZoneMove, RollZoneResize};
use super::session_selection::NoteFocus;
use super::session_types::{MainEditor, Move, WheelMode, Workspace};
use super::{Session, session_panel};
use crate::canvas::{Canvas, text_width};
use crate::editors;
use crate::panel::{Id, Item, Kind};
use crate::piano_roll::{self, BEATS_PER_PAGE, NoteGrip, RollLayout, RollSpot, RollView, note_row};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::TrackColor;
use crate::ui_input::Button;
use crate::view;

/// The piano roll's view and what the mouse holds in it.
#[derive(Debug, Default)]
pub(super) struct RollState {
    /// The beats shown: where they start and how many.
    pub(super) window: view::BeatWindow,
    /// The beats' scroll bar, held by the mouse.
    pub(super) bar_drag: Option<view::BarHold>,
    /// Highest row shown; `None`: centered on the track's pitch.
    top: Option<i32>,
    /// The keyboard cursor: step, row.
    pub(super) cursor: Option<(i64, i32)>,
    /// The cell Shift+arrows or Ctrl+click grow the zone from: the corner that stays put.
    pub(super) zone_anchor: Option<(i64, i32)>,
    /// The note pressed.
    pub(super) drag: Option<RollDrag>,
    /// The note last clicked, and when: a second click soon after deletes it.
    pub(super) last_note_click: crate::gesture::LastClick<(usize, usize)>,
    /// The edited value shown over the note.
    pub(super) gauge: Option<String>,
    /// The next chord progression, counted round them.
    pub(super) progression_index: isize,
    /// The note under the mouse.
    hover: Option<usize>,
    /// A Shift+press on a cell, which may become a zone.
    pub(super) zone_drag: Option<RollZoneDrag>,
    /// A press on a note of the zone, which may drag the zone's notes.
    pub(super) zone_move: Option<RollZoneMove>,
    /// A press on an edge of the zone, which resizes it.
    pub(super) zone_resize: Option<RollZoneResize>,
    /// A press on the right edge of a note, which draws it out.
    pub(super) length_drag: Option<RollLengthDrag>,
}

impl RollState {
    /// A note is held by the mouse.
    pub(super) fn is_dragging(&self) -> bool {
        self.drag.is_some() || self.length_drag.is_some()
    }

    /// Drop whatever the mouse holds, without finishing it (the view changed):
    /// a zone being moved goes back to where it was, in `roll_zone`.
    pub(super) fn abandon(&mut self, roll_zone: &mut Option<RollZone>) {
        self.drag = None;
        self.zone_drag = None;
        self.zone_resize = None;
        self.length_drag = None;
        self.bar_drag = None;
        self.gauge = None;
        if let Some(moving) = self.zone_move.take() {
            *roll_zone = Some(moving.zone());
        }
    }
}

/// Rows a notch of the wheel scrolls.
const WHEEL_ROWS: i32 = 3;

impl Session {
    // ─── State ───────────────────────────────────────────────────────────────

    /// The piano roll is shown (the kit editor opens over it).
    pub fn piano_roll_open(&self) -> bool {
        self.main_editor() == MainEditor::PianoRoll
    }

    /// F4, View > Piano roll: the piano roll in the place of the grid, or
    /// back; it opens centered on the track's pitch, with nothing selected.
    pub fn toggle_piano_roll(&mut self) {
        let open = self.workspace == Workspace::PianoRoll;
        self.set_workspace(if open { Workspace::Grid } else { Workspace::PianoRoll });
        self.roll.top = None;
        self.clear_roll_marks();
    }

    /// No zone, no selected note, no cursor and no gauge in the roll.
    fn clear_roll_marks(&mut self) {
        self.selection.roll_zone = None;
        self.selection.selected = None;
        self.roll.cursor = None;
        self.roll.zone_anchor = None;
        self.roll.gauge = None;
    }

    pub(super) fn roll_layout(&self, size: (i32, i32, Scale)) -> RollLayout {
        let body = self.body(size);
        let steps_per_beat =
            self.editor_track().and_then(|t| self.track(t)).map_or(DEFAULT_STEPS_PER_BEAT, Track::steps_per_beat);
        RollLayout::new(
            body.main_w,
            body.editor_h,
            size.2,
            self.status.len(),
            (steps_per_beat, self.roll_shown_beats()),
            self.chrome.lane_height,
        )
    }

    /// The beats across the grid: four, or as many as the scroll bar zoomed to
    /// (without a pattern, a pattern of one beat).
    pub(super) fn roll_shown_beats(&self) -> i32 {
        self.roll.window.shown(BEATS_PER_PAGE, self.pattern().map_or(1, |p| p.beat_count()))
    }

    /// The step playing on the roll's track, while the pattern plays (alone
    /// or in a song's clip).
    pub(super) fn roll_playhead(&self) -> Option<i64> {
        let track = self.track(self.editor_track()?)?;
        let tick = self.shown_pattern_tick()?;
        Some(tick_to_step(i64::try_from(tick).ok()?, track.steps_per_beat()))
    }

    /// The tick the pattern shown is at, while it plays (alone or in a song's clip).
    pub(super) fn shown_pattern_tick(&self) -> Option<u64> {
        if self.playback.plays(Mode::Pattern(self.pattern_index)) {
            return self.playback.pattern_tick().map(u64::from);
        }
        self.song_clip_playing().filter(|clip| clip.pattern_index == self.pattern_index).map(|clip| clip.local_tick)
    }

    /// What the piano roll shows.
    pub(super) fn roll_view(&self, layout: &RollLayout) -> Option<RollView<'_>> {
        self.roll_view_of(layout, self.pattern()?)
    }

    /// The same of `pattern`, the pattern shown or the one a drag would leave.
    pub(super) fn roll_view_of<'a>(&'a self, layout: &RollLayout, pattern: &'a Pattern) -> Option<RollView<'a>> {
        let t = self.editor_track()?;
        let track = pattern.tracks.get(t)?;
        let playhead = self.roll_playhead();
        let mut view = RollView {
            track,
            color: TrackColor::of(&track.name).color(),
            beat_count: pattern.beat_count(),
            first_beat: self.roll.window.first(),
            shown_beats: self.roll_shown_beats(),
            top_row: self.roll.top.map_or_else(
                || layout.centered_top(piano_roll::pitch_row(track.transpose)),
                |top| layout.clamp_top(top),
            ),
            selected: self.selection.selected.filter(|&(st, _)| st == t).map(|(_, n)| n),
            cursor: self.roll_cursor(),
            playhead,
            played_tick: self.shown_pattern_tick().and_then(|tick| u32::try_from(tick).ok()).unwrap_or(0),
            subs: Vec::new(),
            zone: self.roll_zone().map(|zone| roll_span(&zone, track)),
            ruler_marks: self.ruler_marks(),
            lane: usize::from(self.editors.lane),
            lane_lfo: self.lane_lfo(),
        };
        let span = SpanResolver::new(track);
        let mut rng = Rng::new(1);
        view.subs = track.notes.iter().map(|n| sub_positions(n, track, view.total_steps(), &span, &mut rng)).collect();
        Some(view)
    }

    /// The header's track list (which track the roll shows).
    pub(super) fn roll_items(&self, layout: &mut session_panel::PanelLayout, size: (i32, i32, Scale)) {
        let Some(pattern) = self.pattern().filter(|p| !p.tracks.is_empty()) else { return };
        let roll = self.roll_layout(size);
        let s = size.2;
        let x = roll.title.x + text_width(piano_roll::TITLE, s) + 16 * s;
        let rect = Rect::new(x, roll.title.y - 2 * s, 140 * s, 12 * s);
        let labels = pattern.tracks.iter().map(|t| t.name.clone()).collect();
        let values = (0..pattern.tracks.len()).map(|i| i.to_string()).collect();
        let selected = self.editor_track().unwrap_or(0);
        layout.items.push(Item::new(Some(Id::RollTrack), rect, Kind::Select { values, labels, selected }).in_look());
        if roll.lane.h > 0 {
            layout.items.push(Item::new(Some(Id::LaneList), roll.lane_select_rect(), self.lane_kind()).in_look());
        }
    }

    /// The header's track list: show track `t`.
    pub(super) fn select_roll_track(&mut self, t: usize) {
        if self.track(t).is_none() {
            return;
        }
        self.selection.cursor = Some(StepAt { track: t, beat: 0, step: 0 });
        self.selection.note_focus = Some(NoteFocus::Track(t));
        self.roll.top = None;
        self.clear_roll_marks();
    }

    /// The note of track `t` at `step` on `row`.
    pub(super) fn roll_note_at(&self, t: usize, step: i64, row: i32) -> Option<usize> {
        let track = self.track(t)?;
        let steps_per_beat = track.steps_per_beat();
        // By row, as the note is drawn: a fractional pitch is on the row it rounds to.
        track
            .notes
            .iter()
            .position(|n| absolute_step(n.beat, n.step, steps_per_beat) == step && note_row(n, track) == row)
    }

    /// The pitch a row has on track `t`, relative to the track.
    pub(super) fn roll_pitch(&self, t: usize, row: i32) -> f64 {
        f64::from(piano_roll::row_midi(row)) - MIDDLE_C - self.track_transpose(t)
    }

    /// The transposition of track `t`, in semitones (0 without the track).
    pub(super) fn track_transpose(&self, t: usize) -> f64 {
        self.track(t).map_or(0.0, |track| track.transpose)
    }

    pub(super) fn roll_beat(&self, t: usize, step: i64) -> (i32, i32) {
        let steps_per_beat = self.track(t).map_or(DEFAULT_STEPS_PER_BEAT, Track::steps_per_beat);
        let (_, in_beat) = step_to_beat(step, steps_per_beat);
        (beat_of_step(step, steps_per_beat), i32::try_from(in_beat).unwrap_or(0))
    }

    /// Select note `n` of track `t`, the cursor on it.
    pub(super) fn roll_select(&mut self, t: usize, n: usize) {
        self.selection.selected = Some((t, n));
        self.roll_follow();
    }

    /// The steps of the pattern, on a track of `steps_per_beat` steps per beat
    /// (without a pattern, those of a new one).
    pub(super) fn roll_step_count(&self, steps_per_beat: i32) -> i64 {
        i64::from(self.pattern().map_or(DEFAULT_BEAT_COUNT, Pattern::beat_count)) * i64::from(steps_per_beat)
    }

    /// The keyboard cursor (step, row), kept inside the pattern: another one,
    /// shorter, may be shown since it was put, or a track of other steps.
    pub(super) fn roll_cursor(&self) -> Option<(i64, i32)> {
        let (step, row) = self.roll.cursor?;
        let steps_per_beat = self.track(self.editor_track()?)?.steps_per_beat();
        Some((step.min(self.roll_step_count(steps_per_beat) - 1), row))
    }

    /// The cursor and the page on the selected note (it follows its
    /// transposition and its moves in time).
    pub(super) fn roll_follow(&mut self) {
        let Some((t, n)) = self.selection.selected else { return };
        let Some(track) = self.track(t) else { return };
        let Some(note) = track.notes.get(n) else { return };
        let steps_per_beat = track.steps_per_beat();
        let step = absolute_step(note.beat, note.step, steps_per_beat);
        let row = note_row(note, track);
        self.roll.cursor = Some((step, row));
        self.roll_reveal(step, steps_per_beat);
    }

    /// The keyboard cursor on `step`, in sight, on the row it is on (the middle one without a cursor).
    pub(super) fn roll_cursor_to(&mut self, step: i64) {
        let row = self.roll_cursor().map_or(ROLL_KEY_COUNT / 2, |(_, row)| row);
        self.roll.cursor = Some((step, row));
        if let Some(steps_per_beat) = self.editor_track().and_then(|t| self.track(t)).map(Track::steps_per_beat) {
            self.roll_reveal(step, steps_per_beat);
        }
    }

    /// Bring `step` of a track of `steps_per_beat` steps per beat in sight.
    fn roll_reveal(&mut self, step: i64, steps_per_beat: i32) {
        self.roll.window.reveal(self.roll_shown_beats(), beat_of_step(step, steps_per_beat));
    }

    /// Add a note at `step`, `row` and select it.
    pub(super) fn roll_add(&mut self, t: usize, step: i64, row: i32) -> Option<usize> {
        let (beat, beat_step) = self.roll_beat(t, step);
        let n = self.editor.add_note(self.pattern_index, t, beat, beat_step, self.roll_pitch(t, row))?;
        self.selection.selected = Some((t, n));
        self.roll.cursor = Some((step, row));
        // The click that adds a note is not the first of a double-click on it.
        self.roll.last_note_click.forget();
        self.edited();
        Some(n)
    }

    /// Delete note `n` of track `t`.
    pub(super) fn roll_delete_note(&mut self, t: usize, n: usize) -> bool {
        let deleted = self.editor.delete_note(self.pattern_index, t, n);
        if deleted {
            if self.selection.selected == Some((t, n)) {
                self.selection.selected = None;
            } else if let Some((st, sn)) = self.selection.selected
                && st == t
                && sn > n
            {
                self.selection.selected = Some((st, sn - 1));
            }
            self.edited();
        }
        deleted
    }

    // ─── The mouse ───────────────────────────────────────────────────────────

    /// A press on the piano roll; whether it was its.
    pub fn roll_click(&mut self, size: (i32, i32, Scale), x: i32, y: i32, button: Button) -> bool {
        let layout = self.roll_layout(size);
        let Some(view) = self.roll_view(&layout) else { return false };
        let Some(spot) = layout.spot_at(&view, x, y) else { return false };
        // A note drawn out covers the cells after its own: the note under the pointer first.
        let drawn = layout.note_at(&view, x, y);
        let Some(t) = self.editor_track() else { return false };
        match (spot, button) {
            (RollSpot::Ruler, Button::Left) => return self.press_pattern_ruler(size, x, y),
            (RollSpot::Ruler, Button::Right) => return self.pattern_ruler_menu(size, x, y),
            _ => {}
        }
        // Read while the view is at hand: the view borrows the session.
        let bar = match spot {
            RollSpot::ScrollBar(edge) => Some((bar_hold(&layout, &view, edge), bar_at(&layout, &view, x))),
            _ => None,
        };
        self.roll.gauge = None;
        // The zone's grips reach past the cells: before what is under them.
        if button == Button::Left && self.roll_grip_press(size, x, y) {
            return true;
        }
        // The note pressed, and the part of it pressed.
        let pressed = match spot {
            RollSpot::Cell { step, row } => {
                drawn.or_else(|| self.roll_note_at(t, step, row).map(|n| (n, NoteGrip::Body)))
            }
            _ => None,
        };
        // A press on a note of the zone may drag it: the zone stays.
        let on_zone_note = button == Button::Left
            && pressed.is_some_and(|(n, grip)| {
                grip == NoteGrip::Body && self.roll_zone().is_some_and(|z| self.roll_zone_holds_note(&z, n))
            });
        if matches!(spot, RollSpot::Cell { .. }) && !on_zone_note {
            self.selection.roll_zone = None;
        }
        match (spot, button) {
            (RollSpot::ScrollBar(_), Button::Left) => {
                if let Some((hold, at)) = bar {
                    self.roll.bar_drag = Some(hold);
                    self.roll_bar_held(at);
                }
            }
            (RollSpot::Key(midi), Button::Left) => self.roll_play_key(t, midi),
            (RollSpot::Key(midi), Button::Right) => self.roll_key_menu(t, midi, x, y),
            (RollSpot::Cell { step, row }, Button::Left) => {
                match pressed {
                    // A press on the right edge of a note draws it out.
                    Some((n, NoteGrip::RightEdge)) => self.roll_length_press(t, n, x, layout.cell),
                    // A press on a note: a drag, or a click when it does not move.
                    Some((n, NoteGrip::Body)) => {
                        if !self.roll_zone_move_press(n, (step, row), (x, y)) {
                            self.roll_note_press(t, n, (x, y), (layout.cell, layout.row));
                        }
                    }
                    // A press on an empty cell: a click adds a note, a drag draws a zone.
                    None => self.roll_zone_press(step, row, (x, y), true),
                }
            }
            (RollSpot::Cell { step, row }, Button::Right) => self.roll_grid_menu(t, step, row, x, y),
            (RollSpot::LaneEdge, Button::Left) => return self.roll_lane_resize_press(size, x, y),
            (RollSpot::Lane(_), Button::Left) => return self.roll_lane_press(size, x, y),
            (RollSpot::Lane(_), Button::Right) => return self.roll_lane_menu(size, x, y),
            _ => return false,
        }
        true
    }

    /// The mouse moved while a note is pressed; whether to redraw.
    pub fn roll_drag_move(&mut self, x: i32, y: i32) -> bool {
        if self.roll.length_drag.is_some() {
            return self.roll_length_move(x);
        }
        self.roll_note_move(x, y)
    }

    /// The press ended: a press that did not drag is a click on its note
    /// (`session_roll_move.rs`).
    pub(super) fn roll_release(&mut self) {
        self.roll.bar_drag = None;
        self.roll.zone_resize = None;
        self.roll_zone_release();
        self.roll_zone_move_release();
        if self.roll.length_drag.take().is_some() {
            self.roll.gauge = None;
            return;
        }
        self.roll_note_release();
    }

    /// The wheel over the piano roll: the keyboard; Ctrl zooms the beats
    /// around the pointer, Shift scrolls them; whether it was its.
    pub fn roll_wheel(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32), lines: isize, mode: WheelMode) -> bool {
        let layout = self.roll_layout(size);
        if self.workspace != Workspace::PianoRoll
            || lines == 0
            || !(layout.grid.contains(x, y) || layout.keys.contains(x, y) || layout.bar.contains(x, y))
        {
            return false;
        }
        let Some(view) = self.roll_view(&layout) else { return false };
        let shown = (layout.shown(&view) as i32, view.beat_count);
        match mode {
            WheelMode::Zoom => {
                let bar = (layout.bar.x, layout.bar.w);
                self.roll.window.zoom_at(lines, shown, (layout.beat_under(&view, x), x), bar);
            }
            WheelMode::Scroll => self.roll.window.scroll_by(lines, shown.0, shown.1),
            WheelMode::Plain => {
                self.roll.top = Some(layout.clamp_top(view.top_row + i32::try_from(lines).unwrap_or(0) * WHEEL_ROWS))
            }
        }
        true
    }

    /// The note under the mouse, for its tooltip; whether it changed.
    pub fn roll_hover(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let hover = (self.workspace == Workspace::PianoRoll && self.roll.drag.is_none())
            .then(|| {
                let layout = self.roll_layout(size);
                let view = self.roll_view(&layout)?;
                (0..view.track.notes.len()).find(|&n| layout.note_rect(&view, n).is_some_and(|r| r.contains(x, y)))
            })
            .flatten();
        let changed = hover != self.roll.hover;
        self.roll.hover = hover;
        changed
    }

    /// The bubble over a note: the drag's value (the gauge), else the hovered
    /// note's tooltip.
    pub(super) fn draw_roll_tooltip(&self, canvas: &mut Canvas, size: (i32, i32, Scale)) {
        if self.chrome.is_covered() {
            return;
        }
        let layout = self.roll_layout(size);
        let Some(view) = self.roll_view(&layout) else { return };
        let (n, text) = match (&self.roll.gauge, self.selection.selected, self.roll.hover) {
            (Some(gauge), Some((_, n)), _) => (n, gauge.clone()),
            (None, _, Some(n)) => match view.track.notes.get(n) {
                Some(note) => (n, editors::note_tooltip(note, view.track.transpose)),
                None => return,
            },
            _ => return,
        };
        if let Some(rect) = layout.note_rect(&view, n) {
            self.draw_tip(canvas, &[text], rect, size.2);
        }
    }

    /// What the gauge shows over note `n` while its pitch changes.
    pub(super) fn pitch_gauge(&self, t: usize, n: usize) -> String {
        let Some(track) = self.track(t) else { return String::new() };
        let Some(note) = track.notes.get(n) else { return String::new() };
        let midi = (MIDDLE_C + track.transpose + note.pitch).round() as i32;
        format!("pitch {}", key_name(midi))
    }

    /// A key clicked: play that pitch on the track.
    fn roll_play_key(&mut self, t: usize, midi: i32) {
        let note = Note { pitch: f64::from(midi) - MIDDLE_C - self.track_transpose(t), ..Note::default() };
        if let Some(controller) = self.playback.controller_mut() {
            controller.preview_notes(self.editor.library(), self.pattern_index, t, &[note]);
        }
        self.message = key_name(midi);
    }

    // ─── The keyboard ────────────────────────────────────────────────────────

    /// Alt+arrow: the selected note's pitch (↑↓) or its time (←→).
    pub fn roll_nudge(&mut self, direction: Move) {
        let Some(t) = self.editor_track() else { return };
        if self.selection.selected.is_none_or(|(st, _)| st != t) {
            self.message = "no note selected".into();
            return;
        }
        self.nudge(direction);
        self.roll_follow();
        let pitch = matches!(direction, Move::Up | Move::Down);
        if let Some((_, n)) = self.selection.selected {
            self.roll.gauge = pitch.then(|| self.pitch_gauge(t, n));
        }
    }

    /// An arrow: the cursor, wrapping, the page following.
    pub fn roll_move_cursor(&mut self, direction: Move) {
        let Some(t) = self.editor_track() else { return };
        self.roll.zone_anchor = None;
        self.roll.gauge = None;
        let Some(steps_per_beat) = self.track(t).map(Track::steps_per_beat) else { return };
        let total = self.roll_step_count(steps_per_beat);
        let page_start = i64::from(self.roll.window.first() * steps_per_beat);
        let middle = ROLL_KEY_COUNT - 1 - ROLL_KEY_COUNT / 2;
        // Without a cursor, every arrow moves from the page's start, in the
        // middle of the keyboard.
        let (s, r) = self.roll_cursor().unwrap_or((page_start, middle));
        let (step, row) = match direction {
            Move::Left => ((s - 1).rem_euclid(total), r),
            Move::Right => ((s + 1).rem_euclid(total), r),
            Move::Up => (s, (r + 1).rem_euclid(ROLL_KEY_COUNT)),
            Move::Down => (s, (r - 1).rem_euclid(ROLL_KEY_COUNT)),
        };
        self.roll.cursor = Some((step, row));
        // The page follows, the note there is selected.
        self.roll_reveal(step, steps_per_beat);
        self.selection.selected = self.roll_note_at(t, step, row).map(|n| (t, n));
        self.roll_show_row(row);
        let (beat, beat_step) = self.roll_beat(t, step);
        self.message = format!("{} {}", beat_label(beat, beat_step), key_name(piano_roll::row_midi(row)));
    }

    /// Scroll so that `row` is on screen.
    fn roll_show_row(&mut self, row: i32) {
        let layout = self.roll_layout(self.chrome.panel_size);
        let Some(top) = self.roll_view(&layout).map(|v| v.top_row) else { return };
        let rows = layout.visible_rows();
        if row > top {
            self.roll.top = Some(layout.clamp_top(row));
        } else if row <= top - rows {
            self.roll.top = Some(layout.clamp_top(row + rows - 1));
        }
    }

    /// Enter: at the cursor, add a note, select the one there, or delete it
    /// when it is selected.
    pub fn roll_enter(&mut self) {
        let (Some(t), Some((step, row))) = (self.editor_track(), self.roll_cursor()) else { return };
        match self.roll_note_at(t, step, row) {
            Some(n) if self.selection.selected == Some((t, n)) => {
                self.roll_delete_note(t, n);
            }
            Some(n) => self.selection.selected = Some((t, n)),
            None => {
                self.roll_add(t, step, row);
            }
        }
    }

    /// Esc: no zone, no selection and no cursor, else back to the grid.
    pub fn roll_escape(&mut self) {
        if self.selection.selected.is_some() || self.roll.cursor.is_some() || self.selection.roll_zone.is_some() {
            self.clear_roll_marks();
        } else {
            self.toggle_piano_roll();
        }
    }

    /// Delete: the zone's notes, else the selected note.
    pub fn roll_delete(&mut self) {
        if let Some(zone) = self.roll_zone() {
            self.undoable(|s| s.roll_delete_zone(&zone));
        } else if let Some((t, n)) = self.selection.selected {
            self.roll_delete_note(t, n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay_key::OverlayKey;
    use ordrumbox_core::Library;

    use crate::test_support::{SIZE, choose};

    fn session() -> Session {
        session_with_pitch(3.0)
    }

    /// The test session, BASS's note at `pitch`.
    fn session_with_pitch(pitch: f64) -> Session {
        let (library, _) = Library::parse(&format!(
            r#"{{"patterns":[{{"name":"p","beatCount":8,"tracks":[{{"name":"KICK","notes":[{{}}]}},
                {{"name":"BASS","pitch":-12,"beatCount":8,"notes":[{{"beat":1,"pitch":{pitch}}}]}}]}}]}}"#
        ))
        .unwrap();
        let mut session = Session::for_tests(library);
        session.set_size(SIZE);
        session.select_roll_track(1);
        session.toggle_piano_roll();
        session
    }

    /// The middle of the cell at `step`, `row`.
    fn cell(s: &Session, step: i64, row: i32) -> (i32, i32) {
        let layout = s.roll_layout(SIZE);
        let view = s.roll_view(&layout).unwrap();
        let (start, _) = view.page_steps();
        let x = layout.grid.x + (step - start) as i32 * layout.cell + layout.cell / 2;
        let y = layout.grid.y + (view.top_row - row) * layout.row + layout.row / 2;
        (x, y)
    }

    fn notes(s: &Session) -> Vec<(i32, i32, f64, f64)> {
        s.track(1).unwrap().notes.iter().map(|n| (n.beat, n.step, n.pitch, n.velocity)).collect()
    }

    #[test]
    fn clicks_add_and_select() {
        let mut s = session();
        // BASS's note: beat 1 (step 4), pitch 3 on a track an octave down: MIDI 51, row 39.
        let (x, y) = cell(&s, 4, 39);
        assert!(s.roll_click(SIZE, x, y, Button::Left));
        s.mouse_up();
        assert_eq!(s.selection.selected, Some((1, 0)));
        // An empty cell: a note there, selected.
        let (x, y) = cell(&s, 6, 41);
        s.roll_click(SIZE, x, y, Button::Left);
        assert_eq!(notes(&s).len(), 1, "a note is added once the click is over");
        s.mouse_up();
        assert_eq!(notes(&s)[1], (1, 2, 5.0, 0.8));
        assert_eq!(s.selection.selected, Some((1, 1)));
        // A click right after, on the note just added: it stays, selected.
        s.mouse_up();
        s.roll_click(SIZE, x, y, Button::Left);
        s.mouse_up();
        assert_eq!((notes(&s).len(), s.selection.selected), (2, Some((1, 1))));
    }

    #[test]
    fn a_fractional_pitch_is_found_on_its_row() {
        let mut s = session_with_pitch(3.4);
        // Drawn on row 39 (MIDI 51.4 rounds to 51): a click there selects it, adds nothing.
        let (x, y) = cell(&s, 4, 39);
        s.roll_click(SIZE, x, y, Button::Left);
        s.mouse_up();
        assert_eq!((notes(&s).len(), s.selection.selected), (1, Some((1, 0))));
    }

    #[test]
    fn keys_move_the_cursor_and_edit() {
        let mut s = session();
        s.roll_move_cursor(Move::Right);
        assert_eq!(s.roll.cursor, Some((1, ROLL_KEY_COUNT - 1 - ROLL_KEY_COUNT / 2)));
        s.roll_enter();
        assert_eq!(notes(&s).len(), 2);
        s.roll_nudge(Move::Up);
        assert_eq!(notes(&s)[1].2, 13.0, "Alt+Up: a semitone up");
        s.roll_nudge(Move::Right);
        assert_eq!(notes(&s)[1], (0, 2, 13.0, 0.8), "Alt+Right: one step later");
        s.roll_delete();
        assert_eq!(notes(&s).len(), 1);
        // Left from step 0 wraps to the last step, on page 2.
        s.roll.cursor = Some((0, 40));
        s.roll_move_cursor(Move::Left);
        assert_eq!((s.roll.cursor, s.roll.window.first()), (Some((31, 40)), 4));
    }

    #[test]
    fn up_and_down_without_a_cursor_start_from_the_middle_of_the_keyboard() {
        let middle = ROLL_KEY_COUNT - 1 - ROLL_KEY_COUNT / 2;
        let mut s = session();
        s.roll_move_cursor(Move::Up);
        assert_eq!(s.roll.cursor, Some((0, middle + 1)), "a key above the middle, not the lowest");
        let mut s = session();
        s.roll_move_cursor(Move::Down);
        assert_eq!(s.roll.cursor, Some((0, middle - 1)), "a key below the middle, not the highest");
    }

    #[test]
    fn menus_write_chords_and_progressions() {
        let mut s = session();
        let (x, y) = cell(&s, 0, 36);
        s.roll_click(SIZE, x, y, Button::Right);
        s.pick_labelled("Add chord >");
        s.pick_labelled("major");
        assert_eq!(&notes(&s)[1..], [(0, 0, 0.0, 0.8), (0, 0, 4.0, 0.8), (0, 0, 7.0, 0.8)]);
        assert_eq!(s.message, "added major chord (3 notes) on BASS at beat 1.1");
        s.roll_click(SIZE, x, y, Button::Right);
        s.pick_labelled("Add chord >");
        s.pick_labelled("major");
        assert_eq!(s.message, "chord already present");
        // The keyboard at C3 (the track's 0): I-V-vi-IV over 8 beats.
        let layout = s.roll_layout(SIZE);
        s.roll_click(SIZE, layout.keys.x + 4, y, Button::Right);
        choose(&mut s, 1);
        let pitches: Vec<(i32, f64)> = notes(&s).iter().map(|n| (n.0, n.2)).collect();
        assert_eq!(pitches, [(0, 0.0), (0, 4.0), (0, 7.0), (4, 7.0), (4, 11.0), (4, 14.0)]);
        // The next one is the next progression.
        s.roll_click(SIZE, layout.keys.x + 4, y, Button::Right);
        assert!(s.chrome.widgets.dropdown().unwrap().title().unwrap().ends_with("I-vi-IV-V"));
        choose(&mut s, 0); // Clear all
        s.overlay_key(OverlayKey::Enter);
        assert!(notes(&s).is_empty());
    }
}
