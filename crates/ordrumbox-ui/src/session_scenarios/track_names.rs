//! The name of a track answers the mouse the same way in every view that
//! shows it: a right-click opens its menu, a double-click the piano roll.

use super::session;
use crate::command::Command;
use crate::panel::{self, Id};
use crate::scale::Scale;
use crate::session::MainEditor;
use crate::ui::Ui;
use crate::ui_input::{Button, Key, KeyEvent};
use crate::view::{Shown, Spot, min_window_size};

const LIBRARY: &str = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]},{"name":"SNARE"}]}]}"#;
const VIEWS: [Command; 4] = [Command::Grid, Command::Orbit, Command::Mixer, Command::Stage];

/// The window on `view`.
fn open(view: Command) -> Ui {
    let (mut s, _) = session(LIBRARY);
    if view != Command::Grid {
        s.run(view);
    }
    let (width, height) = min_window_size(Scale::ONE, Shown::all());
    s.set_size((width, height, Scale::ONE));
    let mut ui = Ui::new(s);
    ui.set_size(width, height, Scale::ONE);
    ui
}

/// A point on the name of SNARE.
fn name_of_snare(ui: &Ui) -> (i32, i32) {
    let (s, size) = (&ui.session, ui.session.chrome.panel_size);
    if let Some(item) = panel::find(&s.panel_layout(size.0, size.1, size.2).items, Id::MixerName(1)) {
        return item.rect.center();
    }
    let is_name = |&(x, y): &(i32, i32)| {
        let spot = s.grid_spot_at(size, x, y).or_else(|| s.orbit_spot_at(size, x, y));
        spot.or_else(|| s.stage_hover_at(size, x, y)) == Some(Spot::Name(1))
    };
    let points = (20..200).step_by(4).flat_map(|x| (100..500).step_by(4).map(move |y| (x, y)));
    points.into_iter().find(is_name).expect("the name of SNARE")
}

fn press(ui: &mut Ui, (x, y): (i32, i32), button: Button) {
    ui.pointer_moved(f64::from(x), f64::from(y));
    ui.pointer_pressed(button);
    ui.pointer_released(button);
}

#[test]
fn a_right_click_on_a_name_opens_the_menu_of_its_track_in_every_view() {
    for view in VIEWS {
        let mut ui = open(view);
        let at = name_of_snare(&ui);
        press(&mut ui, at, Button::Right);
        assert!(ui.session.popup_open(), "{view:?}");
        assert_eq!(ui.session.editor_track(), Some(1), "{view:?}");
    }
}

#[test]
fn a_double_click_on_a_name_opens_the_piano_roll_from_every_view() {
    for view in VIEWS {
        let mut ui = open(view);
        let (at, before) = (name_of_snare(&ui), ui.session.main_editor());
        press(&mut ui, at, Button::Left);
        assert_eq!(ui.session.main_editor(), before, "{view:?}: a click only selects");
        press(&mut ui, at, Button::Left);
        assert_eq!(ui.session.main_editor(), MainEditor::PianoRoll, "{view:?}");
        assert_eq!(ui.session.editor_track(), Some(1), "{view:?}");
    }
}

#[test]
fn m_mutes_the_track_a_view_shows_when_no_step_has_the_cursor() {
    let press_m = |ui: &mut Ui| {
        ui.key(&KeyEvent { key: Key::Letter('M'), pressed: true, repeat: false, text: None, unmodified: None });
    };
    let is_kick_mute = |ui: &Ui| ui.session.pattern().unwrap().tracks[0].mute;
    for view in VIEWS.into_iter().chain([Command::PianoRoll]) {
        let mut ui = open(view);
        assert_eq!(ui.session.focus_track(), None, "{view:?}: no cursor");
        press_m(&mut ui);
        assert!(is_kick_mute(&ui), "{view:?}: the track editor shows KICK");
    }
    // The track editor folded, nothing in the grid says which track is meant.
    let mut ui = open(Command::Grid);
    ui.session.run(Command::TrackEditor);
    press_m(&mut ui);
    assert!(!is_kick_mute(&ui));
    assert!(ui.session.message.contains("no track selected"), "{}", ui.session.message);
}
