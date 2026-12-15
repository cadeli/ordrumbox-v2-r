//! The lane under the piano roll's grid: the note setting the grid's lane
//! shows (`editors::LANES`), a bar per note of each step of the page, side by
//! side when several notes share a step. A press sets the note of the bar
//! pressed, a drag paints the bar it crosses, all of it one undo step; a
//! parameter lock painted to the bottom is cleared. The right button opens the
//! grid lane's menu; a drag of the strip above the lane sets its height.

use crate::canvas::Canvas;
use crate::editors::{self, Prop};
use crate::piano_roll::RollLayout;
use crate::scale::Scale;
use crate::view::{LaneGeometry, notes_at};
use ordrumbox_logic::UndoStep;

use super::Session;
use super::session_chrome::GridHold;
use super::session_lane::{LaneEdge, draw_lane_value_tooltip, lane_setting, lane_value};

/// A press on the piano roll's lane, held: the track and the setting it
/// paints, the step under the pointer, and its value.
#[derive(Debug, Clone, Copy)]
pub(super) struct RollLaneDrag {
    track: usize,
    prop: &'static Prop,
    step: i64,
    value: f64,
}

impl Session {
    /// The lane's geometry and track, when the roll shows a track.
    fn roll_lane(&self, layout: &RollLayout) -> Option<(LaneGeometry, usize)> {
        let t = self.editor_track()?;
        let track = self.track(t)?;
        let beat_count = self.pattern()?.beat_count();
        let geometry = layout.lane_geometry_at(
            track.steps_per_beat(),
            self.roll.window.first(),
            self.roll_shown_beats(),
            beat_count,
        );
        Some((geometry, t))
    }

    /// The note whose bar is at `(x, step)` of the lane.
    fn roll_lane_note(&self, t: usize, prop: &Prop, step: i64, geometry: &LaneGeometry, x: i32) -> Option<usize> {
        let track = self.track(t)?;
        let notes = notes_at(track, prop, step, track.steps_per_beat());
        let index = geometry.bar_at(x, notes.len());
        notes.get(index).map(|&(n, _)| n)
    }

    /// A press at `(x, y)` on the piano roll's lane: the note of the bar
    /// pressed takes the value pressed, and a drag begins; whether it was the
    /// lane's.
    pub(super) fn roll_lane_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let layout = self.roll_layout(size);
        let Some((geometry, t)) = self.roll_lane(&layout) else { return false };
        let Some(prop) = self.lane_prop() else { return false };
        let Some(step) = geometry.step_at(x, y) else { return false };
        let Some(note) = self.roll_lane_note(t, prop, step, &geometry, x) else { return false };
        let value = lane_value(prop, geometry.fraction(y));
        self.editor.start_gesture();
        self.chrome.grid_hold = Some(GridHold::RollLane(RollLaneDrag { track: t, prop, step, value }));
        self.roll_lane_paint(t, prop, note, value);
        true
    }

    /// The mouse moved with the piano roll's lane pressed: the bar under
    /// `(x, y)` takes the value under it; whether to redraw.
    pub(super) fn roll_lane_drag_move(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(GridHold::RollLane(drag)) = self.chrome.grid_hold else { return false };
        let layout = self.roll_layout(size);
        let Some((geometry, t)) = self.roll_lane(&layout) else { return false };
        if t != drag.track {
            return false;
        }
        let step = geometry.step_clamped(x);
        let value = lane_value(drag.prop, geometry.fraction(y));
        if (step, value) == (drag.step, drag.value) {
            return false;
        }
        let Some(note) = self.roll_lane_note(t, drag.prop, step, &geometry, x) else { return false };
        self.chrome.grid_hold = Some(GridHold::RollLane(RollLaneDrag { step, value, ..drag }));
        self.roll_lane_paint(t, drag.prop, note, value);
        true
    }

    /// Note `n` of track `t` takes `value` of setting `prop`, as one undo step.
    fn roll_lane_paint(&mut self, t: usize, prop: &'static Prop, n: usize, value: f64) {
        let Some(track) = self.track(t) else { return };
        let values = [(n, lane_setting(prop, value))];
        let desc = format!("Edit note {} on {}", prop.label.to_lowercase(), track.name);
        if self.editor.set_note_values(self.pattern_index, t, prop.key, &values, &desc, UndoStep::Joined) {
            self.edited();
        }
    }

    /// A right press at `(x, y)` on the piano roll's lane: the lane's menu
    /// opens; whether it was the lane's.
    pub(super) fn roll_lane_menu(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let layout = self.roll_layout(size);
        let Some((geometry, t)) = self.roll_lane(&layout) else { return false };
        let Some(prop) = self.lane_prop() else { return false };
        let Some(step) = geometry.step_at(x, y) else { return false };
        self.open_lane_menu(t, prop, step, x, y);
        true
    }

    /// A press at `(x, y)` on the strip above the piano roll's lane takes its
    /// top edge, which sets its height; whether it was there.
    pub(super) fn roll_lane_resize_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let layout = self.roll_layout(size);
        if !layout.lane_edge.contains(x, y) {
            return false;
        }
        self.lane_resize_hold(LaneEdge::Top, y, size.2.units(layout.lane.h), size.2);
        true
    }

    /// The bubble over the piano roll's lane: the value being painted, else
    /// the value of the bar under the pointer; whether one was drawn.
    pub(super) fn draw_roll_lane_tooltip(&self, canvas: &mut Canvas, scale: Scale) -> bool {
        let layout = self.roll_layout((canvas.width(), canvas.height(), scale));
        let Some((geometry, t)) = self.roll_lane(&layout) else { return false };
        let Some(prop) = self.lane_prop() else { return false };
        let (x, y) = self.chrome.widgets.pointer;
        let value = if let Some(GridHold::RollLane(drag)) = self.chrome.grid_hold {
            lane_setting(prop, drag.value)
        } else {
            let Some(step) = geometry.step_at(x, y) else { return false };
            let Some(n) = self.roll_lane_note(t, prop, step, &geometry, x) else { return false };
            let Some(note) = self.track(t).and_then(|track| track.notes.get(n)) else { return false };
            editors::note_lane_value(note, prop)
        };
        draw_lane_value_tooltip(canvas, x, layout.lane, scale, prop, value);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::session_panel::PanelKey;
    use super::*;
    use crate::kits::KitSet;
    use crate::panel::Id;
    use crate::piano_roll::RollSpot;
    use crate::test_support::{SIZE, click};
    use crate::ui_input::Button;
    use ordrumbox_core::Library;

    /// A pattern in the piano roll, two notes on its first step and one on its second.
    fn session() -> Session {
        let json = r#"{"patterns":[{"name":"p","beatCount":8,"tracks":[{"name":"KICK","notes":[
            {"beat":0,"pitch":0},{"beat":0,"pitch":7},{"beat":1,"pitch":0}]}]}]}"#;
        let mut s = Session::new(Library::parse(json).unwrap().0, KitSet::empty(), Vec::new());
        s.set_size(SIZE);
        s.toggle_piano_roll();
        s
    }

    fn velocities(s: &Session) -> Vec<f64> {
        s.track(0).unwrap().notes.iter().map(|n| n.velocity).collect()
    }

    /// The middle of bar `bar` of `count` on the first step of the page, at
    /// `fraction` of the lane's height.
    fn bar(s: &Session, bar: usize, count: usize, fraction: f64) -> (i32, i32) {
        let layout = s.roll_layout(SIZE);
        let view = s.roll_view(&layout).unwrap();
        let geometry = layout.lane_geometry(&view);
        let (bar, count) = (bar as i32, count as i32);
        let x = layout.lane.x + (2 * bar + 1) * layout.cell / (2 * count);
        let y = layout.lane.y + layout.lane.h - (fraction * f64::from(layout.lane.h)) as i32;
        assert_eq!(geometry.bar_at(x, count as usize), bar as usize, "the middle of bar {bar}");
        (x, y.min(layout.lane.y + layout.lane.h - 1))
    }

    /// Option `i` of the open menu.
    fn choose(s: &mut Session, i: usize) {
        for _ in 0..i {
            s.panel_key(SIZE, PanelKey::Down, false, false);
        }
        s.panel_key(SIZE, PanelKey::Enter, false, false);
    }

    #[test]
    fn the_lane_sits_under_the_scroll_bar() {
        let s = session();
        let layout = s.roll_layout(SIZE);
        assert!(layout.lane.y >= layout.bar.y + layout.bar.h, "under the bar");
        assert_eq!(layout.lane.h, crate::view::MIN_LANE * SIZE.2);
        assert!(layout.lane_edge.y + layout.lane_edge.h == layout.lane.y);
        let view = s.roll_view(&layout).unwrap();
        let (x, y) = bar(&s, 0, 2, 0.5);
        assert_eq!(layout.spot_at(&view, x, y), Some(RollSpot::Lane(0)));
        assert_eq!(layout.spot_at(&view, x, layout.lane_edge.y + 1), Some(RollSpot::LaneEdge));
    }

    #[test]
    fn a_press_sets_the_note_of_the_bar_pressed() {
        let mut s = session();
        let (x, y) = bar(&s, 0, 2, 0.5);
        assert!(s.roll_click(SIZE, x, y, Button::Left));
        s.mouse_up();
        let v = velocities(&s);
        assert!((v[0] - 0.5).abs() <= 0.02, "half the lane's height: {v:?}");
        assert_eq!(v[1], 0.8, "the other note of the step stays");
        s.editor.set_clock(Some(1000.0));
        let (x, y) = bar(&s, 1, 2, 1.0);
        assert!(s.roll_click(SIZE, x, y, Button::Left));
        s.mouse_up();
        let v = velocities(&s);
        assert!((v[1] - 1.0).abs() <= 0.02, "the second bar: {v:?}");
        assert!((v[0] - 0.5).abs() <= 0.02, "the first stays");
    }

    #[test]
    fn a_drag_paints_the_bar_it_crosses_in_one_undo_step() {
        let mut s = session();
        let (x0, y) = bar(&s, 0, 2, 0.25);
        assert!(s.roll_click(SIZE, x0, y, Button::Left));
        let step = s.roll_layout(SIZE).cell * 4;
        assert!(s.mouse_move(SIZE, x0 + step, y, false));
        s.mouse_up();
        let v = velocities(&s);
        assert!(v[0] < 0.3, "the first bar painted: {v:?}");
        assert!(v[2] < 0.3, "the next step's note, crossed: {v:?}");
        assert_eq!(v[1], 0.8, "the other bar of the first step stays");
        s.undo();
        assert_eq!(velocities(&s), [0.8; 3], "the drag is one undo step");
    }

    #[test]
    fn the_menu_resets_the_step_or_all_notes() {
        let mut s = session();
        let (x, y) = bar(&s, 0, 2, 0.2);
        assert!(s.roll_click(SIZE, x, y, Button::Left));
        s.mouse_up();
        assert!(s.roll_click(SIZE, x, y, Button::Right));
        choose(&mut s, 0);
        assert_eq!(velocities(&s), [0.8; 3], "the step's notes back to the default");
    }

    #[test]
    fn the_list_picks_the_setting_of_the_rolls_lane() {
        let mut s = session();
        let layout = s.roll_layout(SIZE);
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        let list = crate::panel::find(&items, Id::LaneList).expect("the lane's list");
        assert_eq!(list.rect, layout.lane_select_rect());
        assert!(click(&mut s, list.rect.x + 2, list.rect.y + 2));
        choose(&mut s, 2);
        assert_eq!(s.editors.lane, 2);
        let (x, y) = bar(&s, 0, 2, 1.0);
        assert!(s.roll_click(SIZE, x, y, Button::Left));
        s.mouse_up();
        assert_eq!(s.track(0).unwrap().notes[0].retrigger_count, 16);
        assert_eq!(s.track(0).unwrap().notes[1].retrigger_count, 1, "the other bar stays");
    }

    #[test]
    fn a_drag_of_the_top_edge_sets_the_height_without_moving_the_bar() {
        let mut s = session();
        let before = s.roll_layout(SIZE);
        let edge = before.lane_edge;
        let (x, y) = (edge.x + edge.w / 2, edge.y + edge.h / 2);
        assert!(s.roll_click(SIZE, x, y, Button::Left));
        s.mouse_move(SIZE, x, y - 40, false);
        s.mouse_up();
        let after = s.roll_layout(SIZE);
        assert!(after.lane.h > before.lane.h, "taller");
        assert_eq!(after.lane_select_rect().x, before.lane_select_rect().x, "the list keeps its column");
        assert!(after.bar.y >= after.grid.y + after.grid.h, "the bar stays under the grid");
    }
}
