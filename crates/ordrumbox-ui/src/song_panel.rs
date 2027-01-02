//! The song panel's state: where it is scrolled and zoomed, what is
//! selected and copied, and the one gesture the mouse holds in it (a clip,
//! a lane painted or pressed, its edge, the ruler), so that two never run
//! at once.

use std::time::Instant;

use crate::gesture::LastClick;
use crate::song_view::{MeasureZoom, SongSpot};
pub(crate) use bar_drag::{BarDrag, ZoomDrag};
pub(crate) use clip_drag::{DragSource, LassoArea, PressedSong, SongDrag, TAIL_MEASURES, room_after};
pub(crate) use clip_selection::ClipSelection;
pub(crate) use lane_paint::{LaneGround, LanePaint, LanePress, LaneResize};
pub(crate) use loop_drag::{LoopDrag, LoopEdit};

mod bar_drag;
mod clip_drag;
mod clip_selection;
mod lane_paint;
mod loop_drag;

/// What the mouse holds in the song panel: one gesture at a time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Gesture {
    /// A clip, its end, its hill, a row or the bare grid pressed.
    Drag(SongDrag),
    /// An automation lane painted.
    Paint(LanePaint),
    /// The ruler pressed: the song's loop set or moved.
    Loop(LoopDrag),
    /// An automation lane's bottom edge held.
    LaneResize(LaneResize),
    /// A lane pressed with the right button, not dragged yet.
    LanePress(LanePress),
}

/// The song panel's scrolls and what the mouse holds in it.
#[derive(Debug, Default)]
pub(crate) struct SongPanel {
    /// First measure and first row of the song shown.
    scroll: (u32, usize),
    /// What the mouse holds.
    gesture: Option<Gesture>,
    /// The song's scroll bar held by the mouse.
    bar_drag: Option<BarDrag>,
    /// How wide a measure is drawn.
    zoom: MeasureZoom,
    /// The last clip pressed and when, for double-clicks.
    last_clip_click: LastClick<usize>,
    /// The view stays where it was scrolled while the song plays, instead of
    /// following the playhead.
    is_scroll_free: bool,
    /// The grid keeps the pattern of the clip opened while the song plays,
    /// instead of following the one it plays.
    is_pattern_pinned: bool,
    /// What of the panel is under the pointer: drawn lighter, with the mark of its menu.
    hovered: Option<SongSpot>,
    /// The clips selected and copied.
    clips: ClipSelection,
    /// The cell of the bare grid last pressed and when, for double-clicks.
    last_cell_click: LastClick<(usize, u32)>,
}

impl SongPanel {
    // ─── The gesture ─────────────────────────────────────────────────────────

    /// What the mouse holds, if anything.
    pub(crate) fn gesture(&self) -> Option<&Gesture> {
        self.gesture.as_ref()
    }

    /// What the mouse holds, to follow the pointer.
    pub(crate) fn gesture_mut(&mut self) -> Option<&mut Gesture> {
        self.gesture.as_mut()
    }

    /// A gesture begins: the one held before, if any, is let go.
    pub(crate) fn hold(&mut self, gesture: Gesture) {
        self.gesture = Some(gesture);
    }

    /// The gesture ends: what it was.
    pub(crate) fn let_go(&mut self) -> Option<Gesture> {
        self.gesture.take()
    }

    /// The press on a clip, a row or the grid, if that is what is held.
    pub(crate) fn clip_drag(&self) -> Option<SongDrag> {
        match self.gesture {
            Some(Gesture::Drag(drag)) => Some(drag),
            _ => None,
        }
    }

    /// The lane painted, if that is what is held.
    pub(crate) fn paint(&self) -> Option<&LanePaint> {
        match &self.gesture {
            Some(Gesture::Paint(paint)) => Some(paint),
            _ => None,
        }
    }

    /// A pattern, a clip or a row is held by the mouse, a lane painted or the ruler pressed.
    pub(crate) fn is_dragging(&self) -> bool {
        self.gesture.is_some()
    }

    /// The scroll bar held by the mouse, if any.
    pub(crate) fn held_bar(&self) -> Option<BarDrag> {
        self.bar_drag
    }

    /// The scroll bar pressed: held by the mouse until released.
    pub(crate) fn hold_bar(&mut self, bar: BarDrag) {
        self.bar_drag = Some(bar);
    }

    pub(crate) fn release_bar(&mut self) {
        self.bar_drag = None;
    }

    /// Drop whatever the mouse holds, without finishing it (the view changed):
    /// what a drag or a paint already did stays, one undo step.
    pub(crate) fn abandon(&mut self) {
        self.gesture = None;
        self.bar_drag = None;
    }

    // ─── The pointer ─────────────────────────────────────────────────────────

    /// What is under the pointer.
    pub(crate) fn hovered(&self) -> Option<SongSpot> {
        self.hovered
    }

    /// The pointer now over `spot`; whether that changed.
    pub(crate) fn hover(&mut self, spot: Option<SongSpot>) -> bool {
        let changed = spot != self.hovered;
        self.hovered = spot;
        changed
    }

    /// The clip under the mouse (its tooltip).
    pub(crate) fn hovered_clip(&self) -> Option<usize> {
        match self.hovered {
            Some(SongSpot::Clip(c) | SongSpot::ClipEnd(c)) => Some(c),
            _ => None,
        }
    }

    /// The step of an automation lane under the mouse, `(lane, step)` (its tooltip).
    pub(crate) fn hovered_lane(&self) -> Option<(usize, u32)> {
        match self.hovered {
            Some(SongSpot::LaneStep { lane, step }) => Some((lane, step)),
            _ => None,
        }
    }

    /// The view changed: nothing is hovered any more, and what the mouse
    /// held is dropped ([`Self::abandon`]).
    pub(crate) fn leave(&mut self) {
        self.hovered = None;
        self.abandon();
    }

    /// Clip `clip` pressed at `now`: whether that is a double-click.
    pub(crate) fn is_double_clip_click(&mut self, clip: usize, now: Instant) -> bool {
        self.last_clip_click.is_double(clip, now)
    }

    /// The cell `(row, measure)` of the bare grid pressed at `now`: whether that is a double-click.
    pub(crate) fn is_double_cell_click(&mut self, cell: (usize, u32), now: Instant) -> bool {
        self.last_cell_click.is_double(cell, now)
    }

    // ─── The view ────────────────────────────────────────────────────────────

    /// First measure and first row shown, as last set (the session keeps them in the song).
    pub(crate) fn scroll(&self) -> (u32, usize) {
        self.scroll
    }

    /// How wide a measure is drawn.
    pub(crate) fn zoom(&self) -> MeasureZoom {
        self.zoom
    }

    /// The view scrolled to `scroll` (first measure, first row).
    pub(crate) fn set_scroll(&mut self, scroll: (u32, usize)) {
        self.scroll = scroll;
    }

    /// The view scrolled to measure `measure`, its rows as they are.
    pub(crate) fn set_first_measure(&mut self, measure: u32) {
        self.scroll.0 = measure;
    }

    /// A measure drawn as wide as `zoom` says.
    pub(crate) fn set_zoom(&mut self, zoom: MeasureZoom) {
        self.zoom = zoom;
    }

    /// A measure drawn `factor` times as wide.
    pub(crate) fn zoom_by(&mut self, factor: f64) {
        self.zoom = self.zoom.times(factor);
    }

    /// The song shown from its first measure and row.
    pub(crate) fn scroll_to_start(&mut self) {
        self.scroll = (0, 0);
    }

    /// The view stays where the user moved it, instead of following the playhead.
    pub(crate) fn is_scroll_free(&self) -> bool {
        self.is_scroll_free
    }

    /// The user moved the view while the song plays: it stays there.
    pub(crate) fn free_scroll(&mut self) {
        self.is_scroll_free = true;
    }

    /// The grid keeps the pattern of the clip opened, instead of the one the song plays.
    pub(crate) fn is_pattern_pinned(&self) -> bool {
        self.is_pattern_pinned
    }

    /// The grid keeps the pattern opened while the song plays.
    pub(crate) fn pin_pattern(&mut self) {
        self.is_pattern_pinned = true;
    }

    /// The grid shows the pattern the song plays again.
    pub(crate) fn unpin_pattern(&mut self) {
        self.is_pattern_pinned = false;
    }

    /// The grid follows the song again: its view, and the pattern it plays.
    pub(crate) fn follow_playhead(&mut self) {
        self.is_scroll_free = false;
        self.is_pattern_pinned = false;
    }

    // ─── The selection ───────────────────────────────────────────────────────

    /// The clips selected and copied.
    pub(crate) fn clips(&self) -> &ClipSelection {
        &self.clips
    }

    /// The same, to select or copy others.
    pub(crate) fn clips_mut(&mut self) -> &mut ClipSelection {
        &mut self.clips
    }
}

#[cfg(test)]
impl SongPanel {
    /// The clip pressed last is forgotten: the next press is no double-click.
    pub(crate) fn forget_clip_click(&mut self) {
        self.last_clip_click.forget();
    }

    /// The clip pressed last was pressed too long ago for a double-click.
    pub(crate) fn expire_clip_click(&mut self) {
        self.last_clip_click.expire();
    }
}
