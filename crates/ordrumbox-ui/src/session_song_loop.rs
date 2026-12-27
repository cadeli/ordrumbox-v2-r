//! The song's loop set on the ruler: a drag selects the steps it plays (and
//! turns it on), whole measures, beats or steps as fine as the zoom shows
//! them; a drag on one of its ends moves that end, on or off as it is. A
//! click without a drag only puts the cursor on the measure clicked: the
//! loop is turned off with Ctrl+L, not lost to a click. A right-click opens
//! the ruler's menu: turn the loop on or off, remove it, and insert, delete
//! or repeat measures.

use super::Session;
use super::session_song_panel::Gesture;
use super::session_transport::NO_LOOP;
use crate::edge::Edge;
use crate::gesture::is_drag_start_along;
use crate::menu;
use crate::menu_action::{LoopAction, LoopTarget};
use crate::panel::{Dropdown, Id};
use crate::scale::Scale;
use ordrumbox_core::automation::STEPS_PER_MEASURE;
use ordrumbox_core::song::shown_measure;

/// A press on the ruler, held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LoopDrag {
    /// A new loop from step `anchor`, pressed at `press_x` on measure
    /// `measure`; `started` once the pointer has really moved.
    New { anchor: u32, press_x: i32, measure: u32, is_started: bool },
    /// An end of the loop, moved.
    End(Edge),
}

impl Session {
    /// A press on the ruler at `x`, on measure `measure`: a new loop or, a click, none.
    pub(super) fn press_ruler(&mut self, size: (i32, i32, Scale), x: i32, measure: u32) {
        let layout = self.song_layout(size);
        let first = self.song_scroll(&layout, self.song_grid_rows()).0;
        let anchor = layout.step_at(x, first);
        self.song_panel.hold(Gesture::Loop(LoopDrag::New { anchor, press_x: x, measure, is_started: false }));
    }

    /// A press on an end of the loop: a drag moves it.
    pub(super) fn press_loop_end(&mut self, edge: Edge) {
        self.song_panel.hold(Gesture::Loop(LoopDrag::End(edge)));
    }

    /// The pointer at `x` while the ruler is pressed: the loop selected, or
    /// its end moved, on the zoom's lines; whether it changed.
    pub(super) fn loop_drag_move(&mut self, size: (i32, i32, Scale), x: i32) -> bool {
        let Some(&Gesture::Loop(drag)) = self.song_panel.gesture() else { return false };
        let layout = self.song_layout(size);
        let first = self.song_scroll(&layout, self.song_grid_rows()).0;
        let snap = layout.snap_steps();
        let total = self.song().map_or(1, |song| song.length_measures().max(1.0).ceil() as u32) * STEPS_PER_MEASURE;
        let before = self.song_loop_marks();
        let region = match drag {
            LoopDrag::New { anchor, press_x, measure, is_started } => {
                let is_started = is_started || is_drag_start_along(press_x, x);
                self.song_panel.hold(Gesture::Loop(LoopDrag::New { anchor, press_x, measure, is_started }));
                if !is_started {
                    return false;
                }
                let step = layout.step_at(x, first).min(total - 1);
                let (low, high) = (anchor.min(step), anchor.max(step));
                Some((low / snap * snap, ((high / snap + 1) * snap).min(total)))
            }
            LoopDrag::End(edge) => before.and_then(|(start, end)| {
                let line = layout.loop_line_at(x, first, snap, total);
                let (start, end, edge) = edge.moved_to((start, end), line);
                self.song_panel.hold(Gesture::Loop(LoopDrag::End(edge)));
                (start < end).then_some((start, end))
            }),
        };
        match (region, drag) {
            (Some(_), _) if region == before => false,
            (Some((start, end)), LoopDrag::New { .. }) => {
                self.set_song_loop(start, end);
                true
            }
            (Some((start, end)), LoopDrag::End(_)) => {
                self.move_song_loop(start, end);
                true
            }
            (None, _) => false,
        }
    }

    /// A right-click on the ruler at `(x, y)`, on measure `measure` (`None`:
    /// on an end of the loop): the loop's switches, and the measures inserted,
    /// deleted or repeated there.
    pub(super) fn loop_menu(&mut self, target: LoopTarget, measure: Option<u32>, x: i32, y: i32) {
        let mut lines = Vec::new();
        if self.has_loop(target) {
            let toggle = if self.transport.is_loop_on { "Turn the loop off" } else { "Turn the loop on" };
            lines.push((LoopAction::Toggle(target), toggle.to_owned()));
            lines.push((LoopAction::Clear(target), "Clear the loop".to_owned()));
        }
        if let Some(measure) = measure {
            let shown = shown_measure(measure);
            lines.push((LoopAction::InsertMeasure(measure), format!("Insert a measure at {shown}")));
            lines.push((
                LoopAction::DeleteMeasures { first: measure, end: measure + 1 },
                format!("Delete measure {shown}"),
            ));
        }
        if let Some((first, end)) = self.loop_measures_span().filter(|_| target == LoopTarget::Song) {
            let span = format!("{}-{end}", first + 1);
            lines.push((LoopAction::RepeatMeasures { first, end }, format!("Repeat measures {span}")));
            lines.push((LoopAction::DeleteMeasures { first, end }, format!("Delete measures {span}")));
        }
        if lines.is_empty() {
            self.message = NO_LOOP.into();
            return;
        }
        let shortcuts: Vec<&str> = lines
            .iter()
            .map(|(action, _)| if matches!(action, LoopAction::Toggle(_)) { "Ctrl+L" } else { "" })
            .collect();
        let shortcuts = menu::shown_shortcuts(&shortcuts);
        let menu = Dropdown::menu(Id::SongMenu, x, y, "Ruler".into(), lines);
        self.chrome.widgets.open_dropdown(menu.with_shortcuts(shortcuts));
    }

    /// The whole measures the song's loop touches, `first..end`.
    fn loop_measures_span(&self) -> Option<(u32, u32)> {
        let (first, end) = self.song_loop_marks()?;
        Some((first / STEPS_PER_MEASURE, end.div_ceil(STEPS_PER_MEASURE)))
    }

    /// A line of the loop's menu.
    pub(super) fn loop_menu_pick(&mut self, action: LoopAction) {
        match action {
            LoopAction::Toggle(target) => self.toggle_loop(target),
            LoopAction::Clear(target) => self.clear_loop(target),
            LoopAction::InsertMeasure(measure) => self.insert_measure(measure),
            LoopAction::DeleteMeasures { first, end } => self.delete_measures(first, end),
            LoopAction::RepeatMeasures { first, end } => self.repeat_measures(first, end),
        }
    }

    /// The ruler released: a click without a drag puts the cursor on its
    /// measure; whether the ruler was pressed.
    pub(super) fn loop_drag_release(&mut self) -> bool {
        let Some(&Gesture::Loop(drag)) = self.song_panel.gesture() else { return false };
        self.song_panel.let_go();
        if let LoopDrag::New { measure, is_started: false, .. } = drag {
            self.set_song_cursor(measure);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::session_song::tests::{menu, session};
    use super::Session;
    use crate::edge::Edge;
    use crate::menu_action::{LoopAction, LoopTarget};
    use crate::song_view::{MeasureZoom, SongSpot};
    use crate::test_support::SIZE;
    use crate::test_support::choose;
    use crate::ui_input::Button;

    #[test]
    fn the_loop_commands_follow_the_mode_and_the_song_view_keeps_its_own() {
        use super::super::session_transport::{LoopSpan, NO_LOOP};
        use crate::command::Command;
        use crate::play_mode::PlayMode;
        use crate::song_button::SongButton;
        use ordrumbox_core::steps::TICK;

        let mut s = session();
        s.set_size(SIZE);
        let with_both_loops = |s: &mut Session| {
            s.set_song_loop(0, 16);
            let of = s.pattern().expect("a pattern").id.clone();
            s.transport.pattern_loop = Some(LoopSpan { of, first: 0, end: TICK });
        };
        // Pattern mode, the song view open: Ctrl+L and the Play menu act on the pattern's loop.
        s.switch_mode(PlayMode::Pattern);
        if !s.is_song_view_open() {
            s.toggle_song_view();
        }
        assert!(s.is_song_view_open() && !s.is_song_mode());
        assert_eq!(s.mode_loop(), LoopTarget::Pattern);
        with_both_loops(&mut s);
        assert!(s.menu_state().is_loop_on, "the Play menu shows the pattern's loop on");
        s.run(Command::ClearLoop);
        assert_eq!((s.pattern_loop_marks(), s.song_loop_marks()), (None, Some((0, 16))), "the song's loop kept");
        s.transport.song_loop = None;
        s.run(Command::ToggleLoop);
        assert_eq!((s.song_loop_marks(), s.message.as_str()), (None, NO_LOOP), "no song loop made from the view");

        // The ARRANGE card, badged SONG, acts on the song's loop whatever the mode.
        with_both_loops(&mut s);
        s.arrange_button(SongButton::ClearLoop);
        assert_eq!(s.song_loop_marks(), None);
        assert!(s.pattern_loop_marks().is_some(), "the pattern's loop kept");

        // Song mode: the same commands act on the song's loop.
        s.switch_mode(PlayMode::Song);
        assert_eq!(s.mode_loop(), LoopTarget::Song);
        with_both_loops(&mut s);
        s.run(Command::ClearLoop);
        assert_eq!(s.song_loop_marks(), None);
        assert!(s.pattern_loop_marks().is_some(), "the pattern's loop kept");
    }

    /// The middle of the ruler's height.
    fn ruler_y(s: &Session) -> i32 {
        let layout = s.song_layout(SIZE);
        let rows = s.song_rows();
        let view = s.song_view_data(&rows, &layout);
        let g = layout.grid;
        let on = |y: i32| (g.x..g.x + g.w).any(|x| matches!(layout.spot_at(&view, x, y), Some(SongSpot::Ruler(_))));
        let top = (g.y..g.y + g.h).find(|&y| on(y)).expect("a ruler");
        top + (top..g.y + g.h).take_while(|&y| on(y)).count() as i32 / 2
    }

    /// Where `wanted` is on the ruler, scanning it from the left.
    fn on_ruler(s: &Session, wanted: impl Fn(i32, SongSpot) -> bool) -> i32 {
        let layout = s.song_layout(SIZE);
        let rows = s.song_rows();
        let view = s.song_view_data(&rows, &layout);
        let y = ruler_y(s);
        (layout.grid.x..layout.grid.x + layout.grid.w)
            .find(|&x| layout.spot_at(&view, x, y).is_some_and(|spot| wanted(x, spot)))
            .expect("on the ruler")
    }

    /// The ruler's y, and the x of step `step` there.
    fn step_x(s: &Session, step: u32) -> (i32, i32) {
        let layout = s.song_layout(SIZE);
        let first = s.song_scroll(&layout, s.song_grid_rows()).0;
        let x = on_ruler(s, |x, spot| matches!(spot, SongSpot::Ruler(_)) && layout.step_at(x, first) == step);
        (x + 2, ruler_y(s))
    }

    fn drag(s: &mut Session, from: (i32, i32), to: i32) {
        assert!(s.song_click(SIZE, from.0, from.1, Button::Left));
        s.mouse_move(SIZE, to, from.1 + 50, false);
        assert!(s.song_release(SIZE));
    }

    #[test]
    fn a_drag_on_the_ruler_sets_a_loop_whose_ends_move_and_a_click_keeps_it() {
        let mut s = session();
        s.set_size(SIZE);
        // Steps shown: a drag selects whole steps.
        assert_eq!(s.song_layout(SIZE).snap_steps(), 1);
        let ((from, y), (to, _)) = (step_x(&s, 5), step_x(&s, 10));
        drag(&mut s, (from, y), to);
        assert_eq!(s.song_loop_region(), Some((5, 11)));
        assert_eq!(s.message, crate::menu::shown("loop: 1.6 to 1.12, Ctrl+L turns it off"));

        // Its end, dragged to step 14's line; its start past it: they swap.
        let end = on_ruler(&s, |_, spot| spot == SongSpot::LoopEnd(Edge::End));
        let to = step_x(&s, 14).0 - 2;
        drag(&mut s, (end, y), to);
        assert_eq!(s.song_loop_region(), Some((5, 14)));
        let start = on_ruler(&s, |_, spot| spot == SongSpot::LoopEnd(Edge::Start));
        let to = step_x(&s, 20).0 - 2;
        drag(&mut s, (start, y), to);
        assert_eq!(s.song_loop_region(), Some((14, 20)));

        // A click: the cursor on that measure, the loop kept.
        s.set_song_cursor(1);
        let (x, y) = step_x(&s, 3);
        assert!(s.song_click(SIZE, x, y, Button::Left));
        assert!(s.song_release(SIZE));
        assert_eq!((s.song_loop_region(), s.transport.song_cursor), (Some((14, 20)), 0));

        // Off: its ends stay, and move; on again where they are.
        s.toggle_loop(LoopTarget::Song);
        assert_eq!((s.song_loop_region(), s.song_loop_marks()), (None, Some((14, 20))));
        let end = on_ruler(&s, |_, spot| spot == SongSpot::LoopEnd(Edge::End));
        let to = step_x(&s, 24).0 - 2;
        drag(&mut s, (end, y), to);
        assert_eq!((s.song_loop_region(), s.song_loop_marks()), (None, Some((14, 24))));
        assert_eq!(s.message, crate::menu::shown("loop: 1.15 to 2.9, off, Ctrl+L turns it on"));
        s.toggle_loop(LoopTarget::Song);
        assert_eq!((s.song_loop_region(), s.message.as_str()), (Some((14, 24)), "loop on"));

        // A right-click: turn it off or remove it.
        assert!(s.song_click(SIZE, x, y, Button::Right));
        assert_eq!(
            menu(&s)[..2],
            [LoopAction::Toggle(LoopTarget::Song).into(), LoopAction::Clear(LoopTarget::Song).into()]
        );
        assert!(menu(&s).contains(&LoopAction::InsertMeasure(0).into()));
        choose(&mut s, 0);
        assert_eq!((s.song_loop_region(), s.song_loop_marks()), (None, Some((14, 24))));
        assert!(s.song_click(SIZE, x, y, Button::Right));
        choose(&mut s, 1);
        assert_eq!((s.song_loop_marks(), s.message.as_str()), (None, "loop cleared"));
        assert!(s.song_click(SIZE, x, y, Button::Right));
        assert_eq!(
            menu(&s),
            [LoopAction::InsertMeasure(0).into(), LoopAction::DeleteMeasures { first: 0, end: 1 }.into()],
            "without a loop, the measure's lines alone"
        );
        s.chrome.widgets.close_dropdown();

        // Zoomed out: whole measures.
        s.song_panel.set_zoom(MeasureZoom::new(24));
        let ((from, y), (to, _)) = (step_x(&s, 5), step_x(&s, 20));
        drag(&mut s, (from, y), to);
        assert_eq!(s.song_loop_region(), Some((0, 32)));
    }
}
