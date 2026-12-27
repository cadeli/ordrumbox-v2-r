//! The lanes of two settings, a band each: painted, read and reset one
//! without the other, under the grid and the piano roll.

use super::keys_held::event;
use super::session;
use crate::command::Command;
use crate::editors::{LANE_PAIRS, LANES, note_prop, note_value};
use crate::note_lane::LaneGeometry;
use crate::panel::Rect;
use crate::scale::Scale;
use crate::session::Session;
use crate::ui::Ui;
use crate::ui_input::{Button, Key};
use ordrumbox_core::{Scales, json};

/// A window that shows the whole UI, without scrolling.
const WINDOW: (i32, i32, Scale) = (1600, 1000, Scale::ONE);

/// Four notes, one per beat.
const NOTES: &str = r#"{"patterns":[{"name":"P","beatCount":4,"tracks":[
    {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]}]}]}"#;

/// The window on [`NOTES`], the lane of `key` under the grid or the piano roll.
fn window(key: &str, in_roll: bool) -> Ui {
    window_on(NOTES, key, in_roll)
}

/// The same on `library`.
fn window_on(library: &str, key: &str, in_roll: bool) -> Ui {
    let mut ui = Ui::new(session(library).0);
    ui.set_size(WINDOW.0, WINDOW.1, WINDOW.2);
    let s = &mut ui.session;
    let scales = json::parse(&ordrumbox_test_support::asset_text("scales.json")).unwrap();
    s.generators.scales = Scales::from_json(&scales).0;
    s.set_size(WINDOW);
    if in_roll {
        s.run(Command::PianoRoll);
    }
    let index = LANES.iter().position(|(lane, _)| *lane == key).expect("a lane");
    s.set_lane(&index.to_string());
    ui
}

fn lane(s: &Session) -> LaneGeometry {
    let steps_per_beat = s.track(0).unwrap().steps_per_beat();
    s.grid_layout(WINDOW).map_or_else(
        || s.roll_layout(WINDOW).lane_geometry_at(steps_per_beat, 0, 4, 4),
        |layout| layout.lane_geometry(steps_per_beat),
    )
}

/// The middle of the bar of beat `beat`, `fraction` up the band `band` of the lane.
fn bar(s: &Session, band: usize, beat: i64, fraction: f64) -> (i32, i32) {
    let geometry = lane(s);
    let r: Rect = geometry.bands(usize::from(s.editors.lane))[band].geometry.bars;
    let xs: Vec<i32> = (r.x..r.right()).filter(|&x| geometry.step_at(x, r.y) == Some(beat * 4)).collect();
    (xs[xs.len() / 2], r.bottom() - 1 - (fraction * f64::from(r.h - 1)).round() as i32)
}

fn values(s: &Session, key: &str) -> Vec<f64> {
    let prop = note_prop(key).unwrap();
    s.track(0).unwrap().notes.iter().map(|note| note_value(note, prop)).collect()
}

fn drag(ui: &mut Ui, from: (i32, i32), to: (i32, i32)) {
    ui.pointer_moved(f64::from(from.0), f64::from(from.1));
    ui.pointer_pressed(Button::Left);
    ui.pointer_moved(f64::from(to.0), f64::from(to.1));
    ui.pointer_released(Button::Left);
}

#[test]
fn each_band_sets_its_own_setting() {
    for in_roll in [false, true] {
        for (top, bottom) in LANE_PAIRS {
            let mut ui = window(top, in_roll);
            let bottom_prop = note_prop(bottom).unwrap();
            // A count is painted to the nearest whole number.
            let is_half = |v: f64| (v - bottom_prop.max / 2.0).abs() <= if bottom_prop.count { 0.5 } else { 0.02 };
            let (before, most) = (values(&ui.session, bottom), note_prop(top).unwrap().max);
            let (from, to) = (bar(&ui.session, 0, 0, 1.0), bar(&ui.session, 0, 3, 1.0));
            drag(&mut ui, from, to);
            assert_eq!(
                (values(&ui.session, top), values(&ui.session, bottom)),
                (vec![most; 4], before),
                "{top}, roll: {in_roll}"
            );

            // Down in the bottom band, then up past its top: it stays its own.
            let (half, high) = (bar(&ui.session, 1, 1, 0.5), bar(&ui.session, 0, 1, 1.0));
            let bar_values = values(&ui.session, top);
            drag(&mut ui, half, half);
            assert!(is_half(values(&ui.session, bottom)[1]), "{bottom}: half of its band");
            drag(&mut ui, half, high);
            assert_eq!(values(&ui.session, bottom)[1], bottom_prop.max, "{bottom}: its most");
            assert_eq!(values(&ui.session, top), bar_values, "{top} is left");
            ui.session.undo();
            assert!(is_half(values(&ui.session, bottom)[1]), "a drag is one undo step");
        }
    }
}

#[test]
fn a_reset_is_for_the_band_under_the_pointer() {
    for in_roll in [false, true] {
        let mut ui = window("retriggerCount", in_roll);
        for band in [0, 1] {
            let (from, to) = (bar(&ui.session, band, 0, 0.5), bar(&ui.session, band, 3, 0.5));
            drag(&mut ui, from, to);
        }
        assert_eq!(
            (values(&ui.session, "retriggerCount"), values(&ui.session, "retriggerRate")),
            (vec![8.0; 4], vec![8.0; 4])
        );
        // The first step, clear of the message in the middle of the window.
        let (x, y) = bar(&ui.session, 1, 0, 0.3);
        ui.pointer_moved(f64::from(x), f64::from(y));
        ui.pointer_pressed(Button::Right);
        // "Reset all notes", its second line.
        ui.key(&event(Key::ArrowDown));
        ui.key(&event(Key::Enter));
        assert_eq!(
            (values(&ui.session, "retriggerCount"), values(&ui.session, "retriggerRate")),
            (vec![8.0; 4], vec![1.0; 4])
        );
    }
}

#[test]
fn a_lane_of_two_bands_takes_the_room_of_one() {
    for in_roll in [false, true] {
        let one = lane(&window("velocity", in_roll).session);
        for (top, _) in LANE_PAIRS {
            let ui = window(top, in_roll);
            assert_eq!(lane(&ui.session), one, "{top}: the lane does not move");
            let [high, low] = one.bands(usize::from(ui.session.editors.lane))[..] else { panic!("two bands") };
            let (high, low) = (high.geometry.bars, low.geometry.bars);
            assert!(high.y == one.bars.y && high.bottom() < low.y && low.bottom() == one.bars.bottom());
            assert!((high.h - low.h).abs() <= 1, "as high as each other");
        }
    }
}

#[test]
fn painted_octaves_keep_the_notes_of_each_arpeggio() {
    let library = r#"{"patterns":[{"name":"P","beatCount":4,"tracks":[{"name":"KICK","notes":[
        {"beat":0,"arp":{"intervals":[0,5,6],"direction":"down"}},{"beat":1,"arp":"down"},{"beat":2}]}]}]}"#;
    let arps =
        |ui: &Ui| -> Vec<String> { ui.session.track(0).unwrap().notes.iter().map(|note| note.arp.to_json()).collect() };
    for in_roll in [false, true] {
        let mut ui = window_on(library, "arpRange", in_roll);
        let before = arps(&ui);
        let (from, to) = (bar(&ui.session, 1, 0, 1.0), bar(&ui.session, 1, 2, 1.0));
        drag(&mut ui, from, to);
        let after = arps(&ui);
        assert!(after[0].contains("[0,5,6]") && after[0].contains("down") && after[0].contains("4"), "{after:?}");
        assert_eq!(after[1..], before[1..], "no range, or one written by its name: left");
    }
}
