//! The song panel under the mouse: clicks on the song (a clip selected, a
//! double-click on an empty cell adding one, on a clip opening its pattern),
//! the presses that start a drag, the scroll bars, the wheel and the tooltip.

use std::time::Instant;

use super::Session;
use super::session_panel::DOUBLE_CLICK;
use super::session_song::DragSource;
use super::session_song_menu::clip_label;
use super::session_song_zoom::BarDrag;
use super::session_types::{PlayMode, Workspace};
use crate::canvas::Canvas;
use crate::menu_action::{LoopTarget, SongAction};
use crate::panel::Rect;
use crate::scale::Scale;
use crate::song_view::{Axis, Row, SongSpot};
use crate::ui_input::Button;
use crate::view;

/// The measures one line of the wheel scrolls the song across.
const WHEEL_MEASURES: i64 = 4;

impl Session {
    /// A click on the song panel's list or song; whether it was theirs.
    pub fn song_click(&mut self, size: (i32, i32, Scale), x: i32, y: i32, button: Button) -> bool {
        let layout = self.song_layout(size);
        let rows = self.song_rows();
        let Some(spot) = layout.spot_at(&self.song_view_data(&rows, &layout), x, y) else { return false };
        if button == Button::Right && self.song_menu_click(size, spot, &rows, x, y) {
            return true;
        }
        match (spot, button) {
            (SongSpot::Clip(clip), Button::Left) => {
                if self.clip_double_click(clip) {
                    return true;
                }
                let first = self.song_scroll(&layout, rows.len()).0;
                let start = self.song().and_then(|s| s.clips.get(clip)).map_or(0, |c| c.start_measure);
                let grab = layout.measure_at(x, first).saturating_sub(start);
                self.press_song_drag(DragSource::Clip { clip, grab }, x, y);
            }
            (SongSpot::ClipEnd(clip), Button::Left) => self.press_song_drag(DragSource::ClipEnd(clip), x, y),
            (SongSpot::RowSwitch(r, switch), Button::Left) => self.toggle_song_row(&rows[r].id, switch),
            (SongSpot::RowName(r), Button::Left) if !rows[r].orphan => {
                self.press_song_drag(DragSource::Row(r), x, y);
            }
            (SongSpot::ScrollBar(axis), Button::Left) => {
                self.song_panel.hold_bar(BarDrag::Scroll(axis));
                self.song_bar_to(size, axis, x, y);
            }
            (SongSpot::ZoomHandle(edge), Button::Left) => self.press_zoom_handle(size, edge),
            (SongSpot::Ruler(m), Button::Left) => self.press_ruler(size, x, m),
            (SongSpot::LoopEnd(edge), Button::Left) => self.press_loop_end(edge),
            (SongSpot::AddPattern, Button::Left) => {
                let rect = layout.add_pattern_rect(&self.song_view_data(&rows, &layout));
                if let Some(rect) = rect {
                    self.pattern_add_menu(rect);
                }
            }
            (
                SongSpot::AddAutomation
                | SongSpot::LaneName(_)
                | SongSpot::LaneBadge(_)
                | SongSpot::LaneEdge(_)
                | SongSpot::LaneStep { .. },
                _,
            ) => {
                self.automation_click(size, spot, (x, y), button);
            }
            (SongSpot::Cell { row, measure }, Button::Left) => {
                if !self.cell_click(&rows[row], (row, measure)) {
                    self.press_lasso(&[], (row, measure), (x, y));
                }
            }
            _ => return false,
        }
        true
    }

    /// A right-click on `spot`: the menu of what is under it (the left button
    /// acts instead); whether `spot` has one here. The lanes' are in `automation_click`.
    fn song_menu_click(&mut self, size: (i32, i32, Scale), spot: SongSpot, rows: &[Row], x: i32, y: i32) -> bool {
        match spot {
            SongSpot::Clip(clip) | SongSpot::ClipEnd(clip) => {
                if !self.selected_clips().contains(&clip) {
                    self.select_clip(clip);
                }
                let layout = self.song_layout(size);
                let measure = layout.measure_at(x, self.song_scroll(&layout, rows.len()).0);
                self.clip_menu(clip, measure, x, y);
            }
            SongSpot::RowName(r) | SongSpot::RowSwitch(r, _) => self.row_menu(rows, r, x, y),
            SongSpot::Ruler(measure) => self.loop_menu(LoopTarget::Song, Some(measure), x, y),
            SongSpot::LoopEnd(_) => self.loop_menu(LoopTarget::Song, None, x, y),
            SongSpot::Cell { row, measure } => self.cell_menu(&rows[row], measure, x, y),
            _ => return false,
        }
        true
    }

    /// Shift+click on the song panel: on the ruler, a loop from the cursor to
    /// that measure; on a clip, added to the selection or taken out; on the
    /// bare grid, a lasso that adds to it; elsewhere a plain click.
    pub fn song_shift_click(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let layout = self.song_layout(size);
        let rows = self.song_rows();
        match layout.spot_at(&self.song_view_data(&rows, &layout), x, y) {
            Some(SongSpot::Ruler(measure)) => {
                self.loop_to(measure);
                return true;
            }
            Some(SongSpot::LaneStep { lane, step }) => {
                self.press_lane(size, lane, (step, y), Button::Left, true);
                return true;
            }
            Some(SongSpot::Clip(clip) | SongSpot::ClipEnd(clip)) => {
                self.toggle_clip(clip);
                return true;
            }
            Some(SongSpot::Cell { row, measure }) => {
                let selected = self.selected_clips();
                self.press_lasso(&selected, (row, measure), (x, y));
                return true;
            }
            _ => {}
        }
        self.song_click(size, x, y, Button::Left)
    }

    /// A press at `(x, y)` while the menu of a clip just clicked is open:
    /// when it is a second click on that clip, its pattern is opened (the
    /// menu closed); whether it was one.
    pub fn song_double_click(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        if !self.song_view_open() {
            return false;
        }
        let layout = self.song_layout(size);
        let rows = self.song_rows();
        match layout.spot_at(&self.song_view_data(&rows, &layout), x, y) {
            Some(SongSpot::Clip(clip)) => self.clip_double_click(clip),
            _ => false,
        }
    }

    /// Clip `clip` pressed: on its second press soon enough, its pattern
    /// shown in the grid, in pattern mode; while the song plays, in song mode
    /// still, the grid kept on it. Whether it was a double-click.
    fn clip_double_click(&mut self, clip: usize) -> bool {
        let now = Instant::now();
        let last = self.song_panel.last_clip_click.replace((clip, now));
        if !last.is_some_and(|(last, at)| last == clip && now - at < DOUBLE_CLICK) {
            return false;
        }
        self.song_panel.last_clip_click = None;
        let Some(id) = self.song().and_then(|s| s.clips.get(clip)).map(|c| c.pattern_id.clone()) else { return false };
        self.chrome.widgets.close_dropdown();
        match self.editor.library().pattern_index(&id) {
            Some(index) => {
                self.show_pattern(index);
                if self.song_playing() {
                    self.show_grid();
                    self.song_panel.is_pattern_pinned = true;
                    self.message = format!("{}: the song plays on, F3 shows it", self.message);
                } else {
                    self.show_mode(PlayMode::Pattern);
                }
            }
            None => self.message = format!("\"{}\" is not in the library", self.pattern_label(&id)),
        }
        true
    }

    /// The bare grid of row `row` clicked at `measure`: nothing selected;
    /// a second click soon enough adds the row's pattern there. Whether it did.
    fn cell_click(&mut self, row: &Row, cell: (usize, u32)) -> bool {
        let now = Instant::now();
        let last = self.song_panel.last_cell_click.replace((cell, now));
        self.clear_clip_selection();
        if !last.is_some_and(|(last, at)| last == cell && now - at < DOUBLE_CLICK) {
            return false;
        }
        self.song_panel.last_cell_click = None;
        let measure = cell.1;
        self.song_menu_pick(SongAction::Add { measure, pattern_id: row.id.clone() });
        let added = self
            .song()
            .and_then(|song| song.clips.iter().rposition(|c| c.pattern_id == row.id && c.start_measure == measure));
        if let Some(added) = added {
            self.select_clip(added);
        }
        true
    }

    /// Row `r` of the song clicked: its pattern shown.
    pub(super) fn show_row_pattern(&mut self, r: usize) {
        let Some(id) = self.song_rows().get(r).map(|row| row.id.clone()) else { return };
        if let Some(index) = self.editor.library().pattern_index(&id) {
            self.show_pattern(index);
        }
    }

    /// The scroll bar `axis` held at `(x, y)`: its thumb centred there; whether to redraw.
    pub(super) fn song_bar_to(&mut self, size: (i32, i32, Scale), axis: Axis, x: i32, y: i32) -> bool {
        let layout = self.song_layout(size);
        let rows = self.song_grid_rows();
        let (mut sx, mut sy) = self.song_scroll(&layout, rows);
        match axis {
            Axis::Measures => {
                let (shown, total) = (layout.visible_measures() as usize, self.song_measure_total(&layout) as usize);
                sx = layout.first_at(axis, x, y, shown, total) as u32;
            }
            Axis::Rows => sy = layout.first_at(axis, x, y, layout.visible_rows(), rows),
        }
        let changed = (sx, sy) != self.song_panel.scroll;
        self.song_panel.scroll = (sx, sy);
        self.song_panel.is_scroll_free |= axis == Axis::Measures && self.song_playing();
        changed
    }

    /// The wheel over the song: measures, sideways ones too (Shift:
    /// rows, which macOS turns into sideways notches); whether it was theirs.
    pub fn song_wheel(&mut self, size: (i32, i32, Scale), x: i32, y: i32, wheel: (isize, isize), shift: bool) -> bool {
        // Content moves right and down for positive notches: both show what is before.
        let lines = wheel.0 + wheel.1;
        let layout = self.song_layout(size);
        if self.song().is_none() || self.workspace != Workspace::Song || lines == 0 || !layout.grid.contains(x, y) {
            return false;
        }
        let rows = self.song_grid_rows();
        let (mut sx, mut sy) = self.song_scroll(&layout, rows);
        if shift {
            let last = rows.saturating_sub(layout.visible_rows());
            sy = (sy as isize - lines).clamp(0, last as isize) as usize;
        } else {
            let last = self.song_measure_total(&layout).saturating_sub(layout.visible_measures());
            sx = (i64::from(sx) - WHEEL_MEASURES * lines as i64).clamp(0, i64::from(last)) as u32;
            self.song_panel.is_scroll_free |= self.song_playing();
        }
        self.song_panel.scroll = (sx, sy);
        true
    }

    /// Up, Down: the song's rows scrolled one on, as far as they go.
    pub(crate) fn scroll_song_rows(&mut self, delta: isize) {
        let layout = self.song_layout(self.chrome.panel_size);
        let rows = self.song_grid_rows();
        let (sx, sy) = self.song_scroll(&layout, rows);
        let last = rows.saturating_sub(layout.visible_rows());
        self.song_panel.scroll = (sx, sy.saturating_add_signed(delta).min(last));
    }

    /// The mouse over the song: the clip or the lane's step it is
    /// on, for its tooltip; whether it changed.
    pub fn song_hover(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let hover = if self.workspace == Workspace::Song
            && self.chrome.widgets.drag.is_none()
            && self.song_panel.drag.is_none()
        {
            let layout = self.song_layout(size);
            let rows = self.song_rows();
            layout.spot_at(&self.song_view_data(&rows, &layout), x, y)
        } else {
            None
        };
        let clip = match hover {
            Some(SongSpot::Clip(c) | SongSpot::ClipEnd(c)) => Some(c),
            _ => None,
        };
        let lane = match hover {
            Some(SongSpot::LaneStep { lane, step }) => Some((lane, step)),
            _ => None,
        };
        let changed = (clip, lane, hover)
            != (self.song_panel.hovered_clip, self.song_panel.hovered_lane, self.song_panel.hovered);
        (self.song_panel.hovered_clip, self.song_panel.hovered_lane, self.song_panel.hovered) = (clip, lane, hover);
        changed
    }

    /// The tooltip of the clip or the lane's step under the mouse.
    pub(super) fn draw_song_tooltip(&self, canvas: &mut Canvas, scale: Scale) {
        if self.chrome.covered() {
            return;
        }
        let layout = self.song_layout((canvas.width(), canvas.height(), scale));
        let rows = self.song_rows();
        if let Some(text) = self.lane_tooltip() {
            let (x, y) = self.chrome.widgets.pointer;
            return view::draw_tooltip(canvas, &text, Rect::new(x, y, 0, 0), scale);
        }
        let Some(c) = self.song_panel.hovered_clip else { return };
        let Some(clip) = self.song().and_then(|s| s.clips.get(c)) else { return };
        let Some(rect) = layout.clip_rect(&self.song_view_data(&rows, &layout), c) else { return };
        view::draw_tooltip(canvas, &clip_label(&self.pattern_label(&clip.pattern_id), clip), rect, scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kits::KitSet;
    use crate::session::session_song::tests::{SIZE, session};
    use crate::session::session_song_drag::TAIL_MEASURES;
    use crate::song_view;
    use ordrumbox_core::Library;

    #[test]
    fn the_scroll_bars_and_the_wheel_reach_every_measure_and_row() {
        // 30 patterns, each on a row of its own, the last clip at measure 200.
        let patterns: Vec<String> = (0..30).map(|i| format!(r#"{{"name":"p{i}"}}"#)).collect();
        let clips: Vec<String> = (0..30)
            .map(|i| format!(r#"{{"pattern":"p{i}","startMeasure":{},"measureCount":1}}"#, i * 200 / 29))
            .collect();
        let json = format!(
            r#"{{"songs":[{{"name":"s","clips":[{}]}}],"patterns":[{}]}}"#,
            clips.join(","),
            patterns.join(",")
        );
        let mut s = Session::new(Library::parse(&json).unwrap().0, KitSet::empty(), Vec::new());
        s.toggle_song_view();
        // Measures 24 px wide, whatever the zoom the panel opens at.
        s.song_panel.zoom = song_view::MeasureZoom::new(24);
        let l = s.song_layout(SIZE);
        let rows = s.song_rows();
        assert!(rows.len() > l.visible_rows());
        let scroll = |s: &Session| s.song_view_data(&rows, &l).scroll;
        let (last_measure, last_row) =
            (201 + TAIL_MEASURES - l.visible_measures(), s.song_grid_rows() - l.visible_rows());

        // The measures' bar, dragged to its right end and back.
        // (Its thumb is held in the middle: its ends zoom, `session_song_zoom.rs`.)
        let bar = l.scroll_bar(Axis::Measures);
        let (start, len) = l.thumb(Axis::Measures, 0, l.visible_measures() as usize, 201 + TAIL_MEASURES as usize);
        assert!(s.song_click(SIZE, start + len / 2, bar.y + 1, Button::Left));
        assert!(s.mouse_move(SIZE, bar.x + bar.w + 50, bar.y, false));
        assert_eq!(scroll(&s), (last_measure, 0));
        s.mouse_move(SIZE, bar.x - 50, bar.y, false);
        assert_eq!(scroll(&s).0, 0);
        s.mouse_up();
        assert!(!s.mouse_move(SIZE, bar.x + bar.w, bar.y, false));

        // The rows' bar: a click on its end.
        let bar = l.scroll_bar(Axis::Rows);
        assert!(s.song_click(SIZE, bar.x + 1, bar.y + bar.h - 1, Button::Left));
        s.mouse_up();
        assert_eq!(scroll(&s), (0, last_row));

        // The wheel: sideways notches scroll the measures, Shift the rows.
        let inside = (l.grid.x + l.grid.w / 2, l.grid.y + l.grid.h / 2);
        assert!(s.song_wheel(SIZE, inside.0, inside.1, (-1000, 0), false));
        assert_eq!(scroll(&s), (last_measure, last_row));
        assert!(s.song_wheel(SIZE, inside.0, inside.1, (1000, 0), true));
        assert_eq!(scroll(&s), (last_measure, 0));
    }

    #[test]
    fn a_double_click_on_a_clip_opens_its_pattern() {
        let mut s = session();
        let l = s.song_layout(SIZE);
        let clip = (l.grid.x + song_view::LABEL_WIDTH + 12, l.body_top() + 11);
        assert_eq!((s.pattern_index, s.workspace), (0, Workspace::Song));

        // The first click selects the clip; the second, on it, opens pattern b.
        assert!(s.song_click(SIZE, clip.0, clip.1, Button::Left));
        assert!(s.song_release(SIZE));
        assert_eq!(s.selected_clips(), [0]);
        assert!(s.song_click(SIZE, clip.0, clip.1, Button::Left));
        assert!(s.chrome.widgets.dropdown().is_none());
        assert_eq!((s.pattern_index, s.workspace), (1, Workspace::Grid));

        // Two clicks too far apart are two clicks.
        s.toggle_song_view();
        s.song_panel.last_clip_click = None;
        s.pattern_index = 0;
        assert!(s.song_click(SIZE, clip.0, clip.1, Button::Left));
        s.song_release(SIZE);
        s.song_panel.last_clip_click = s.song_panel.last_clip_click.map(|(c, at)| (c, at - DOUBLE_CLICK));
        assert!(!s.song_double_click(SIZE, clip.0, clip.1));
        assert_eq!((s.pattern_index, s.workspace), (0, Workspace::Song));
    }
}
