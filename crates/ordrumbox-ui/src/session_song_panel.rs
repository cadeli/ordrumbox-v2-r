//! The song panel's state: where it is scrolled and zoomed, what is
//! selected and copied, and the one gesture the mouse holds in it (a clip,
//! a lane painted or pressed, its edge, the ruler), so that two never run
//! at once.

use std::time::Instant;

use ordrumbox_core::SongClip;

use super::session_song_automation::{LanePaint, LaneResize};
use super::session_song_loop::LoopDrag;
use super::session_song_value::LanePress;
use super::session_song_zoom::BarDrag;
use crate::gesture::LastClick;
use crate::song_view::{MeasureZoom, SongSpot};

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

/// What the mouse holds in the song panel: one gesture at a time.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Gesture {
    /// A clip, its end, its hill, a row or the bare grid pressed (`session_song_drag.rs`).
    Drag(SongDrag),
    /// An automation lane painted (`session_song_automation.rs`).
    Paint(LanePaint),
    /// The ruler pressed: the song's loop set or moved (`session_song_loop.rs`).
    Loop(LoopDrag),
    /// An automation lane's bottom edge held.
    LaneResize(LaneResize),
    /// A lane pressed with the right button, not dragged yet (`session_song_value.rs`).
    LanePress(LanePress),
}

/// The song panel's scrolls and what the mouse holds in it.
#[derive(Debug, Default)]
pub(super) struct SongPanel {
    /// First measure and first row of the song shown.
    scroll: (u32, usize),
    /// What the mouse holds.
    gesture: Option<Gesture>,
    /// The song's scroll bar held by the mouse.
    bar_drag: Option<BarDrag>,
    /// How wide a measure is drawn (`session_song_zoom.rs`).
    zoom: MeasureZoom,
    /// The last clip pressed and when, for double-clicks.
    last_clip_click: LastClick<usize>,
    /// The view stays where it was scrolled while the song plays, instead of
    /// following the playhead.
    is_scroll_free: bool,
    /// The grid keeps the pattern of the clip opened while the song plays,
    /// instead of following the one it plays.
    is_pattern_pinned: bool,
    /// The clips selected before a lasso held with Shift (`session_song_lasso.rs`).
    lasso_base: Vec<usize>,
    /// What of the panel is under the pointer: drawn lighter, with the mark of its menu.
    hovered: Option<SongSpot>,
    /// The clips selected, each by its pattern and its first measure
    /// (`session_song_clip.rs`).
    selected_clips: Vec<(String, u32)>,
    /// The clips copied, their starts counted from the first one's.
    clipboard: Vec<SongClip>,
    /// The cell of the bare grid last pressed and when, for double-clicks.
    last_cell_click: LastClick<(usize, u32)>,
}

impl SongPanel {
    // ─── The gesture ─────────────────────────────────────────────────────────

    /// What the mouse holds, if anything.
    pub(super) fn gesture(&self) -> Option<&Gesture> {
        self.gesture.as_ref()
    }

    /// What the mouse holds, to follow the pointer.
    pub(super) fn gesture_mut(&mut self) -> Option<&mut Gesture> {
        self.gesture.as_mut()
    }

    /// A gesture begins: the one held before, if any, is let go.
    pub(super) fn hold(&mut self, gesture: Gesture) {
        self.gesture = Some(gesture);
    }

    /// The gesture ends: what it was.
    pub(super) fn let_go(&mut self) -> Option<Gesture> {
        self.gesture.take()
    }

    /// The press on a clip, a row or the grid, if that is what is held.
    pub(super) fn clip_drag(&self) -> Option<SongDrag> {
        match self.gesture {
            Some(Gesture::Drag(drag)) => Some(drag),
            _ => None,
        }
    }

    /// The lane painted, if that is what is held.
    pub(super) fn paint(&self) -> Option<&LanePaint> {
        match &self.gesture {
            Some(Gesture::Paint(paint)) => Some(paint),
            _ => None,
        }
    }

    /// A pattern, a clip or a row is held by the mouse, a lane painted or the ruler pressed.
    pub(super) fn is_dragging(&self) -> bool {
        self.gesture.is_some()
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
        self.gesture = None;
        self.bar_drag = None;
    }

    // ─── The pointer ─────────────────────────────────────────────────────────

    /// What is under the pointer.
    pub(super) fn hovered(&self) -> Option<SongSpot> {
        self.hovered
    }

    /// The pointer now over `spot`; whether that changed.
    pub(super) fn hover(&mut self, spot: Option<SongSpot>) -> bool {
        let changed = spot != self.hovered;
        self.hovered = spot;
        changed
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

    /// Clip `clip` pressed at `now`: whether that is a double-click.
    pub(super) fn is_double_clip_click(&mut self, clip: usize, now: Instant) -> bool {
        self.last_clip_click.is_double(clip, now)
    }

    /// The cell `(row, measure)` of the bare grid pressed at `now`: whether that is a double-click.
    pub(super) fn is_double_cell_click(&mut self, cell: (usize, u32), now: Instant) -> bool {
        self.last_cell_click.is_double(cell, now)
    }

    // ─── The view ────────────────────────────────────────────────────────────

    /// First measure and first row shown, as last set (the session keeps them in the song).
    pub(super) fn scroll(&self) -> (u32, usize) {
        self.scroll
    }

    /// How wide a measure is drawn.
    pub(super) fn zoom(&self) -> MeasureZoom {
        self.zoom
    }

    /// The view scrolled to `scroll` (first measure, first row).
    pub(super) fn set_scroll(&mut self, scroll: (u32, usize)) {
        self.scroll = scroll;
    }

    /// The view scrolled to measure `measure`, its rows as they are.
    pub(super) fn set_first_measure(&mut self, measure: u32) {
        self.scroll.0 = measure;
    }

    /// A measure drawn as wide as `zoom` says.
    pub(super) fn set_zoom(&mut self, zoom: MeasureZoom) {
        self.zoom = zoom;
    }

    /// The song shown from its first measure and row.
    pub(super) fn scroll_to_start(&mut self) {
        self.scroll = (0, 0);
    }

    /// The view stays where the user moved it, instead of following the playhead.
    pub(super) fn is_scroll_free(&self) -> bool {
        self.is_scroll_free
    }

    /// The user moved the view while the song plays: it stays there.
    pub(super) fn free_scroll(&mut self) {
        self.is_scroll_free = true;
    }

    /// The grid keeps the pattern of the clip opened, instead of the one the song plays.
    pub(super) fn is_pattern_pinned(&self) -> bool {
        self.is_pattern_pinned
    }

    /// The grid keeps the pattern opened while the song plays.
    pub(super) fn pin_pattern(&mut self) {
        self.is_pattern_pinned = true;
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

    // ─── The selection ───────────────────────────────────────────────────────

    /// The clips selected, each by its pattern and its first measure.
    pub(super) fn selected_clips(&self) -> &[(String, u32)] {
        &self.selected_clips
    }

    /// These clips selected, and no other.
    pub(super) fn select_clips(&mut self, keys: Vec<(String, u32)>) {
        self.selected_clips = keys;
    }

    /// No clip selected.
    pub(super) fn clear_selected_clips(&mut self) {
        self.selected_clips.clear();
    }

    /// The clips selected when a lasso begins, kept with Shift.
    pub(super) fn lasso_base(&self) -> &[usize] {
        &self.lasso_base
    }

    /// A lasso begins over these clips selected.
    pub(super) fn set_lasso_base(&mut self, base: &[usize]) {
        self.lasso_base = base.to_vec();
    }

    /// The clips copied.
    pub(super) fn clipboard(&self) -> &[SongClip] {
        &self.clipboard
    }

    /// These clips copied, in the place of those copied before.
    pub(super) fn copy_clips(&mut self, block: Vec<SongClip>) {
        self.clipboard = block;
    }
}

#[cfg(test)]
impl SongPanel {
    /// The clip pressed last is forgotten: the next press is no double-click.
    pub(super) fn forget_clip_click(&mut self) {
        self.last_clip_click.forget();
    }

    /// The clip pressed last was pressed too long ago for a double-click.
    pub(super) fn expire_clip_click(&mut self) {
        self.last_clip_click.expire();
    }
}
