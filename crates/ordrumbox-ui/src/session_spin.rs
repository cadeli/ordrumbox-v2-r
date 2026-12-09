//! A spin held by its screen: dragged up or down, it steps through its
//! choices as a knob turns (finer with Shift); let go where it was pressed,
//! it opens its list.

use super::Session;
use crate::panel::{self, Id, Kind};
use crate::scale::Scale;

/// The pixels a spin's screen is dragged for one step (at scale 1).
const STEP_PX: i32 = 8;
/// The same with Shift held: finer.
const FINE_STEP_PX: i32 = 24;

/// A spin held by its screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SpinDrag {
    id: Id,
    /// The choice and the height the steps count from. Both move when
    /// Shift is pressed or let go, so the choice does not jump.
    from: usize,
    y: i32,
    is_fine: bool,
    /// Whether it has stepped: let go, it then opens nothing.
    has_moved: bool,
}

impl Session {
    /// A press at height `y` on the screen of spin `id`, showing choice
    /// `selected`: held until it moves or is let go.
    pub(super) fn hold_spin(&mut self, id: Id, selected: usize, y: i32, shift: bool) {
        self.chrome.widgets.spin_drag = Some(SpinDrag { id, from: selected, y, is_fine: shift, has_moved: false });
    }

    /// The mouse moved to height `y` with a spin's screen held: a step up
    /// every few pixels up, a step down every few down; whether to redraw.
    pub(super) fn spin_drag_move(&mut self, size: (i32, i32, Scale), y: i32, shift: bool) -> bool {
        let Some(mut drag) = self.chrome.widgets.spin_drag else { return false };
        let Some((values, selected)) = self.spin_choices(size, drag.id) else { return false };
        if shift != drag.is_fine {
            drag = SpinDrag { from: selected, y, is_fine: shift, ..drag };
        }
        let step_px = if drag.is_fine { FINE_STEP_PX } else { STEP_PX } * size.2;
        let at = stepped_choice(drag.from, drag.y - y, step_px, values.len());
        drag.has_moved |= at != Some(drag.from);
        self.chrome.widgets.spin_drag = Some(drag);
        match at.and_then(|at| values.get(at)).filter(|_| at != Some(selected)) {
            Some(value) => {
                self.select(drag.id, value);
                true
            }
            None => false,
        }
    }

    /// The spin's screen let go: its list opens if the spin did not step.
    pub(super) fn release_spin(&mut self) {
        let Some(drag) = self.chrome.widgets.spin_drag.take() else { return };
        if drag.has_moved {
            return;
        }
        let size = self.chrome.panel_size;
        let layout = self.panel_layout(size.0, size.1, size.2);
        let Some(item) = panel::find(&layout.items, drag.id) else { return };
        let Kind::Spin { values, labels, selected, .. } = item.kind.clone() else { return };
        let screen = panel::spin_parts(item.rect, size.2)[1];
        self.open_select(drag.id, screen, values, labels, selected);
    }

    /// The choices of spin `id` as the panels show it, and the one shown.
    fn spin_choices(&self, size: (i32, i32, Scale), id: Id) -> Option<(Vec<String>, usize)> {
        let layout = self.panel_layout(size.0, size.1, size.2);
        match &panel::find(&layout.items, id)?.kind {
            Kind::Spin { values, selected, .. } => Some((values.clone(), *selected)),
            _ => None,
        }
    }
}

/// The choice, among `count`, a spin's screen held on choice `from` and
/// dragged `rise` pixels up (down when negative) reaches, a step every
/// `step_px`; held at the first and the last. `None` with no choice.
#[must_use]
fn stepped_choice(from: usize, rise: i32, step_px: i32, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let steps = isize::try_from(rise / step_px.max(1)).ok()?;
    Some(from.saturating_add_signed(steps).min(last))
}

#[cfg(test)]
mod tests {
    use super::stepped_choice;
    use crate::kits::KitSet;
    use crate::panel::{self, Id, Kind};
    use crate::scale::Scale;
    use crate::session::Session;
    use crate::test_support::SIZE;
    use crate::ui_input::Button;
    use ordrumbox_core::Library;

    #[test]
    fn a_step_every_few_pixels_held_at_the_ends() {
        assert_eq!(stepped_choice(0, 7, 8, 16), Some(0), "not a whole step yet");
        assert_eq!(stepped_choice(0, 88, 8, 16), Some(11));
        assert_eq!(stepped_choice(5, -16, 8, 16), Some(3));
        assert_eq!(stepped_choice(5, -400, 8, 16), Some(0), "held at the first");
        assert_eq!(stepped_choice(5, 400, 8, 16), Some(15), "held at the last");
        assert_eq!(stepped_choice(0, 8, 0, 16), Some(8), "a step of no pixel is one pixel");
        assert_eq!(stepped_choice(0, 8, 8, 0), None, "no choice");
    }

    /// The note editor's cycle spin: its rect and its choice shown.
    fn cycle(s: &Session) -> (panel::Rect, usize) {
        let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
        let item = panel::find(&layout.items, Id::NoteSpin("cycle")).expect("the cycle spin");
        let Kind::Spin { selected, .. } = item.kind else { panic!("{:?}", item.kind) };
        (item.rect, selected)
    }

    /// A track of one note, shown in the note editor.
    fn session_on_the_note_editor() -> Session {
        let (library, _) =
            Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{"beat":0}]}]}]}"#).unwrap();
        let mut s = Session::new(library, KitSet::empty(), Vec::new());
        s.set_size(SIZE);
        s.editor.set_clock(Some(0.0));
        assert!(s.note_editor_shown());
        s
    }

    #[test]
    fn a_spin_dragged_by_its_screen_reaches_twelve_in_one_gesture() {
        let mut s = session_on_the_note_editor();
        let (rect, selected) = cycle(&s);
        assert_eq!(selected, 0, "cycle 1");
        let screen = panel::spin_parts(rect, SIZE.2)[1];
        let (x, y) = (screen.x + screen.w / 2, screen.y + screen.h / 2);
        let steps_before = s.editor.history().undo_len();
        assert!(s.mouse_down(SIZE, x, y, Button::Left, false));
        assert!(s.chrome.widgets.dropdown().is_none(), "a press alone opens nothing yet");
        for rise in (8..=88).step_by(8) {
            s.mouse_move(SIZE, x, y - rise, false);
        }
        assert_eq!(cycle(&s), (rect, 11), "the twelfth choice, and the spin stays put");
        s.mouse_up();
        assert!(s.chrome.widgets.dropdown().is_none(), "a drag opens no list");
        assert_eq!(s.editor.history().undo_len(), steps_before + 1, "one undo step");
        // With Shift, three times finer: 24 pixels down, one step.
        s.mouse_down(SIZE, x, y, Button::Left, true);
        s.mouse_move(SIZE, x, y + 23, true);
        assert_eq!(cycle(&s).1, 11);
        s.mouse_move(SIZE, x, y + 24, true);
        assert_eq!(cycle(&s).1, 10);
        s.mouse_up();
    }

    #[test]
    fn a_spin_screen_clicked_without_a_drag_opens_its_list() {
        let mut s = session_on_the_note_editor();
        let (rect, _) = cycle(&s);
        let screen = panel::spin_parts(rect, SIZE.2)[1];
        let (x, y) = (screen.x + screen.w / 2, screen.y + screen.h / 2);
        s.mouse_down(SIZE, x, y, Button::Left, false);
        s.mouse_move(SIZE, x, y - 3, false);
        s.mouse_up();
        assert!(s.chrome.widgets.dropdown().is_some(), "the list");
        assert_eq!(cycle(&s).1, 0, "nothing changed");
        // Its arrows and the wheel still step one at a time.
        s.chrome.widgets.close_dropdown();
        let up = panel::spin_parts(rect, Scale::ONE)[2];
        s.mouse_down(SIZE, up.x + up.w / 2, up.y + up.h / 2, Button::Left, false);
        s.mouse_up();
        assert_eq!(cycle(&s).1, 1);
        s.wheel(SIZE, x, y, 2, false, false);
        assert_eq!(cycle(&s).1, 3);
    }
}
