use super::*;
use crate::kits::KitSet;
use crate::test_support::SIZE;
use ordrumbox_core::Library;

fn session() -> Session {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{"beat":1}]},{"name":"SNARE"}]}]}"#,
    )
    .unwrap();
    let mut s = Session::new(library, KitSet::empty(), Vec::new());
    s.set_size(SIZE);
    s.editor.set_clock(Some(0.0));
    s
}

/// The beats of the notes of track `t` of `pattern`.
fn beats(pattern: &Pattern, t: usize) -> Vec<i32> {
    pattern.tracks[t].notes.iter().map(|n| n.beat).collect()
}

#[test]
fn the_notes_follow_the_zone_dragged_before_the_mouse_is_let_go() {
    let mut s = session();
    let layout = s.grid_layout(SIZE).unwrap();
    let middle = |t: usize, beat: i32, step: i32| {
        let r = layout.cell_rect(t, beat, step, s.track(t).unwrap()).unwrap();
        (r.x + r.w / 2, r.y + r.h / 2)
    };
    let (from, to, down) = (middle(0, 1, 0), middle(0, 1, 1), middle(1, 1, 0));
    assert!(s.grid_shift_press(SIZE, from.0, from.1));
    s.mouse_move(SIZE, to.0, to.1, true);
    s.mouse_up();
    let rect = s.grid_layout(SIZE).unwrap().zone_rect(&s.selection.zone.unwrap()).unwrap();
    assert!(s.grid_press(SIZE, rect.x, rect.y));
    assert!(s.drag_preview().is_none(), "a press moves nothing");
    s.mouse_move(SIZE, rect.x, rect.y + down.1 - from.1, false);
    let preview = s.drag_preview().expect("the notes follow");
    assert_eq!((beats(&preview.pattern, 0), beats(&preview.pattern, 1)), (vec![], vec![1]));
    assert_eq!(beats(s.pattern().unwrap(), 0), [1], "nothing edited yet");
    s.mouse_up();
    assert!(s.drag_preview().is_none());
    assert_eq!(beats(s.pattern().unwrap(), 1), [1]);
}

/// As the window sends them: shift+drag a zone, drag its move icon, let go.
#[test]
fn the_window_s_mouse_adds_a_note_and_moves_a_zone_with_its_notes() {
    use crate::scale::Scale;
    use crate::ui::Ui;
    use crate::ui_input::{Button, Modifiers};
    let mut ui = Ui::new(session());
    let (w, h) = ui.needed_size();
    ui.set_size(w, h, Scale::ONE);
    let size = (w, h, ui.session.wanted_scale());
    let middle = |ui: &Ui, t: usize, beat: i32, step: i32| {
        let layout = ui.session.grid_layout(size).unwrap();
        let r = layout.cell_rect(t, beat, step, ui.session.track(t).unwrap()).unwrap();
        (r.x + r.w / 2, r.y + r.h / 2)
    };
    let drag = |ui: &mut Ui, from: (i32, i32), to: (i32, i32)| {
        ui.pointer_moved(f64::from(from.0), f64::from(from.1));
        ui.pointer_pressed(Button::Left);
        ui.pointer_moved(f64::from(to.0), f64::from(to.1));
        ui.pointer_released(Button::Left);
    };
    let empty = middle(&ui, 1, 3, 0);
    drag(&mut ui, empty, empty);
    assert_eq!(beats(ui.session.pattern().unwrap(), 1), [3], "a click adds a note");
    let (from, to) = (middle(&ui, 0, 1, 0), middle(&ui, 0, 1, 1));
    ui.set_modifiers(Modifiers { shift: true, ..Modifiers::default() });
    drag(&mut ui, from, to);
    ui.set_modifiers(Modifiers::default());
    let rect = ui.session.grid_layout(size).unwrap().zone_rect(&ui.session.selection.zone.unwrap()).unwrap();
    let beat = middle(&ui, 0, 2, 0).0 - from.0;
    drag(&mut ui, (rect.x, rect.y), (rect.x + beat, rect.y));
    assert_eq!(beats(ui.session.pattern().unwrap(), 0), [2]);
}
