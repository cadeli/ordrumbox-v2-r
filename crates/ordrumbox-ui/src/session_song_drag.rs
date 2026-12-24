//! What a press held on the song panel does: clips moved (the one pressed,
//! with the others selected beside it), a clip's right edge dragged to
//! repeat its pattern for longer or shorter, a hill pulled, a row moved by its name, and
//! the ruler, a lane or a scroll bar followed. Nothing is edited before the
//! release, so a drag is one undo step and playback hears only the result.

use ordrumbox_core::num;
use ordrumbox_core::song::{measures_for_pattern, shown_measure};

use super::Session;
use super::session_song_panel::{DragSource, Gesture, SongDrag};
use crate::gesture::is_drag_start;
use crate::scale::Scale;
use crate::song_view::{Row, SongLayout};

/// The measures a long song keeps empty after its end.
pub(super) const TAIL_MEASURES: u32 = 4;

impl Session {
    /// A press at `(x, y)` on `source`: a drag of it may start, or a click.
    pub(super) fn press_song_drag(&mut self, source: DragSource, x: i32, y: i32) {
        self.song_panel.hold(Gesture::Drag(SongDrag {
            source,
            press: (x, y),
            x,
            y,
            is_started: false,
            is_fine: false,
            revision: self.editor.revision(),
            song: self.editor.selected_song(),
        }));
    }

    /// The drag under way, unless what it holds may have changed under it.
    pub(super) fn live_song_drag(&self) -> Option<SongDrag> {
        self.song_panel.clip_drag().filter(|d| {
            d.is_started
                && self.is_song_view_open()
                && d.revision == self.editor.revision()
                && d.song == self.editor.selected_song()
        })
    }

    /// Empty measures shown past the end of the song, to add clips on: the
    /// rest of the page of a short song, [`TAIL_MEASURES`] after a long one,
    /// a whole page while a clip is dragged or resized.
    pub(super) fn song_room(&self, layout: &SongLayout) -> u32 {
        let Some(song) = self.song() else { return 0 };
        let visible = layout.visible_measures();
        // A fraction of a measure counts as the whole one.
        let length = song.length_measures().ceil() as u32;
        let is_dragged =
            self.live_song_drag().is_some_and(|d| matches!(d.source, DragSource::Clip { .. } | DragSource::ClipEnd(_)));
        if is_dragged { visible.max(TAIL_MEASURES) } else { TAIL_MEASURES.max(visible.saturating_sub(length)) }
    }

    /// The clips being dragged and the measure each would start at.
    pub(super) fn song_dragged_clips(&self, layout: &SongLayout, row_count: usize) -> Vec<(usize, u32)> {
        let Some(drag) = self.live_song_drag() else { return Vec::new() };
        let DragSource::Clip { clip, grab } = drag.source else { return Vec::new() };
        let Some(song) = self.song() else { return Vec::new() };
        let Some(from) = song.clips.get(clip).map(|c| c.start_measure) else { return Vec::new() };
        let under = layout.measure_at(drag.x, self.song_scroll(layout, row_count).0);
        let selected = self.selected_clips();
        let group = if selected.contains(&clip) { selected } else { vec![clip] };
        let starts = || group.iter().filter_map(|&c| song.clips.get(c).map(|clip| (c, clip.start_measure)));
        // They move together: none before the song's first measure.
        let lowest = starts().map(|(_, start)| start).min().unwrap_or(from);
        let delta = (i64::from(under.saturating_sub(grab)) - i64::from(from)).max(-i64::from(lowest));
        starts().map(|(c, start)| (c, u32::try_from(i64::from(start) + delta).unwrap_or(u32::MAX))).collect()
    }

    /// The clip whose right edge is dragged and the length it would take:
    /// whole repeats of its pattern, with Shift whole beats, one at least,
    /// the nearest to the pointer.
    pub(super) fn song_resized_clip(&self, layout: &SongLayout, row_count: usize) -> Option<(usize, f64)> {
        let drag = self.live_song_drag()?;
        let DragSource::ClipEnd(c) = drag.source else { return None };
        let clip = self.song()?.clips.get(c)?;
        let pattern = self.editor.library().pattern(&clip.pattern_id);
        let unit = if drag.is_fine {
            measures_for_pattern(1)
        } else {
            pattern.map_or(1.0, |p| measures_for_pattern(p.beat_count()))
        };
        let first = self.song_scroll(layout, row_count).0;
        let under = layout.measure_under(drag.x, first) - f64::from(clip.start_measure);
        Some((c, (under / unit).round().max(1.0) * unit))
    }

    /// The row being dragged and the row it would take, among those of
    /// patterns of the library (a missing pattern's row stays last).
    pub(super) fn song_row_drop(&self, layout: &SongLayout, rows: &[Row]) -> Option<(usize, usize)> {
        let drag = self.live_song_drag()?;
        let DragSource::Row(from) = drag.source else { return None };
        let movable = rows.iter().filter(|r| !r.orphan).count();
        let first = self.song_scroll(layout, self.song_grid_rows()).1;
        Some((from, layout.drop_row(drag.y, first).min(movable.saturating_sub(1))))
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
        (drag.x, drag.y, drag.is_fine) = (x, y, shift);
        drag.is_started |= is_drag_start(drag.press, x, y);
        let (is_started, source) = (drag.is_started, drag.source);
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
        if let Some(SongDrag { source, is_started: false, .. }) = self.song_panel.clip_drag() {
            self.song_panel.let_go();
            match source {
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
        let Some(source) = self.live_song_drag().map(|drag| drag.source) else {
            self.song_panel.let_go();
            return false;
        };
        // Read while the drag still holds, then let it go.
        let moves = self.song_dragged_clips(&layout, rows.len());
        let resized = self.song_resized_clip(&layout, rows.len());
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
