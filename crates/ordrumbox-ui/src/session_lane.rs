//! The lane under the grid: one note setting of the track editor's track
//! (velocity, chance, retriggers, pan, the parameter locks...:
//! `editors::LANES`), a bar per step. A press on a bar sets the setting of
//! the notes of its step to the height pressed; a drag paints the bars it
//! crosses, the steps between two moves taking the values between, all of it
//! one undo step. A parameter lock painted to the bottom is cleared. A bubble
//! gives the value being painted, or that of the bar under the pointer; the
//! right button opens a menu to put a step's notes, or all the track's, back
//! to the setting's default.

use crate::canvas::Canvas;
use crate::scale::Scale;
use ordrumbox_core::num;
use ordrumbox_core::steps::absolute_step;
use ordrumbox_logic::UndoStep;

use super::Session;
use super::session_chrome::GridHold;
use crate::editors::{self, LANES, Prop};
use crate::menu_action::LaneAction;
use crate::panel::{Dropdown, Id, Rect};
use crate::view;

/// A press on the lane, held: the track and the setting it paints, and the
/// last step painted and its value.
#[derive(Debug, Clone, Copy)]
pub(super) struct LaneDrag {
    track: usize,
    prop: &'static Prop,
    step: i64,
    value: f64,
}

/// The edge of a lane that a drag takes to set its height: the grid's
/// lane hangs under the rows and grows down from its bottom edge, the piano
/// roll's keeps the bottom and grows up from its top edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LaneEdge {
    Top,
    Bottom,
}

/// A lane's edge pressed: which, where, and how tall the lane was (scale units).
#[derive(Debug, Clone, Copy)]
pub(super) struct LaneResize {
    edge: LaneEdge,
    y: i32,
    height: i32,
    scale: Scale,
}

impl Session {
    /// A press at `(x, y)` on the strip under the lane takes its bottom
    /// edge, which sets its height; whether it was there.
    pub fn grid_lane_resize_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(layout) = self.grid_layout(size) else { return false };
        if !layout.lane_edge_rect().contains(x, y) {
            return false;
        }
        let scale = size.2;
        self.lane_resize_hold(LaneEdge::Bottom, y, scale.units(layout.lane_rect().h), scale);
        true
    }

    /// A lane's `edge` pressed at `y`, with `height` its bars' height now.
    pub(super) fn lane_resize_hold(&mut self, edge: LaneEdge, y: i32, height: i32, scale: Scale) {
        self.chrome.grid_hold = Some(GridHold::LaneResize(LaneResize { edge, y, height, scale }));
    }

    /// The mouse moved to `y` with a lane's edge held: the lane as much
    /// taller as the pointer went away from it (up from the top edge, down
    /// from the bottom one); whether to redraw.
    pub(super) fn grid_lane_resize_move(&mut self, y: i32) -> bool {
        let Some(GridHold::LaneResize(LaneResize { edge, y: from, height, scale })) = self.chrome.grid_hold else {
            return false;
        };
        let moved = match edge {
            LaneEdge::Top => scale.units(from - y),
            LaneEdge::Bottom => scale.units(y - from),
        };
        let wanted = Some((height + moved).clamp(view::MIN_LANE, view::MAX_LANE_SET));
        let changed = wanted != self.chrome.lane_height;
        self.chrome.lane_height = wanted;
        changed
    }

    /// The lane's setting (velocity, chance...).
    pub(super) fn lane_prop(&self) -> Option<&'static Prop> {
        editors::lane_prop(usize::from(self.editors.lane))
    }

    /// Pick the lane's setting from the list's value.
    pub(super) fn set_lane(&mut self, value: &str) {
        if let Ok(lane) = value.parse::<u8>()
            && usize::from(lane) < LANES.len()
        {
            self.editors.lane = lane;
        }
    }

    /// A press at `(x, y)` on the lane's bars: their notes take the value
    /// pressed, and a drag begins; whether it was the lane's.
    pub fn lane_press(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(layout) = self.grid_layout(size) else { return false };
        let (Some(t), Some(prop)) = (self.editor_track(), self.lane_prop()) else { return false };
        let Some(track) = self.track(t) else { return false };
        let spb = track.steps_per_beat();
        let geometry = layout.lane_geometry(spb);
        let Some(step) = geometry.step_at(x, y) else { return false };
        let value = lane_value(prop, geometry.fraction(y));
        self.chrome.grid_hold = Some(GridHold::Lane(LaneDrag { track: t, prop, step, value }));
        self.lane_paint(t, prop, spb, [(step, value), (step, value)]);
        true
    }

    /// The mouse moved with the lane pressed: the bars from the last step
    /// painted to the one under `(x, y)`; whether to redraw.
    pub(super) fn lane_drag_move(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(GridHold::Lane(drag)) = self.chrome.grid_hold else { return false };
        let Some(layout) = self.grid_layout(size) else { return false };
        let Some(track) = self.track(drag.track) else { return false };
        let spb = track.steps_per_beat();
        let geometry = layout.lane_geometry(spb);
        let step = geometry.step_clamped(x);
        let value = lane_value(drag.prop, geometry.fraction(y));
        if (step, value) == (drag.step, drag.value) {
            return false;
        }
        self.chrome.grid_hold = Some(GridHold::Lane(LaneDrag { step, value, ..drag }));
        self.lane_paint(drag.track, drag.prop, spb, [(drag.step, drag.value), (step, value)]);
        true
    }

    /// The bubble over the lane: the value being painted, else the value of
    /// the bar under the pointer; whether one was drawn.
    pub(super) fn draw_lane_tooltip(&self, canvas: &mut Canvas, scale: Scale) -> bool {
        if self.chrome.covered() {
            return false;
        }
        if self.piano_roll_open() {
            return self.draw_roll_lane_tooltip(canvas, scale);
        }
        let Some(layout) = self.grid_layout((canvas.width(), canvas.height(), scale)) else { return false };
        let (Some(t), Some(prop)) = (self.editor_track(), self.lane_prop()) else { return false };
        let Some(track) = self.track(t) else { return false };
        let (x, y) = self.chrome.widgets.pointer;
        let spb = track.steps_per_beat();
        let value = if let Some(GridHold::Lane(drag)) = self.chrome.grid_hold {
            lane_setting(prop, drag.value)
        } else {
            let geometry = layout.lane_geometry(spb);
            let Some(step) = geometry.step_at(x, y) else { return false };
            let note = track.notes.iter().find(|n| absolute_step(n.beat, n.step, spb) == step);
            let Some(note) = note else { return false };
            editors::note_lane_value(note, prop)
        };
        draw_lane_value_tooltip(canvas, x, layout.lane_rect(), scale, prop, value);
        true
    }

    /// A right press at `(x, y)` on the lane's bars: its menu opens; whether
    /// it was the lane's.
    pub fn grid_lane_menu(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(layout) = self.grid_layout(size) else { return false };
        let (Some(t), Some(prop)) = (self.editor_track(), self.lane_prop()) else { return false };
        let Some(track) = self.track(t) else { return false };
        let spb = track.steps_per_beat();
        let Some(step) = layout.lane_geometry(spb).step_at(x, y) else { return false };
        self.open_lane_menu(t, prop, step, x, y);
        true
    }

    /// Open the lane's menu at `(x, y)`, for the notes of step `at` of track `t`.
    pub(super) fn open_lane_menu(&mut self, t: usize, prop: &'static Prop, at: i64, x: i32, y: i32) {
        let Some(track) = self.track(t) else { return };
        let title = format!("{} - {}", track.name, prop.label);
        let lines = [
            (LaneAction::ResetStep(at), "Reset this step".to_owned()),
            (LaneAction::ResetAll, "Reset all notes".to_owned()),
            (LaneAction::AutoHeight, "Automatic height".to_owned()),
        ];
        self.chrome.widgets.open_dropdown(Dropdown::menu(Id::LaneMenu, x, y, title, lines));
    }

    /// An action of the lane's menu: the notes of a step, or every note of
    /// the track, back to the default setting; or the lane's height automatic.
    pub(super) fn lane_menu_pick(&mut self, action: LaneAction) {
        let only = match action {
            LaneAction::AutoHeight => {
                self.chrome.lane_height = None;
                return;
            }
            LaneAction::ResetStep(at) => Some(at),
            LaneAction::ResetAll => None,
        };
        let (Some(t), Some(prop)) = (self.editor_track(), self.lane_prop()) else { return };
        let Some(track) = self.track(t) else { return };
        let spb = track.steps_per_beat();
        let default = lane_default(prop);
        let values: Vec<(usize, Option<f64>)> = track
            .notes
            .iter()
            .enumerate()
            .filter(|(_, note)| only.is_none_or(|at| absolute_step(note.beat, note.step, spb) == at))
            .map(|(n, _)| (n, default))
            .collect();
        let desc = format!("Reset note {} on {}", prop.label.to_lowercase(), track.name);
        let label = prop.label.to_lowercase();
        if self.editor.set_note_values(self.pattern_index, t, prop.key, &values, &desc, UndoStep::Own) {
            self.edited();
            self.message = format!("{label} reset on {}", notes_count(values.len()));
        } else {
            self.message = format!("no note {label} to reset");
        }
    }

    /// The notes of track `t` from absolute step `from` to `to` (each a step
    /// and a value) take the values between, each its step's.
    fn lane_paint(&mut self, t: usize, prop: &'static Prop, spb: i32, [from, to]: [(i64, f64); 2]) {
        let Some(track) = self.track(t) else { return };
        let (low, high) = (from.0.min(to.0), from.0.max(to.0));
        let values: Vec<(usize, Option<f64>)> = track
            .notes
            .iter()
            .enumerate()
            .filter_map(|(n, note)| {
                let step = absolute_step(note.beat, note.step, spb);
                (low..=high).contains(&step).then(|| (n, lane_setting(prop, between(from, to, step, prop))))
            })
            .collect();
        if values.is_empty() {
            return;
        }
        let desc = format!("Edit note {} on {}", prop.label.to_lowercase(), track.name);
        if self.editor.set_note_values(self.pattern_index, t, prop.key, &values, &desc, UndoStep::Joined) {
            self.edited();
        }
    }
}

/// The default of lane setting `prop`: a parameter lock has none (`None`).
fn lane_default(prop: &Prop) -> Option<f64> {
    if editors::is_lock(prop) { None } else { Some(editors::note_default(prop.key, prop.min)) }
}

/// `1 note`, `3 notes`.
fn notes_count(count: usize) -> String {
    if count == 1 { "1 note".to_owned() } else { format!("{count} notes") }
}

/// What a note's `prop` is set to by a painted `value`: a parameter lock at
/// the bottom of the lane is cleared (`None`).
pub(super) fn lane_setting(prop: &Prop, value: f64) -> Option<f64> {
    (!(editors::is_lock(prop) && value <= prop.min)).then_some(value)
}

/// The value of setting `prop` at `fraction` of the lane's height, on its steps.
pub(super) fn lane_value(prop: &Prop, fraction: f64) -> f64 {
    snap(prop, prop.min + fraction * (prop.max - prop.min))
}

/// The bubble over the lane's `lane` rect at `x`: `value` of `prop`, or that
/// the note's lock is off (`None`).
pub(super) fn draw_lane_value_tooltip(
    canvas: &mut Canvas,
    x: i32,
    lane: Rect,
    scale: Scale,
    prop: &Prop,
    value: Option<f64>,
) {
    let text = match value {
        Some(value) => format!("{} {}", prop.label, prop.format.value(value, "")),
        None => format!("{} off", prop.label),
    };
    view::draw_tooltip(canvas, &text, Rect::new(x, lane.y, 0, lane.h), scale);
}

/// `value` on the steps of `prop`, in its range.
fn snap(prop: &Prop, value: f64) -> f64 {
    let stepped = if prop.step > 0.0 { (value / prop.step).round() * prop.step } else { value };
    // Two decimals at most, as the note's settings are saved.
    num::round2(stepped).clamp(prop.min, prop.max)
}

/// The value at `step` on the line from `from` to `to` (step, value).
fn between(from: (i64, f64), to: (i64, f64), step: i64, prop: &Prop) -> f64 {
    if from.0 == to.0 {
        return to.1;
    }
    let at = (step - from.0) as f64 / (to.0 - from.0) as f64;
    snap(prop, from.1 + at * (to.1 - from.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kits::KitSet;
    use ordrumbox_core::Library;
    use ordrumbox_logic::block::StepAt;

    use crate::test_support::{SIZE, click};

    fn session() -> Session {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","tracks":[
                {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]},
                {"name":"SNARE","notes":[{"beat":1}]}]}]}"#,
        )
        .unwrap();
        let mut s = Session::new(library, KitSet::empty(), Vec::new());
        s.set_size(SIZE);
        s.editor.set_clock(Some(0.0));
        s
    }

    /// The middle of the bar of beat `beat` (a track of 4 steps per beat), at
    /// `fraction` of the lane's height.
    fn bar(s: &Session, beat: i32, fraction: f64) -> (i32, i32) {
        let layout = s.grid_layout(SIZE).expect("the grid is shown");
        let lane = layout.lane_rect();
        let x = layout.cell_rect(0, beat, 0, s.track(0).unwrap()).unwrap().x + 2;
        let y = lane.y + lane.h - (fraction * f64::from(lane.h)) as i32;
        (x, y.min(lane.y + lane.h - 1))
    }

    fn velocities(s: &Session, t: usize) -> Vec<f64> {
        s.track(t).unwrap().notes.iter().map(|n| n.velocity).collect()
    }

    #[test]
    fn a_press_sets_the_notes_of_its_step() {
        let mut s = session();
        let (x, y) = bar(&s, 1, 0.5);
        assert!(s.lane_press(SIZE, x, y));
        s.mouse_up();
        let v = velocities(&s, 0);
        assert!((v[1] - 0.5).abs() <= 0.02, "half the lane's height: {v:?}");
        assert_eq!([v[0], v[2], v[3]], [0.8; 3], "only the step pressed, of the first track without a cursor");
        assert_eq!(velocities(&s, 1), [0.8]);
    }

    #[test]
    fn a_drag_paints_the_steps_between_in_one_undo_step() {
        let mut s = session();
        let (x0, y0) = bar(&s, 0, 0.0);
        let (x3, y3) = bar(&s, 3, 1.0);
        assert!(s.lane_press(SIZE, x0, y0));
        assert!(s.mouse_move(SIZE, x3, y3, false));
        s.mouse_up();
        let v = velocities(&s, 0);
        assert_eq!((v[0], v[3]), (0.0, 1.0));
        assert!(v[0] < v[1] && v[1] < v[2] && v[2] < v[3], "the steps between take the values between: {v:?}");
        s.undo();
        assert_eq!(velocities(&s, 0), [0.8; 4]);
    }

    #[test]
    fn the_lane_follows_its_list_and_the_cursor() {
        let mut s = session();
        s.selection.cursor = Some(StepAt { track: 1, beat: 0, step: 0 });
        let list = s.grid_layout(SIZE).expect("the grid is shown").lane_list_rect();
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        assert_eq!(crate::panel::find(&items, Id::LaneList).map(|item| item.rect), Some(list));
        assert!(click(&mut s, list.x + 2, list.y + 2));
        choose(&mut s, 2);
        assert_eq!(s.editors.lane, 2);
        let (x, y) = bar(&s, 1, 1.0);
        assert!(s.lane_press(SIZE, x, y));
        s.mouse_up();
        assert_eq!(s.track(1).unwrap().notes[0].retrigger_count, 16);
        assert_eq!(s.track(0).unwrap().notes[1].retrigger_count, 1);
    }

    #[test]
    fn a_lock_is_set_by_a_bar_and_cleared_at_the_bottom() {
        let mut s = session();
        s.editors.lane = LANES.iter().position(|(key, _)| *key == "filterLock").expect("a filter lane") as u8;
        let locks = |s: &Session| s.track(0).unwrap().notes.iter().map(|n| n.filter_lock).collect::<Vec<_>>();
        assert_eq!(locks(&s), [None; 4], "no lock to begin with");
        let (x, y) = bar(&s, 1, 0.5);
        assert!(s.lane_press(SIZE, x, y));
        s.mouse_up();
        let locked = locks(&s);
        assert!(locked[1].is_some_and(|v| (v - 0.5).abs() <= 0.02), "half the lane's height: {locked:?}");
        assert_eq!([locked[0], locked[2], locked[3]], [None; 3], "only the step pressed");
        // A second gesture, past the coalescing window: its own undo step.
        s.editor.set_clock(Some(1000.0));
        let (x, y) = bar(&s, 1, 0.0);
        assert!(s.lane_press(SIZE, x, y));
        s.mouse_up();
        assert_eq!(locks(&s), [None; 4], "painted to the bottom, the lock is cleared");
        s.undo();
        assert!(locks(&s)[1].is_some(), "the clearing is one undo step");
    }

    #[test]
    fn a_press_beside_the_bars_is_not_the_lanes() {
        let mut s = session();
        let layout = s.grid_layout(SIZE).expect("the grid is shown");
        let lane = layout.lane_rect();
        assert!(!s.lane_press(SIZE, lane.x - 2, lane.y + 2));
        assert!(!s.lane_press(SIZE, lane.x + 2, lane.y - 2));
        assert!(layout.lane_list_rect().y > layout.add_track_rect().y, "under the add-track button");
    }

    #[test]
    fn the_lane_follows_the_rows_with_its_list_at_its_foot() {
        let mut s = session();
        let before = s.grid_layout(SIZE).expect("the grid is shown");
        let list = before.lane_list_rect();
        let name = before.lane_name_rect();
        let lane = before.lane_rect();
        assert!(name.y >= lane.y && name.y + name.h == list.y, "above the list, beside the bars");
        assert!(lane.y >= before.add_track_rect().y + before.add_track_rect().h, "under the add-track button");
        assert!(lane.y <= list.y && lane.y + lane.h == list.y + list.h);
        for _ in 0..12 {
            s.add_track_named("CLAP");
        }
        let after = s.grid_layout(SIZE).expect("the grid is shown");
        let (lane_after, list_after) = (after.lane_rect(), after.lane_list_rect());
        assert!(lane_after.y > lane.y, "down with the rows");
        assert_eq!(list_after.y + list_after.h, lane_after.y + lane_after.h, "the list at the bars' foot");
        assert_eq!(after.lane_name_rect().y + name.h, list_after.y, "the name above the list");
        assert!(lane_after.h <= lane.h && lane_after.h >= list.h);
        assert!(lane_after.y >= after.add_track_rect().y + after.add_track_rect().h);
    }

    #[test]
    fn the_lane_stays_short_by_itself_in_a_tall_window() {
        let s = session();
        let (width, height, scale) = (SIZE.0, 3 * SIZE.1, SIZE.2);
        let layout = s.grid_layout((width, height, scale)).expect("the grid is shown");
        let lane = layout.lane_rect();
        assert_eq!(lane.h, crate::view::MAX_LANE * scale, "no taller than its cap");
        assert_eq!(lane.y + lane.h, layout.lane_list_rect().y + layout.lane_list_rect().h, "the list at its foot");
        let under = layout.add_track_rect().y + layout.add_track_rect().h;
        assert!(lane.y >= under && lane.y - under < 10 * scale, "just under the add-track button");
    }

    /// Option `i` of the open menu.
    fn choose(s: &mut Session, i: usize) {
        use super::super::session_panel::PanelKey;
        for _ in 0..i {
            s.panel_key(SIZE, PanelKey::Down, false, false);
        }
        s.panel_key(SIZE, PanelKey::Enter, false, false);
    }

    #[test]
    fn the_pitch_lane_sets_whole_semitones_around_the_middle() {
        let mut s = session();
        s.editors.lane = LANES.iter().position(|(key, _)| *key == "pitch").expect("a pitch lane") as u8;
        let (x, y) = bar(&s, 1, 1.0);
        assert!(s.lane_press(SIZE, x, y));
        s.mouse_up();
        let pitches: Vec<f64> = s.track(0).unwrap().notes.iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, [0.0, 24.0, 0.0, 0.0]);
    }

    #[test]
    fn the_menu_resets_a_step_or_all_the_notes_in_one_undo_step() {
        let mut s = session();
        for beat in [0, 1, 2] {
            let (x, y) = bar(&s, beat, 0.2);
            assert!(s.lane_press(SIZE, x, y));
            s.mouse_up();
            s.editor.set_clock(Some(1000.0 * f64::from(beat + 1)));
        }
        assert!(velocities(&s, 0)[..3].iter().all(|v| *v < 0.3));
        let (x, y) = bar(&s, 1, 0.5);
        assert!(s.grid_lane_menu(SIZE, x, y));
        choose(&mut s, 0);
        assert_eq!(velocities(&s, 0)[1], 0.8, "this step is back to the default");
        assert!(velocities(&s, 0)[0] < 0.3, "the others stay");
        assert!(s.grid_lane_menu(SIZE, x, y));
        choose(&mut s, 1);
        assert_eq!(velocities(&s, 0), [0.8; 4]);
        s.undo();
        assert_eq!(velocities(&s, 0)[1], 0.8);
        assert!(velocities(&s, 0)[0] < 0.3, "one undo step for the whole reset");
        assert!(!s.grid_lane_menu(SIZE, 1, 1), "outside the lane, no lane menu");
    }

    #[test]
    fn a_reset_clears_a_lock() {
        let mut s = session();
        s.editors.lane = LANES.iter().position(|(key, _)| *key == "filterLock").expect("a filter lane") as u8;
        let (x, y) = bar(&s, 1, 0.5);
        assert!(s.lane_press(SIZE, x, y));
        s.mouse_up();
        assert!(s.track(0).unwrap().notes[1].filter_lock.is_some());
        assert!(s.grid_lane_menu(SIZE, x, y));
        choose(&mut s, 1);
        assert!(s.track(0).unwrap().notes.iter().all(|n| n.filter_lock.is_none()));
    }

    /// Whether the lane's bubble was drawn, over an empty window.
    fn bubble(s: &Session) -> bool {
        let (w, h, scale) = SIZE;
        let mut pixels = vec![0; (w * h) as usize];
        let drawn = s.draw_lane_tooltip(&mut Canvas::new(&mut pixels, w as usize, h as usize), scale);
        assert_eq!(drawn, pixels.iter().any(|p| *p != 0), "it draws what it says");
        drawn
    }

    #[test]
    fn a_bubble_gives_the_value_painted_or_under_the_pointer() {
        let mut s = session();
        let (x, y) = bar(&s, 1, 0.5);
        s.chrome.widgets.pointer = (x, y);
        assert!(bubble(&s), "over a bar");
        // Over a step without a note: nothing.
        let layout = s.grid_layout(SIZE).unwrap();
        s.chrome.widgets.pointer = (layout.cell_rect(0, 1, 2, s.track(0).unwrap()).unwrap().x + 2, y);
        assert!(!bubble(&s));
        // While painting, the value being set.
        assert!(s.lane_press(SIZE, x, y));
        assert!(bubble(&s));
    }

    #[test]
    fn a_drag_of_the_bottom_edge_sets_the_lane_height_and_the_menu_resets_it() {
        let mut s = session();
        let before = s.grid_layout(SIZE).unwrap();
        let edge = before.lane_edge_rect();
        let (x, y) = (edge.x + edge.w / 2, edge.y + edge.h / 2);
        assert!(s.grid_lane_resize_press(SIZE, x, y));
        assert!(s.grid_lane_resize_move(y + 40), "going down makes it taller");
        s.mouse_up();
        let after = s.grid_layout(SIZE).unwrap();
        let (b, a) = (before.lane_rect().h, after.lane_rect().h);
        assert!(a > b || a == b && s.chrome.lane_height.is_some(), "taller, or already as tall as the room allows");
        // The bars keep their top; the list follows their foot.
        assert_eq!(before.lane_rect().y, after.lane_rect().y);
        assert_eq!(after.lane_list_rect().y - before.lane_list_rect().y, a - b);
        // Up as far as it goes: the tabs' height.
        assert!(s.grid_lane_resize_press(SIZE, x, after.lane_edge_rect().y + 1));
        s.grid_lane_resize_move(-5000);
        s.mouse_up();
        assert_eq!(s.chrome.lane_height, Some(view::MIN_LANE));
        assert!(s.grid_layout(SIZE).unwrap().lane_rect().h <= view::MIN_LANE * SIZE.2);
        let (x, y) = bar(&s, 1, 0.5);
        assert!(s.grid_lane_menu(SIZE, x, y));
        choose(&mut s, 2);
        assert_eq!(s.chrome.lane_height, None, "automatic again");
        assert_eq!(s.grid_layout(SIZE).unwrap().lane_rect(), before.lane_rect());
    }
}
