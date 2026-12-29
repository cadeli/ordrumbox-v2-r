use ordrumbox_core::Trigger;

use super::*;
use crate::engine::HOST_TRACKS;
use crate::midi::MidiNote;

const KNOB: ControlSource = knob(21);
const PAD: ControlSource = ControlSource::Pad(MidiNote { channel: 9, key: 36 });

const fn knob(controller: u8) -> ControlSource {
    ControlSource::Knob(Knob { channel: 0, controller })
}

fn track(index: usize) -> ControlTrack {
    ControlTrack::new(index).unwrap()
}

#[test]
fn a_knob_moves_the_control_it_is_bound_to() {
    let mut map = ControlMap::new();
    assert_eq!(map.turn(KNOB, 100), None, "bound to nothing");
    map.bind(KNOB, Control::Volume(track(2)));
    assert_eq!(map.turn(KNOB, 127), Some(Turn::Mix));
    assert_eq!(map.mix().tracks[2].gain, 1.0);
    map.turn(KNOB, 0);
    assert_eq!(map.mix().tracks[2].gain, 0.0);
    let elsewhere = ControlSource::Knob(Knob { channel: 1, controller: 21 });
    assert_eq!(map.turn(elsewhere, 5), None, "another channel is another knob");
}

#[test]
fn pan_and_cutoff_are_centred_and_a_mute_flips_at_the_middle() {
    let mut map = ControlMap::new();
    map.bind(knob(1), Control::Pan(track(0)));
    map.bind(knob(2), Control::Cutoff(track(0)));
    map.bind(knob(3), Control::Mute(track(1)));
    map.turn(knob(1), 64);
    map.turn(knob(2), 64);
    assert_eq!((map.mix().tracks[0].pan, map.mix().tracks[0].cutoff_octaves), (0.0, 0.0));
    map.turn(knob(1), 127);
    map.turn(knob(2), 0);
    assert_eq!(map.mix().tracks[0].pan, 1.0);
    assert_eq!(map.mix().tracks[0].cutoff_octaves, -CUTOFF_OCTAVES);
    map.turn(knob(3), 63);
    assert_eq!(map.mix().muted, 0);
    map.turn(knob(3), 64);
    assert_eq!(map.mix().muted, 0b10);
    map.turn(knob(3), 0);
    assert_eq!(map.mix().muted, 0);
}

#[test]
fn a_button_asks_for_its_action_once_a_press_whatever_it_sends() {
    let fill = Action::Trigger(Trigger::Fill);
    let mut map = ControlMap::new();
    map.bind(PAD, Control::Action(fill));
    assert_eq!(map.turn(PAD, 1), Some(Turn::Action(fill, Gesture::Press)), "a soft hit is one");
    assert_eq!(map.turn(PAD, 0), Some(Turn::Action(fill, Gesture::Release)));
    map.bind(KNOB, Control::Action(Action::Play));
    let turns = [10, 70, 127, 80, 20, 0].map(|value| map.turn(KNOB, value));
    let (press, release) = (Turn::Action(Action::Play, Gesture::Press), Turn::Action(Action::Play, Gesture::Release));
    assert_eq!(turns, [None, Some(press), None, None, Some(release), None]);
}

#[test]
fn a_value_follows_its_knob_and_a_pad_sets_it_as_hard_as_it_is_hit() {
    let mut map = ControlMap::new();
    map.bind(KNOB, Control::Action(Action::Variation));
    assert_eq!(map.turn(KNOB, 0), Some(Turn::Action(Action::Variation, Gesture::Value(0))));
    map.bind(PAD, Control::Action(Action::Tempo));
    assert_eq!(map.turn(PAD, 90), Some(Turn::Action(Action::Tempo, Gesture::Value(90))));
    assert_eq!(map.turn(PAD, 0), None, "let go, it stays");
}

#[test]
fn a_pad_holds_the_echo_and_switches_a_mute() {
    let mut map = ControlMap::new();
    map.bind(PAD, Control::MixEcho);
    map.turn(PAD, 127);
    assert_eq!(map.mix().surface, Surface { echo: 1.0, ..Surface::REST });
    map.turn(PAD, 0);
    assert_eq!(map.mix().surface, Surface::REST);
    map.bind(PAD, Control::Mute(track(1)));
    let muted = [100, 0, 100, 0].map(|value| {
        map.turn(PAD, value);
        map.mix().muted
    });
    assert_eq!(muted, [0b10, 0b10, 0, 0]);
}

#[test]
fn a_pad_closes_the_filter_of_the_mix_the_harder_it_is_hit() {
    let mut map = ControlMap::new();
    map.bind(PAD, Control::MixFilter);
    let [soft, hard, let_go] = [1, 127, 0].map(|value| {
        map.turn(PAD, value);
        map.mix().surface.filter
    });
    assert!(soft < Surface::REST.filter && soft > 0.9, "{soft}");
    assert_eq!((hard, let_go), (0.0, Surface::REST.filter));
}

#[test]
fn the_filter_and_the_echo_of_the_mix_go_from_end_to_end() {
    let mut map = ControlMap::new();
    map.bind(knob(1), Control::MixFilter);
    map.bind(knob(2), Control::MixEcho);
    map.turn(knob(1), 0);
    map.turn(knob(2), 127);
    assert_eq!(map.mix().surface, Surface { filter: 0.0, echo: 1.0 });
    map.turn(knob(1), 127);
    map.turn(knob(2), 0);
    assert_eq!(map.mix().surface, Surface::REST);
}

#[test]
fn the_pads_bound_are_the_notes_that_play_no_track() {
    let mut map = ControlMap::new();
    let (bound, free) = (MidiNote { channel: 9, key: 36 }, MidiNote { channel: 8, key: 36 });
    map.bind(KNOB, Control::Master);
    assert_eq!(map.pads(), NoteSet::default());
    map.bind(PAD, Control::Action(Action::Panic));
    assert!(map.pads().contains(bound) && !map.pads().contains(free));
    assert!(NoteSet::EVERY.contains(free));
    assert!(!NoteSet::EVERY.contains(MidiNote { channel: 16, key: 0 }));
}

#[test]
fn binding_again_lets_go_of_what_either_side_had() {
    let mut map = ControlMap::new();
    map.bind(KNOB, Control::Mute(track(0)));
    map.turn(KNOB, 127);
    assert_eq!(map.mix().muted, 1);
    // The same knob for another control: the mute is let go, and unmuted.
    map.bind(KNOB, Control::Master);
    assert_eq!(map.mix().muted, 0);
    assert_eq!(map.source_of(Control::Mute(track(0))), None);
    // The same control for another knob.
    map.bind(knob(22), Control::Master);
    assert_eq!(map.source_of(Control::Master), Some(knob(22)));
    assert_eq!(map.turn(KNOB, 1), None);
    map.unbind(Control::Master);
    assert_eq!(map.mix().gain, 1.0, "back where it was");
}

#[test]
fn every_binding_survives_the_settings_file() {
    let controls = Control::all(HOST_TRACKS);
    let mut map = ControlMap::new();
    for (i, &control) in controls.iter().enumerate() {
        let (channel, number) = ((i / 64) as u8, (i % 64) as u8);
        let source = if i % 2 == 0 {
            ControlSource::Knob(Knob { channel, controller: number })
        } else {
            ControlSource::Pad(MidiNote { channel, key: number })
        };
        map.bind(source, control);
    }
    let (back, issues) = ControlMap::from_json(&map.to_json());
    assert!(issues.is_empty(), "{issues:?}");
    for control in controls {
        assert!(back.source_of(control).is_some(), "{control:?}");
        assert_eq!(back.source_of(control), map.source_of(control), "{control:?}");
    }
}

#[test]
fn a_bad_binding_is_left_out_and_reported() {
    let bad = ordrumbox_core::json::parse(
        r#"[{"channel":16,"controller":1,"control":"master"},{"channel":0,"controller":1,"control":"volume"},
            {"channel":0,"key":128,"control":"fill"},{"channel":0,"key":1,"control":"explode"}]"#,
    )
    .unwrap();
    let (none, issues) = ControlMap::from_json(&bad);
    let wrong = ["[0].channel", "[1].track", "[2].key", "[3].control"];
    assert_eq!(issues.len(), wrong.len());
    for (issue, wrong) in issues.iter().zip(wrong) {
        assert!(issue.starts_with(&format!("{wrong}: not usable")), "{issue}");
    }
    assert_eq!(none.source_of(Control::Master), None);
}

#[test]
fn a_track_past_the_live_mix_names_no_control() {
    assert_eq!(ControlTrack::new(HOST_TRACKS - 1).map(ControlTrack::index), Some(HOST_TRACKS - 1));
    assert_eq!(ControlTrack::new(HOST_TRACKS), None);
    let past = ordrumbox_core::json::parse(r#"[{"channel":0,"controller":1,"control":"mute","track":64}]"#).unwrap();
    let (map, issues) = ControlMap::from_json(&past);
    assert_eq!((map.source_of(Control::Mute(track(0))), issues.len()), (None, 1));
    assert!(issues[0].starts_with("[0].track: not usable"), "{}", issues[0]);
}

#[test]
fn a_pattern_has_six_controls_a_track_up_to_the_live_mix_s_sixteen() {
    let of_program = Control::all(0).len();
    assert_eq!(of_program, 4 + 13 + 4 + 14);
    assert_eq!(Control::all(2).len(), of_program + 12);
    assert_eq!(Control::all(40).len(), of_program + 6 * HOST_TRACKS);
}

#[test]
fn a_send_knob_raises_the_send_and_the_feedback_knob_the_echo() {
    let mut map = ControlMap::new();
    map.bind(knob(1), Control::EchoSend(track(2)));
    map.bind(knob(2), Control::ReverbSend(track(2)));
    map.bind(knob(3), Control::EchoFeedback);
    map.turn(knob(1), 127);
    map.turn(knob(2), 0);
    map.turn(knob(3), 127);
    let mix = map.mix();
    assert_eq!((mix.tracks[2].echo_send, mix.tracks[2].reverb_send, mix.echo_feedback), (1.0, 0.0, 1.0));
    map.unbind(Control::EchoFeedback);
    assert_eq!(map.mix().echo_feedback, 0.0, "back where it was");
}
