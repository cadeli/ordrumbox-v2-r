//! What the user sees happen needs no toast, and a toast never takes a gesture.

use super::super::Session;
use crate::command::Command;
use crate::scale::Scale;
use crate::ui::Ui;
use crate::ui_input::Button;
use crate::view;
use ordrumbox_core::Trigger;

/// What a refused action says.
const TOLD: &str = "select a track first";

#[test]
fn a_drag_goes_through_a_toast_and_its_edit_is_told_in_the_footer_alone() {
    /// The velocity of the note of beat 3, under the toasts, dragged down in the lane.
    fn dragged(toast: Option<&'static str>) -> (Ui, f64) {
        // Rows enough for the lane to reach down to the toasts.
        let track = r#"{"name":"KICK","stepsPerBeat":4,"notes":[{},{"beat":1},{"beat":2},{"beat":3}]}"#;
        let json = format!(r#"{{"patterns":[{{"name":"p","tracks":[{}]}}]}}"#, [track; 12].join(","));
        let mut ui = Ui::new(Session::for_tests(ordrumbox_core::Library::parse(&json).unwrap().0));
        // All of the layout, none of it scrolled.
        let ((width, height), scale) = (view::min_window_size(Scale::ONE, view::Shown::all()), Scale::ONE);
        ui.set_size(width, height, scale);
        if let Some(text) = toast {
            ui.session.say(text);
            ui.session.note_message();
        }
        let toast = view::toast_rect(width, TOLD, ui.session.toast_bottom((width, height, scale)), scale);
        let bars = ui.session.grid_layout((width, height, scale)).unwrap().lane_geometry(4).bars;
        // The bar of beat 3, where the toast is over it.
        let geometry = ui.session.grid_layout((width, height, scale)).unwrap().lane_geometry(4);
        let y = bars.y.max(toast.y) + 2;
        let covers = |x: i32| toast.contains(x, y) && geometry.step_at(x, y) == Some(8);
        let x = (bars.x..bars.right()).find(|&x| covers(x)).expect("a toast over the lane");
        let (x, y) = (f64::from(x), f64::from(y));
        ui.pointer_moved(x, y);
        ui.pointer_pressed(Button::Left);
        ui.pointer_moved(x, y + 4.0);
        ui.pointer_released(Button::Left);
        let velocity = ui.session.track(0).unwrap().notes[2].velocity;
        (ui, velocity)
    }
    let (ui, velocity) = dragged(Some(TOLD));
    assert!(velocity < 1.0, "the note took the drag");
    assert_eq!(velocity, dragged(None).1, "as without the toast");
    assert_eq!(ui.session.toast_texts(), Vec::<&str>::new(), "the toast went, and the edit has none");
    assert!(ui.session.message_shown().contains("velocity"), "{}", ui.session.message_shown());
}

#[test]
fn a_move_whose_button_lights_has_no_toast_but_its_refusal_has_one() {
    let (mut s, mut audio) = super::session(super::KICKS);
    let press = |s: &mut Session| {
        let before = s.input_starts();
        s.run(Command::Perform(Trigger::Fill));
        s.input_done(before, super::super::InputBy::Pointer);
    };
    press(&mut s);
    assert_eq!(s.toast_texts().len(), 1, "stopped: refused, and why");
    s.end_flash(std::time::Instant::now() + std::time::Duration::from_secs(60));
    s.toggle_play();
    super::run(&mut s, &mut audio, super::CALLBACK_FRAMES);
    press(&mut s);
    assert!(s.toast_texts().is_empty() && s.message_shown().contains("next beat"), "{}", s.message_shown());
}
