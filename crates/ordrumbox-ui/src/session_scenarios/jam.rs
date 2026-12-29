//! JAM through the window: its pads by the mouse, the keys and a MIDI
//! controller bound from the screen, its surface heard, the players of the
//! stage over it muted, placed and heard.

use ordrumbox_core::{Macro, Stutter, Trigger};
use ordrumbox_engine::{Action, AudioSide, Control, ControlSource, MidiNote, Surface};

use super::{CALLBACK_FRAMES, LOOP_FRAMES, listen, run, session};
use crate::command::Command;
use crate::panel::{self, Id, JamControl, TriggerLight};
use crate::play_mode::PlayMode;
use crate::stage_view::Grip;
use crate::ui::Ui;
use crate::ui_input::{Button, Key, KeyEvent};
use crate::view::{Shown, min_window_size};

/// Two patterns; a kick on every beat of the first one, and a snare.
const LIBRARY: &str = r#"{"patterns":[{"id":"a","name":"a","bpm":120,"tracks":[
    {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]},{"name":"SNARE"}]},{"id":"b","name":"b"}]}"#;
const SCALE: crate::scale::Scale = crate::scale::Scale::ONE;

/// JAM on [`LIBRARY`], in the smallest window.
fn jam() -> (Ui, AudioSide) {
    let (mut s, audio) = session(LIBRARY);
    s.run(Command::Jam);
    let mut ui = Ui::new(s);
    size_to(&mut ui, Shown::grid_alone());
    (ui, audio)
}

/// The smallest window with room for `shown`.
fn size_to(ui: &mut Ui, shown: Shown) {
    let (width, height) = min_window_size(SCALE, shown);
    ui.set_size(width, height, SCALE);
    ui.session.set_size((width, height, SCALE));
}

/// The middle of control `id`.
fn middle(ui: &Ui, id: Id) -> (f64, f64) {
    let (width, height, scale) = ui.session.chrome.panel_size;
    let layout = ui.session.panel_layout(width, height, scale);
    let rect = panel::find(&layout.items, id).unwrap_or_else(|| panic!("{id:?} is not shown")).rect;
    (f64::from(rect.x + rect.w / 2), f64::from(rect.y + rect.h / 2))
}

/// Where the player of track `t` is.
fn player(ui: &Ui, t: usize) -> (f64, f64) {
    let layout = ui.session.stage_layout(ui.session.chrome.panel_size).unwrap();
    layout.grip(ui.session.players()[t], Grip::Body)
}

fn click(ui: &mut Ui, id: Id) {
    let at = middle(ui, id);
    click_at(ui, at);
}

fn click_at(ui: &mut Ui, (x, y): (f64, f64)) {
    ui.pointer_moved(x, y);
    ui.pointer_pressed(Button::Left);
    ui.pointer_released(Button::Left);
}

fn key(ui: &mut Ui, key: Key, pressed: bool) {
    ui.key(&KeyEvent { key, pressed, repeat: false, text: None, unmodified: None });
}

const fn pad(key: u8) -> MidiNote {
    MidiNote { channel: 9, key }
}

/// `note` bound to `id` from the screen: MIDI, the control, the pad, MIDI again.
fn learn(ui: &mut Ui, id: Id, note: MidiNote) {
    click(ui, Id::Jam(JamControl::Learn));
    click(ui, id);
    assert!(ui.session.bound_pads().contains(pad(127)), "any pad is waited for");
    assert!(ui.session.midi_pad(note, 90));
    ui.session.midi_pad(note, 0);
    click(ui, Id::Jam(JamControl::Learn));
}

#[test]
fn a_pad_bound_from_the_screen_plays_its_move_as_long_as_it_is_held() {
    let (mut ui, mut audio) = jam();
    ui.session.toggle_play();
    run(&mut ui.session, &mut audio, CALLBACK_FRAMES);
    let sweep = Id::Command(Command::Perform(Trigger::Sweep));
    learn(&mut ui, sweep, pad(36));
    assert_eq!(ui.session.trigger_light(Trigger::Sweep), TriggerLight::Off, "chosen, not played");
    assert!(ui.session.bound_pads().contains(pad(36)) && !ui.session.bound_pads().contains(pad(37)));
    ui.session.midi_pad(pad(36), 1);
    assert_ne!(ui.session.trigger_light(Trigger::Sweep), TriggerLight::Off, "however soft");

    learn(&mut ui, Id::Stutter(Stutter::Quarter), pad(37));
    ui.session.midi_pad(pad(37), 100);
    assert_ne!(ui.session.playback.stutter_light(Stutter::Quarter), TriggerLight::Off);
    // The controller unplugged: what it held is let go.
    assert_eq!(ui.session.chrome.widgets.perform_holds.len(), 1, "a pad bound lets go of those held");
    ui.session.set_midi_open(false);
    assert!(ui.session.chrome.widgets.perform_holds.is_empty());
}

#[test]
fn each_button_of_jam_answers_a_controller() {
    let (mut ui, _audio) = jam();
    let actions =
        [Action::Play, Action::PerformAuto, Action::Evolve, Action::NextPattern, Action::PreviousPattern, Action::Jam];
    let s = &mut ui.session;
    for (key, action) in (0..).zip(actions) {
        s.controls.bind(ControlSource::Pad(pad(key)), Control::Action(action));
    }
    let hit = |s: &mut super::Session, key: u8| {
        assert!(s.midi_pad(pad(key), 100));
        s.midi_pad(pad(key), 0);
    };
    hit(s, 0);
    assert!(s.is_playing());
    hit(s, 1);
    hit(s, 2);
    assert!(s.is_perform_auto() && s.is_pattern_auto());
    hit(s, 3);
    assert_eq!(s.pattern_index, 1);
    hit(s, 4);
    assert_eq!(s.pattern_index, 0);
    hit(s, 5);
    assert!(s.is_stage_open() && !s.is_jam_open());

    let knob = |controller| ControlSource::Knob(ordrumbox_engine::Knob { channel: 0, controller });
    s.controls.bind(knob(1), Control::Action(Action::Variation));
    s.controls.bind(knob(2), Control::Action(Action::Tempo));
    s.midi_control(0, 1, 127);
    s.midi_control(0, 2, 30);
    assert_eq!(s.pattern().unwrap().macros.get(Macro::Variation), 100.0);
    assert_eq!(s.tempo(), 90.0);
}

/// The treble of a loop heard: the furthest it goes from a sample to the next.
fn treble(ui: &mut Ui, audio: &mut AudioSide) -> f32 {
    let heard = listen(&mut ui.session, audio, LOOP_FRAMES, |_, _| {});
    heard.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn the_surface_darkens_the_mix_while_it_is_held_and_gives_it_back() {
    let (mut ui, mut audio) = jam();
    ui.session.toggle_play();
    let open = treble(&mut ui, &mut audio);
    let layout = ui.session.jam_layout(ui.session.chrome.panel_size).unwrap();
    let (x, y) = layout.surface.point((0.0, 0.0));
    ui.pointer_moved(x, y);
    assert!(ui.pointer_pressed(Button::Left));
    // The filter goes there without a click: a loop later it is there.
    run(&mut ui.session, &mut audio, LOOP_FRAMES);
    let dark = treble(&mut ui, &mut audio);
    // The scenarios' kick is a soft one: its attack is all the treble there is.
    assert!(dark < open * 0.6, "{dark} of {open}");
    let (x, y) = layout.surface.point((1.0, 1.0));
    ui.pointer_moved(x, y);
    assert_eq!(ui.session.controls.mix().surface.echo, 1.0);
    ui.pointer_released(Button::Left);
    assert_eq!(ui.session.controls.mix().surface, Surface::REST);
}

#[test]
fn a_change_of_pattern_lets_go_of_the_surface() {
    let (mut ui, _audio) = jam();
    let layout = ui.session.jam_layout(ui.session.chrome.panel_size).unwrap();
    let (x, y) = layout.surface.point((0.0, 1.0));
    ui.pointer_moved(x, y);
    ui.pointer_pressed(Button::Left);
    assert_ne!(ui.session.controls.mix().surface, Surface::REST);
    ui.session.run(Command::NextPattern);
    assert_eq!(ui.session.pattern_index, 1);
    assert_eq!(ui.session.controls.mix().surface, Surface::REST, "the mix is given back at once");
    ui.pointer_released(Button::Left);
    assert_eq!(ui.session.controls.mix().surface, Surface::REST);
}

#[test]
fn the_keys_of_the_rows_hold_the_pads_and_mute_no_track() {
    let (mut ui, mut audio) = jam();
    ui.session.toggle_play();
    run(&mut ui.session, &mut audio, CALLBACK_FRAMES);
    for (code, trigger) in [(Key::Digit(3), Trigger::Sweep), (Key::Letter('W'), Trigger::Octave)] {
        key(&mut ui, code, true);
        assert_ne!(ui.session.trigger_light(trigger), TriggerLight::Off, "{code:?}");
        assert_eq!(ui.session.chrome.widgets.perform_holds.len(), 1);
        key(&mut ui, code, false);
        assert!(ui.session.chrome.widgets.perform_holds.is_empty());
    }
    key(&mut ui, Key::Letter('P'), true);
    assert_ne!(ui.session.playback.stutter_light(Stutter::Eighth), TriggerLight::Off);
    key(&mut ui, Key::Letter('P'), false);
    key(&mut ui, Key::Digit(8), true);
    key(&mut ui, Key::Digit(9), true);
    assert!(ui.session.is_perform_auto() && ui.session.is_pattern_auto());
    assert!(ui.session.every_switch().iter().all(|switch| !switch.mute));
    // The pads folded, 1 mutes the first track.
    key(&mut ui, Key::Escape, true);
    key(&mut ui, Key::Digit(1), true);
    assert!(ui.session.is_stage_open() && !ui.session.is_jam_open());
    assert!(ui.session.every_switch()[0].mute);
}

#[test]
fn a_name_clicked_mutes_and_the_bubble_plays_the_pads_by_themselves() {
    let (mut ui, _audio) = jam();
    click(&mut ui, Id::Jam(JamControl::Track(1)));
    assert!(ui.session.every_switch()[1].mute);
    click(&mut ui, Id::Command(Command::PerformAuto));
    assert!(ui.session.is_perform_auto());
}

#[test]
fn in_the_song_mode_the_stage_works_over_pads_that_play_nothing() {
    let (mut ui, _audio) = jam();
    let places = |ui: &Ui| (player(ui, 0), middle(ui, Id::Command(Command::Perform(Trigger::Fill))));
    let before = places(&ui);
    ui.session.set_mode(PlayMode::Song);
    assert!(ui.session.is_song_mode() && ui.session.is_jam_open());
    assert_eq!(places(&ui), before, "nothing moves");
    click(&mut ui, Id::Command(Command::Perform(Trigger::Fill)));
    assert_eq!(ui.session.trigger_light(Trigger::Fill), TriggerLight::Off);
    assert!(ui.session.message.contains("a pattern playing"), "{}", ui.session.message);
    click(&mut ui, Id::Jam(JamControl::Track(1)));
    assert!(ui.session.every_switch()[1].mute);
}

#[test]
fn a_player_dragged_over_the_pads_sets_the_volume_in_one_undo_step() {
    let (mut ui, _audio) = jam();
    let placed = |ui: &Ui| (ui.session.track(0).unwrap().pan, ui.session.track(0).unwrap().volume);
    let (before, (x, y)) = (placed(&ui), player(&ui, 0));
    ui.pointer_moved(x, y);
    ui.pointer_pressed(Button::Left);
    ui.pointer_moved(x, y - 10.0);
    ui.pointer_moved(x + 5.0, y - 20.0);
    ui.pointer_released(Button::Left);
    assert!(placed(&ui).1 < before.1 && placed(&ui).0 == before.0, "{:?} from {before:?}", placed(&ui));
    assert!(!ui.session.every_switch()[0].mute, "a drag is no click");
    assert!((player(&ui, 0).1 - (y - 20.0)).abs() <= 2.0, "it stands where it was let go");
    ui.session.run(Command::Undo);
    assert_eq!(placed(&ui), before);
}

#[test]
fn a_player_takes_a_pad_for_its_mute_and_a_knob_for_its_volume() {
    let (mut ui, _audio) = jam();
    learn(&mut ui, Id::Jam(JamControl::Track(0)), pad(40));
    // By its character as well as by its name.
    click(&mut ui, Id::Jam(JamControl::Learn));
    let kick = player(&ui, 0);
    click_at(&mut ui, kick);
    ui.session.midi_control(0, 21, 64);
    click(&mut ui, Id::Jam(JamControl::Learn));
    let low = player(&ui, 0).1;
    ui.session.midi_control(0, 21, 0);
    assert!(player(&ui, 0).1 < low, "it goes back with the knob");
    ui.session.midi_pad(pad(40), 100);
    assert_eq!(ui.session.followed.muted, 1);
}

#[test]
fn midi_binds_the_live_bar_too_while_the_pads_are_folded() {
    let (mut ui, mut audio) = jam();
    ui.session.run(Command::Jam);
    size_to(&mut ui, Shown::all());
    ui.session.toggle_play();
    run(&mut ui.session, &mut audio, CALLBACK_FRAMES);
    learn(&mut ui, Id::Command(Command::Perform(Trigger::Drop)), pad(36));
    assert_eq!(ui.session.trigger_light(Trigger::Drop), TriggerLight::Off, "chosen, not played");
    ui.session.midi_pad(pad(36), 100);
    assert_ne!(ui.session.trigger_light(Trigger::Drop), TriggerLight::Off);
}
