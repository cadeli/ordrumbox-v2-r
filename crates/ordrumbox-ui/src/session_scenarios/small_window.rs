//! A window smaller than the layout: the header and the live bar stay, and
//! what opens over the views opens in the part shown.

use super::super::Session;
use crate::frame;
use crate::scale::Scale;
use crate::ui::Ui;
use crate::ui_input::{Button, ScrollDelta};
use crate::view;

/// A press of `button` at `at`, in the window.
fn press(ui: &mut Ui, at: (i32, i32), button: Button) {
    ui.pointer_moved(f64::from(at.0), f64::from(at.1));
    ui.pointer_pressed(button);
    ui.pointer_released(button);
}

#[test]
fn in_a_low_window_the_middle_scrolls_and_its_menu_opens_beside_the_pointer() {
    let json = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]}]}]}"#;
    let mut ui = Ui::new(Session::for_tests(ordrumbox_core::Library::parse(json).unwrap().0));
    let ((width, height), scale) = (ui.needed_size(), Scale::ONE);
    let window = (width, height - 200);
    ui.set_size(window.0, window.1, scale);
    ui.pointer_moved(4.0, f64::from(frame::body_top(scale) + 4));
    assert!(ui.wheel(ScrollDelta::Lines(0.0, -1.0)), "over nothing that takes the wheel, the middle scrolls");
    ui.pointer_moved(0.0, 0.0);
    let name = ui.session.grid_layout((width, height, scale)).unwrap().name_rect(0);
    let shown = ui.session.chrome.widgets.part.rect_in_window(name);
    assert!(shown.y < name.y, "the first row went up");
    let at = (shown.center().0, shown.bottom() - 2);
    press(&mut ui, at, Button::Right);
    let menu = ui.session.chrome.widgets.dropdown().expect("the track's menu").rect(window.0, window.1, scale);
    assert_eq!((menu.x, menu.y), at, "at the pointer");
    ui.session.pick_labelled("Mute");
    assert!(ui.session.track(0).unwrap().mute);
    // The header is where it was: a list opens under its button, PLAY takes its click.
    let header = view::header_controls(width, scale);
    press(&mut ui, header.pattern.center(), Button::Left);
    let list = ui.session.chrome.widgets.dropdown().expect("the patterns").rect(window.0, window.1, scale);
    assert_eq!(list.y, header.pattern.bottom());
    press(&mut ui, (width / 2, window.1 - 1), Button::Left);
    assert!(ui.session.chrome.widgets.dropdown().is_none(), "a click beside the list closes it");
    // The live bar too: its buttons are at the window's bottom.
    let clear = view::live_bar(width, height, scale).metal;
    let foot = ui.session.chrome.widgets.part.rect_in_window(clear);
    assert_eq!(window.1 - foot.bottom(), height - clear.bottom());
}
