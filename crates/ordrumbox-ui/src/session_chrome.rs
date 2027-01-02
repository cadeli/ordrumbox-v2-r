//! What the window shows around the library, and nothing else reads: the
//! open menu and overlay, the widgets the mouse and keyboard hold, the grid
//! page, the panels shown, the VU levels. Undo, saving and playback never
//! touch it.

use crate::gesture::LastClick;
use crate::shown_part::ShownPart;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::session_overlay::Overlay;
use super::{
    menu, session_chords, session_grid, session_grid_cell, session_lane, session_perform_hold, session_roll_lane,
    session_spin, session_stage, session_zone, session_zoom,
};
use crate::lfo_popup::LfoPopup;
use crate::meter;
use crate::panel::{Dropdown, Entry, Id};
use crate::scale::Scale;
use crate::theme;

/// A drag in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Drag {
    /// The control dragged.
    pub(super) id: Id,
    /// Its range and step.
    pub(super) spec: crate::control::Spec,
    /// Its value when the drag started.
    pub(super) start: f64,
    /// Where the pointer pressed it.
    pub(super) x: i32,
    pub(super) y: i32,
    /// A slider's bar (left, width), or a fader's groove (top, height),
    /// when it follows the mouse.
    pub(super) bar: Option<(i32, i32)>,
}

/// What the mouse and the keyboard hold among the widgets of every panel.
#[derive(Debug, Default)]
pub(super) struct Widgets {
    /// The widget with the keyboard focus.
    pub(super) focus: Option<Id>,
    /// A knob or slider being dragged.
    pub(super) drag: Option<Drag>,
    /// A spin held by its screen.
    pub(super) spin_drag: Option<session_spin::SpinDrag>,
    /// The drop-down list or the text entry open over the panels.
    popup: Option<Popup>,
    /// The popup of a setting's LFO, under those.
    pub(super) lfo_popup: Option<LfoPopup>,
    /// The mouse over the UI, at its last move or press.
    pub(super) pointer: (i32, i32),
    /// The mouse in the window, there too when a list takes it: where a text entry opens.
    pub(super) window_pointer: (i32, i32),
    /// The part of the UI the window shows, beside which a list opens.
    pub(super) part: ShownPart,
    /// Last click on a widget, for double-clicks.
    pub(super) last_click: LastClick<Id>,
    /// A control's value copied from its right-click menu, to paste on
    /// another whose range holds it.
    pub(super) copied_value: Option<f64>,
    /// Perform's controls held by the mouse or by their key.
    pub(super) perform_holds: Vec<session_perform_hold::PerformHold>,
}

/// What opens over the panels, one at a time: a drop-down list (a menu
/// among them) or a text entry.
#[derive(Debug)]
enum Popup {
    Dropdown(Dropdown),
    Entry(Entry),
}

impl Widgets {
    /// Whether a control is held by the mouse: a knob, a slider, a spin.
    pub(super) const fn is_held(&self) -> bool {
        self.drag.is_some() || self.spin_drag.is_some()
    }

    /// The drop-down list open.
    pub(super) const fn dropdown(&self) -> Option<&Dropdown> {
        match &self.popup {
            Some(Popup::Dropdown(dropdown)) => Some(dropdown),
            _ => None,
        }
    }

    pub(super) const fn dropdown_mut(&mut self) -> Option<&mut Dropdown> {
        match &mut self.popup {
            Some(Popup::Dropdown(dropdown)) => Some(dropdown),
            _ => None,
        }
    }

    /// The text entry open.
    pub(super) const fn entry(&self) -> Option<&Entry> {
        match &self.popup {
            Some(Popup::Entry(entry)) => Some(entry),
            _ => None,
        }
    }

    pub(super) const fn entry_mut(&mut self) -> Option<&mut Entry> {
        match &mut self.popup {
            Some(Popup::Entry(entry)) => Some(entry),
            _ => None,
        }
    }

    /// `dropdown` open, in place of any other popup, where the window shows
    /// what it is for; a submenu is beside its menu, already in the window.
    pub(super) fn open_dropdown(&mut self, dropdown: Dropdown) {
        let is_submenu = dropdown.parent().is_some();
        self.show_dropdown(if is_submenu { dropdown } else { dropdown.shown_in(&self.part) });
    }

    /// `dropdown` open, placed in the window already.
    pub(super) fn show_dropdown(&mut self, dropdown: Dropdown) {
        self.popup = Some(Popup::Dropdown(dropdown));
    }

    /// `entry` open, in place of any other popup.
    pub(super) fn open_entry(&mut self, entry: Entry) {
        self.popup = Some(Popup::Entry(entry));
    }

    /// The drop-down list, closed; an entry stays open.
    pub(super) fn take_dropdown(&mut self) -> Option<Dropdown> {
        match self.popup.take() {
            Some(Popup::Dropdown(dropdown)) => Some(dropdown),
            other => {
                self.popup = other;
                None
            }
        }
    }

    /// The text entry, closed; a drop-down list stays open.
    pub(super) fn take_entry(&mut self) -> Option<Entry> {
        match self.popup.take() {
            Some(Popup::Entry(entry)) => Some(entry),
            other => {
                self.popup = other;
                None
            }
        }
    }

    /// The drop-down list closed; an entry stays open.
    pub(super) fn close_dropdown(&mut self) {
        if matches!(self.popup, Some(Popup::Dropdown(_))) {
            self.popup = None;
        }
    }

    /// The text entry closed, what it holds left; a drop-down list stays open.
    pub(super) fn close_entry(&mut self) {
        if matches!(self.popup, Some(Popup::Entry(_))) {
            self.popup = None;
        }
    }

    /// Back to the menu above the one open, or none (Escape, Left).
    pub(super) fn dropdown_back(&mut self) {
        if let Some(above) = self.take_dropdown().and_then(Dropdown::back) {
            self.show_dropdown(above);
        }
    }

    /// Something is typed, which closing would lose: an entry is open, or a
    /// number begun in the LFO popup.
    pub(super) fn is_typing(&self) -> bool {
        self.entry().is_some() || self.lfo_popup.as_ref().is_some_and(|popup| popup.typed().is_some())
    }

    /// A drop-down list, an entry or the LFO popup is open.
    pub(super) const fn is_popup_open(&self) -> bool {
        self.popup.is_some() || self.lfo_popup.is_some()
    }

    /// No drop-down list, entry or LFO popup open.
    pub(super) fn close_popup(&mut self) {
        self.popup = None;
        self.lfo_popup = None;
    }
}

/// What the mouse holds on the grid or on the stage, from a press to its release: one
/// thing at a time.
#[derive(Debug, Clone, Copy)]
pub(super) enum GridHold {
    /// A track's name, that may be dragged to another row.
    Track(session_grid::TrackDrag),
    /// A step pressed (empty, or Shift+pressed), that may be dragged into a zone.
    Zone(session_zone::ZoneDrag),
    /// A note or a grip of the zone, pressed.
    Cell(session_grid_cell::CellDrag),
    /// The grid's vertical scroll bar, beside the tracks (the rows).
    Rows,
    /// The lane under the grid, pressed and painted.
    Lane(session_lane::LaneDrag),
    /// The lane under the piano roll, pressed and painted.
    RollLane(session_roll_lane::RollLaneDrag),
    /// The lane's top edge: where, and how tall the lane was.
    LaneResize(session_lane::LaneResize),
    /// The grid's horizontal scroll bar, under the tracks (the beats).
    Bar(crate::view::BarHold),
    /// A track on the stage, or its halo or its ghosts.
    Stage(session_stage::StageDrag),
    /// A chord of the wheel, dragged from the track editor onto a step.
    Chord(session_chords::ChordDrag),
    /// JAM's surface.
    Surface(super::session_jam::SurfaceHold),
}

/// A panel the window shows or folds around the main view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EditorPane {
    /// The track editor, on the right.
    Track,
    /// The same beside the song panel, folded until asked for: it does not
    /// act on the arrangement.
    SongTrack,
    /// The note editor, under the grid and the piano roll.
    Note,
}

/// Which panels the window shows around the main view.
#[derive(Debug, Clone, Copy)]
pub(super) struct Panes {
    is_track_editor_shown: bool,
    is_song_track_editor_shown: bool,
    is_note_editor_shown: bool,
}

impl Default for Panes {
    fn default() -> Self {
        Self { is_track_editor_shown: true, is_song_track_editor_shown: false, is_note_editor_shown: true }
    }
}

impl Panes {
    const fn shown_mut(&mut self, pane: EditorPane) -> &mut bool {
        match pane {
            EditorPane::Track => &mut self.is_track_editor_shown,
            EditorPane::SongTrack => &mut self.is_song_track_editor_shown,
            EditorPane::Note => &mut self.is_note_editor_shown,
        }
    }

    /// Whether `pane` is shown.
    pub(super) const fn is_shown(self, pane: EditorPane) -> bool {
        match pane {
            EditorPane::Track => self.is_track_editor_shown,
            EditorPane::SongTrack => self.is_song_track_editor_shown,
            EditorPane::Note => self.is_note_editor_shown,
        }
    }

    /// `pane` folded if shown, else shown.
    pub(super) const fn toggle(&mut self, pane: EditorPane) {
        let shown = self.shown_mut(pane);
        *shown = !*shown;
    }

    /// `pane` shown.
    pub(super) const fn show(&mut self, pane: EditorPane) {
        *self.shown_mut(pane) = true;
    }

    /// The compact view: the grid alone, the track editor and the note
    /// editor folded away.
    pub(super) const fn fold_editors(&mut self) {
        self.is_track_editor_shown = false;
        self.is_song_track_editor_shown = false;
        self.is_note_editor_shown = false;
    }

    /// The simple view, folded; again, both editors shown.
    const fn toggle_simple_view(&mut self) {
        if self.is_track_editor_shown || self.is_note_editor_shown {
            self.fold_editors();
        } else {
            self.is_track_editor_shown = true;
            self.is_note_editor_shown = true;
        }
    }
}

/// A VU level below this is silence.
const LEVEL_FLOOR: f32 = 0.001;

/// The session's presentation state.
#[derive(Debug)]
pub(super) struct Chrome {
    /// The open menu, if any.
    pub(super) menu: Option<menu::Open>,
    /// A panel over everything: the file picker, the key list, about.
    pub(super) overlay: Option<Overlay>,
    /// Folder the file picker last picked in.
    pub(super) last_dir: Option<PathBuf>,
    /// The loops of the pattern File > Export pattern as WAV or as MIDI writes, from 1.
    pub(super) export_loop_count: u32,
    /// What the mouse and the keyboard hold among the widgets.
    pub(super) widgets: Widgets,
    /// What of the grid is under the mouse, for its tooltip: a step (its
    /// note's) or a track's name (the track's).
    pub(super) hover: Option<crate::view::Spot>,
    /// What the help line says for what is under the pointer (`session_hints.rs`); `None`: the view's keys.
    pub(super) hint: Option<&'static str>,
    /// The control of a panel under the mouse that has a tooltip, and where it is.
    pub(super) control_hover: Option<(Id, crate::rect::Rect)>,
    /// What the mouse holds on the grid.
    pub(super) grid_hold: Option<GridHold>,
    /// The last press on a track's name and when: a second one soon after opens the piano roll.
    pub(super) last_name_press: LastClick<usize>,
    /// The stage's MIDI button is lit: a control clicked is bound, not played.
    pub(super) learn: Option<super::session_jam_learn::Learn>,
    /// The pedals are over the view (`session_pedals.rs`).
    pub(super) has_pedals: bool,
    /// The last press on the stage and when: a second one mutes the track, or closes its send.
    pub(super) last_stage_press: LastClick<(usize, crate::stage_view::Grip)>,
    /// The lane's height set by dragging its top edge, in scale units;
    /// `None`: automatic.
    pub(super) lane_height: Option<i32>,
    /// The UI's size and scale at the last mouse or key event on the widgets.
    pub(super) panel_size: (i32, i32, Scale),
    /// The window's size when it is told apart from the UI's: a smaller one scrolls.
    window: Option<(i32, i32)>,
    /// The beats of the pattern the grid shows.
    pub(super) beat_window: crate::view::BeatWindow,
    /// The track rows the grid shows, when they do not all fit.
    pub(super) row_window: crate::view::RowWindow,
    /// The note of the grid last clicked, and when: a second click soon after deletes it.
    pub(super) last_note_click: LastClick<(usize, usize)>,
    /// The panels shown around the main view.
    pub(super) panes: Panes,
    /// The zoom of the UI (`session_zoom.rs`).
    pub(super) zoom: session_zoom::Zoom,
    /// The colour scheme in use, its number in `settings.json`, set again on
    /// the thread that draws.
    pub(super) color_scheme: usize,
    /// Smoothed per-track levels for the VU meter stripe.
    track_levels: Vec<f32>,
    /// When the last frame was brought up to date: the meters fall by the time since.
    last_frame: Option<Instant>,
}

impl Default for Chrome {
    fn default() -> Self {
        Self {
            menu: None,
            overlay: None,
            last_dir: None,
            export_loop_count: 1,
            widgets: Widgets::default(),
            hover: None,
            hint: None,
            control_hover: None,
            grid_hold: None,
            last_name_press: LastClick::default(),
            last_stage_press: LastClick::default(),
            learn: None,
            has_pedals: false,
            lane_height: None,
            panel_size: (0, 0, Scale::ONE),
            window: None,
            beat_window: crate::view::BeatWindow::default(),
            row_window: crate::view::RowWindow::default(),
            last_note_click: LastClick::default(),
            panes: Panes::default(),
            zoom: session_zoom::Zoom::default(),
            color_scheme: theme::DEFAULT_SCHEME,
            track_levels: Vec::new(),
            last_frame: None,
        }
    }
}

impl Chrome {
    /// View > Simple view: the grid alone, the track editor and the note
    /// editor folded; again, both shown.
    pub(super) fn toggle_simple_view(&mut self) {
        self.panes.toggle_simple_view();
        self.widgets.focus = None;
        self.widgets.close_dropdown();
    }

    /// The window is `window`, and shows `part` of the UI.
    pub(super) fn set_part(&mut self, part: ShownPart, window: (i32, i32)) {
        self.widgets.part = part;
        self.window = Some(window);
    }

    /// The size and scale of what opens over the UI: the window's.
    pub(super) fn window_size(&self) -> (i32, i32, Scale) {
        self.window_over(self.panel_size)
    }

    /// The window's size over a UI of `size`, and its scale.
    pub(super) fn window_over(&self, size: (i32, i32, Scale)) -> (i32, i32, Scale) {
        self.window.map_or(size, |(width, height)| (width, height, size.2))
    }

    /// A menu, a popup or an overlay takes the pointer from the panels under it.
    pub(super) fn is_covered(&self) -> bool {
        self.menu.is_some() || self.widgets.is_popup_open() || self.overlay.is_some()
    }

    /// No menu, overlay, dropdown or entry open.
    pub(super) fn close_popups(&mut self) {
        self.overlay = None;
        self.menu = None;
        self.widgets.close_popup();
    }

    /// The time since the last frame, the frame at `now` noted: a
    /// reference frame for the first.
    pub(super) fn frame_elapsed(&mut self, now: Instant) -> Duration {
        let elapsed = self.last_frame.map_or(meter::REFERENCE_FRAME, |last| now.saturating_duration_since(last));
        self.last_frame = Some(now);
        elapsed
    }

    /// The VU levels after a frame that heard `raw`, `elapsed` after the
    /// last one: each holds its peak and falls for the time elapsed.
    pub(super) fn smooth_levels(&mut self, raw: &[f32], elapsed: Duration) {
        if self.track_levels.len() < raw.len() {
            self.track_levels.resize(raw.len(), 0.0);
        }
        // A track the engine gave no level for only decays.
        let raw = raw.iter().copied().chain(std::iter::repeat(0.0));
        for (level, raw) in self.track_levels.iter_mut().zip(raw) {
            let fallen = meter::fall(*level, 0.0, elapsed);
            *level = if fallen < LEVEL_FLOOR { 0.0 } else { fallen }.max(raw.abs());
        }
    }

    /// The VU levels, smoothed ([`Self::smooth_levels`]).
    pub(super) fn track_levels(&self) -> &[f32] {
        &self.track_levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vu_levels_fall_by_the_time_elapsed_not_by_the_frames() {
        let (mut at_60, mut at_120) = (Chrome::default(), Chrome::default());
        at_60.smooth_levels(&[1.0], meter::REFERENCE_FRAME);
        at_120.smooth_levels(&[1.0], meter::REFERENCE_FRAME);
        for _ in 0..10 {
            at_60.smooth_levels(&[], meter::REFERENCE_FRAME);
        }
        for _ in 0..20 {
            at_120.smooth_levels(&[], meter::REFERENCE_FRAME / 2);
        }
        let (slow, fast) = (at_60.track_levels()[0], at_120.track_levels()[0]);
        assert!(slow > 0.0 && (slow - fast).abs() < 1e-5, "{slow} {fast}");
    }

    #[test]
    fn the_first_frame_counts_one_reference_frame_then_the_time_between() {
        let mut chrome = Chrome::default();
        let start = Instant::now();
        assert_eq!(chrome.frame_elapsed(start), meter::REFERENCE_FRAME);
        assert_eq!(chrome.frame_elapsed(start + Duration::from_millis(8)), Duration::from_millis(8));
    }
}
