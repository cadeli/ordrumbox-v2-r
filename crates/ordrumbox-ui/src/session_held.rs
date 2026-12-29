//! What the pointer holds in the session's views, which takes its moves
//! before anything under it, and what is held or open that an edit from
//! elsewhere would turn to another target.

use super::Session;
use super::session_chrome::GridHold;
use super::session_overlay::Overlay;
use super::session_song_zoom::BarDrag;
use crate::panel::Id;
use crate::scale::Scale;
use crate::song_button::SongButton;

/// A hold of the pointer: a drag, a handle or a scroll bar of a view.
#[derive(Debug, Clone, Copy)]
pub(super) enum Held {
    /// The pattern loop's edge, on the ruler.
    PatternLoop,
    /// Notes or a note's length in the piano roll.
    RollNotes,
    /// A sample's start or end on its waveform.
    Wave,
    /// The piano roll's scroll bar.
    RollBar,
    /// A zone of the piano roll, moved.
    RollZoneMove,
    /// A zone of the piano roll, drawn.
    RollZoneDrag,
    /// A zone of the piano roll, resized.
    RollZoneResize,
    /// A clip, a row or a lasso of the song panel.
    Song,
    /// Something of the grid, a player of the stage, or a chord of the wheel.
    Grid(GridHold),
    /// The kit table's scroll bar.
    KitBar,
    /// The mixer's scroll bar.
    MixerBar,
    /// The synth's matrix's scroll bar.
    SynthMatrixBar,
    /// A scroll bar of the song panel.
    SongBar(BarDrag),
    /// A spin box's screen.
    Spin,
}

impl Session {
    /// What the pointer holds; with two at once (none should be), the first
    /// of [`Held`]'s order.
    pub(super) fn held(&self) -> Option<Held> {
        let roll = [
            (self.roll.is_dragging(), Held::RollNotes),
            (self.is_wave_dragging(), Held::Wave),
            (self.roll.bar_drag.is_some(), Held::RollBar),
            (self.roll.zone_move.is_some(), Held::RollZoneMove),
            (self.roll.zone_drag.is_some(), Held::RollZoneDrag),
            (self.roll.zone_resize.is_some(), Held::RollZoneResize),
            (self.song_panel.is_dragging(), Held::Song),
        ];
        let bars = [
            (self.kit_editor.list.is_bar_held(), Held::KitBar),
            (self.is_mixer_bar_held(), Held::MixerBar),
            (self.is_synth_matrix_bar_held(), Held::SynthMatrixBar),
        ];
        let first = |list: &[(bool, Held)]| list.iter().find(|(is_held, _)| *is_held).map(|&(_, held)| held);
        if self.transport.loop_drag.is_some() {
            return Some(Held::PatternLoop);
        }
        first(&roll)
            .or_else(|| self.chrome.grid_hold.map(Held::Grid))
            .or_else(|| first(&bars))
            .or_else(|| self.song_panel.held_bar().map(Held::SongBar))
            .or_else(|| self.chrome.widgets.spin_drag.is_some().then_some(Held::Spin))
    }

    /// Whether the user is on something of the pattern shown: a hold of the
    /// pointer, a menu, an entry or a window. The pattern does not change
    /// under it by itself.
    pub(super) fn is_busy(&self) -> bool {
        self.held().is_some() || self.chrome.widgets.is_held() || self.chrome.is_covered()
    }

    /// Let go of whatever the pointer holds, without finishing it.
    pub(super) fn abandon_holds(&mut self) {
        self.transport.loop_drag = None;
        if let Some(GridHold::Surface(hold)) = self.chrome.grid_hold.take() {
            // What it does to the mix lasts as long as it is held.
            self.surface_release(hold);
        }
        self.chrome.widgets.drag = None;
        self.chrome.widgets.spin_drag = None;
        self.roll.abandon(&mut self.selection.roll_zone);
        self.song_panel.abandon();
        self.release_wave_handle();
        self.editor.end_gesture();
    }

    /// What the user holds or has open names its target by its place, which
    /// changed: let go of it and close it, rather than apply it to another.
    pub(super) fn drop_targets(&mut self) {
        self.abandon_holds();
        self.chrome.widgets.close_dropdown();
        self.chrome.widgets.lfo_popup = None;
        if matches!(self.chrome.overlay, Some(Overlay::NoteTool(_))) {
            self.chrome.overlay = None;
        }
        let is_of_project =
            |id| matches!(id, Id::ProjectName | Id::ProjectDescription | Id::SongButton(SongButton::New));
        if self.chrome.widgets.entry().is_some_and(|entry| !is_of_project(entry.id())) {
            self.chrome.widgets.close_entry();
        }
    }

    /// Run `change`, which comes from elsewhere than the window (an MCP
    /// client, a MIDI note); an entry it closed is said, its text is lost.
    pub(super) fn change_from_outside<T>(&mut self, change: impl FnOnce(&mut Self) -> T) -> T {
        let was_typing = self.chrome.widgets.is_typing();
        let outcome = change(self);
        if was_typing && !self.chrome.widgets.is_typing() {
            self.message = format!("{} — the entry open was closed, its text not applied", self.message);
        }
        outcome
    }

    /// The pointer moved to `(x, y)` with `held`; whether to redraw.
    pub(super) fn held_move(&mut self, held: Held, size: (i32, i32, Scale), (x, y): (i32, i32), shift: bool) -> bool {
        match held {
            Held::PatternLoop => self.pattern_loop_move(size, x),
            Held::RollNotes => self.roll_drag_move(x, y),
            Held::Wave => self.wave_drag_move(x),
            Held::RollBar => self.roll_bar_to(size, x),
            Held::RollZoneMove => self.roll_zone_move_to(size, x, y),
            Held::RollZoneDrag => self.roll_zone_move(size, x, y),
            Held::RollZoneResize => self.roll_zone_resize_to(size, x, y),
            Held::Song => self.song_drag_move(size, (x, y), shift),
            Held::Grid(hold) => self.grid_hold_move(hold, size, x, y),
            Held::KitBar => self.kit_bar_to(size, y),
            Held::MixerBar => self.mixer_bar_to(size, x),
            Held::SynthMatrixBar => self.synth_matrix_bar_to(size, y),
            Held::SongBar(drag) => self.song_bar_held(size, drag, x, y),
            Held::Spin => self.spin_drag_move(size, y, shift),
        }
    }

    /// The pointer moved to `(x, y)` with `hold` of the grid; whether to redraw.
    fn grid_hold_move(&mut self, hold: GridHold, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        match hold {
            GridHold::Track(_) => self.track_drag_move(x, y),
            GridHold::Zone(_) => self.zone_drag_move(size, x, y),
            GridHold::Cell(_) => self.cell_drag_move(size, x, y),
            GridHold::Rows => self.grid_rows_held(size, y),
            GridHold::Lane(_) => self.lane_drag_move(size, x, y),
            GridHold::RollLane(_) => self.roll_lane_drag_move(size, x, y),
            GridHold::LaneResize(_) => self.grid_lane_resize_move(y),
            GridHold::Bar(_) => self.grid_bar_held(size, x),
            GridHold::Stage(drag) => self.stage_drag_move(drag, size, (x, y)),
            GridHold::Chord(drag) => self.chord_drag_move(drag, size, (x, y)),
            GridHold::Surface(_) => self.surface_move(size, (x, y)),
        }
    }
}
