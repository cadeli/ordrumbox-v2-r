//! What a press held on the song panel does: clips moved (the one pressed,
//! with the others selected beside it), a clip's right edge dragged to
//! repeat its pattern for longer or shorter, a hill pulled, a row moved by its name, and
//! the ruler, a lane or a scroll bar followed. Nothing is edited before the
//! release, so a drag is one undo step and playback hears only the result.

use ordrumbox_core::num;
use ordrumbox_core::song::shown_measure;

use super::Session;
use crate::scale::Scale;
use crate::song_panel::{DragSource, Gesture, PressedSong, SongDrag, room_after};
use crate::song_view::{Row, SongLayout};

impl Session {
    /// A press at `(x, y)` on `source`: a drag of it may start, or a click.
    pub(super) fn press_song_drag(&mut self, source: DragSource, x: i32, y: i32) {
        self.song_panel.hold(Gesture::Drag(SongDrag::new(source, (x, y), self.pressed_song())));
    }

    /// What a drag pressed now is pressed on.
    fn pressed_song(&self) -> PressedSong {
        PressedSong { revision: self.editor.revision(), song_index: self.editor.selected_song() }
    }

    /// The drag under way, unless what it holds may have changed under it.
    pub(super) fn live_song_drag(&self) -> Option<SongDrag> {
        self.song_panel.clip_drag().filter(|drag| self.is_song_view_open() && drag.is_live(self.pressed_song()))
    }

    /// Empty measures shown past the end of the song, to add clips on.
    pub(super) fn song_room(&self, layout: &SongLayout) -> u32 {
        let Some(song) = self.song() else { return 0 };
        let is_clip_held = self.live_song_drag().is_some_and(|drag| drag.is_on_clip());
        room_after(song.whole_measures(), layout.visible_measures(), is_clip_held)
    }

    /// The clips being dragged and the measure each would start at.
    pub(super) fn song_dragged_clips(&self, layout: &SongLayout) -> Vec<(usize, u32)> {
        let (Some(drag), Some(song)) = (self.live_song_drag(), self.song()) else { return Vec::new() };
        let Some((clip, shift)) = drag.clip_shift(song, layout, self.first_song_measure(layout)) else {
            return Vec::new();
        };
        let selected = self.selected_clips();
        let group = if selected.contains(&clip) { selected } else { vec![clip] };
        self.editor.clips_moved(None, &group, shift)
    }

    /// The clip whose right edge is dragged and the length it would take.
    pub(super) fn song_resized_clip(&self, layout: &SongLayout) -> Option<(usize, f64)> {
        let drag = self.live_song_drag()?;
        drag.resized_clip(self.song()?, self.editor.library(), layout, self.first_song_measure(layout))
    }

    /// The row being dragged and the row it would take, among those of
    /// patterns of the library (a missing pattern's row stays last).
    pub(super) fn song_row_drop(&self, layout: &SongLayout, rows: &[Row]) -> Option<(usize, usize)> {
        let drag = self.live_song_drag()?;
        let movable_count = rows.iter().filter(|r| !r.orphan).count();
        drag.row_drop(layout, self.song_scroll(layout, self.song_grid_rows()).1, movable_count)
    }

    /// The mouse moved to `(x, y)` with a press held (`shift` held): the
    /// ruler's loop, a lane's paint or a held clip follows; whether to redraw.
    pub(super) fn song_drag_move(&mut self, size: (i32, i32, Scale), (x, y): (i32, i32), shift: bool) -> bool {
        let drag = match self.song_panel.gesture_mut() {
            None => return false,
            Some(Gesture::Loop(_)) => return self.loop_drag_move(size, x),
            Some(Gesture::Paint(_)) => return self.lane_paint_move(size, (x, y), shift),
            Some(Gesture::LaneResize(_)) => return self.lane_resize_move(size, y),
            Some(Gesture::LanePress(_)) => return self.lane_press_move(size, (x, y), shift),
            Some(Gesture::Drag(drag)) => drag,
        };
        let (is_started, source) = (drag.follow((x, y), shift), drag.source());
        if is_started && matches!(source, DragSource::Lasso { .. }) {
            self.lasso_select(&self.song_layout(size));
        }
        is_started
    }

    /// The press released: a drag moves or resizes what it held, a click
    /// without one selects the clip or shows the row's pattern; whether
    /// there was a press.
    pub fn song_release(&mut self, size: (i32, i32, Scale)) -> bool {
        match self.song_panel.gesture() {
            None => return false,
            Some(Gesture::Paint(_)) => return self.lane_paint_release(),
            Some(Gesture::Loop(_)) => return self.loop_drag_release(),
            Some(Gesture::LaneResize(_)) => return self.song_panel.let_go().is_some(),
            Some(Gesture::LanePress(_)) => return self.lane_press_release(),
            Some(Gesture::Drag(_)) => {}
        }
        // A press let go without a drag: a click on what was pressed.
        if let Some(drag) = self.song_panel.clip_drag().filter(|drag| !drag.is_started()) {
            self.song_panel.let_go();
            match drag.source() {
                DragSource::Clip { clip, .. } | DragSource::ClipEnd(clip) | DragSource::Hill(clip) => {
                    self.select_clip(clip);
                }
                DragSource::Row(r) => self.show_row_pattern(r),
                // The press already did what a click on the bare grid does.
                DragSource::Lasso { .. } => {}
            }
            return true;
        }
        let layout = self.song_layout(size);
        let rows = self.song_rows();
        let Some(source) = self.live_song_drag().map(|drag| drag.source()) else {
            self.song_panel.let_go();
            return false;
        };
        // Read while the drag still holds, then let it go.
        let moves = self.song_dragged_clips(&layout);
        let resized = self.song_resized_clip(&layout);
        let pulled = self.song_pulled_hill(&layout);
        let row_drop = self.song_row_drop(&layout, &rows);
        self.song_panel.let_go();
        match source {
            // Selected as it was drawn.
            DragSource::Lasso { .. } => {}
            DragSource::Clip { .. } => self.drop_clips(&moves),
            DragSource::ClipEnd(_) => {
                if let Some((clip, length)) = resized {
                    self.resize_clip(clip, length);
                }
            }
            DragSource::Hill(_) => {
                if let Some((clip, energy)) = pulled {
                    self.set_clip_energy(clip, energy);
                }
            }
            DragSource::Row(_) => {
                if let Some((from, to)) = row_drop {
                    self.move_row(from, to);
                }
            }
        }
        true
    }

    /// The clips dragged put at their new starts, and selected there.
    fn drop_clips(&mut self, moves: &[(usize, u32)]) {
        let Some(&(first, to)) = moves.first() else { return };
        let label = self.song().and_then(|s| s.clips.get(first)).map(|c| self.pattern_label(&c.pattern_id));
        match self.editor.move_song_clips(None, moves) {
            Ok(true) => {}
            Ok(false) => return,
            Err(e) => {
                self.message = e;
                return;
            }
        }
        self.select_clips(&moves.iter().map(|&(c, _)| c).collect::<Vec<_>>());
        let message = match moves.len() {
            1 => format!("\"{}\" moved to measure {}", label.unwrap_or_default(), shown_measure(to)),
            count => format!("{count} clips moved"),
        };
        self.song_edit_result(Ok(message));
    }

    /// Clip `clip` made `length` measures long, and selected.
    fn resize_clip(&mut self, clip: usize, length: f64) {
        let Some(id) = self.song().and_then(|song| song.clips.get(clip)).map(|c| c.pattern_id.clone()) else { return };
        match self.editor.set_song_clip_length(None, clip, length) {
            Ok(true) => {
                self.select_clip(clip);
                let label = self.pattern_label(&id);
                let length = num::text(length);
                let unit = if length == "1" { "measure" } else { "measures" };
                self.song_edit_result(Ok(format!("\"{label}\" {length} {unit} long")));
            }
            Ok(false) => {}
            Err(e) => self.message = e,
        }
    }
}

#[cfg(test)]
#[path = "session_song_drag/tests.rs"]
mod tests;
