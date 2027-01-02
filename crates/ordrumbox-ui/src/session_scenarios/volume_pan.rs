//! A volume, a pan, a time, a frequency and a groove read and are typed the same way in every view.

use super::session;
use crate::command::Command;
use crate::panel::{self, EditorTab, Id, Kind, LfoParam};
use crate::panes::EditorPane;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::session::Session;
use crate::view::{Shown, min_window_size};

const LIBRARY: &str =
    r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","volume":0.8,"pan":-0.2,"echoSend":0.25,"loopLength":6}]}]}"#;

/// The session on `view`, the track editor beside it, in a window that shows everything.
fn open(view: Command) -> Session {
    let (mut s, _) = session(LIBRARY);
    s.run(view);
    s.show_pane(EditorPane::Track);
    let (width, height) = min_window_size(Scale::ONE, Shown::all());
    s.set_size((width, height, Scale::ONE));
    s
}

/// What control `id` shows, and the number its entry would hold.
fn shown(s: &Session, id: Id) -> (String, f64) {
    let (width, height, scale) = s.chrome.panel_size;
    let items = s.panel_layout(width, height, scale).items;
    match &panel::find(&items, id).expect("the control").kind {
        Kind::Value { spec, value, text, .. } => (text.clone(), spec.shown(*value)),
        other => panic!("{id:?}: {other:?}"),
    }
}

#[test]
fn the_mixer_and_the_track_editor_show_a_volume_and_a_pan_alike() {
    let s = open(Command::Mixer);
    for id in [Id::TrackVolume(0), Id::KnobBar("volume")] {
        assert_eq!(shown(&s, id), ("80 %".to_owned(), 80.0), "{id:?}");
    }
    for id in [Id::MixerKnob(0, "pan"), Id::KnobBar("pan")] {
        assert_eq!(shown(&s, id), ("L 20".to_owned(), -20.0), "{id:?}");
    }
    assert_eq!(shown(&s, Id::MixerKnob(0, "echoSend")), ("25 %".to_owned(), 25.0));
    assert_eq!(shown(&s, Id::Master("volume")), ("100 %".to_owned(), 100.0));
}

#[test]
fn an_effect_s_mix_reads_in_percent_as_a_send_does() {
    let s = open(Command::Mixer);
    for (id, text) in [("reverbMix", "0 %"), ("saturationBlend", "100 %"), ("delayFeedback", "40 %")] {
        assert_eq!(shown(&s, Id::Fx(id)).0, text, "{id}");
    }
    assert_eq!(shown(&s, Id::Returns("echoFeedback")).0, "55 %");
}

#[test]
fn a_pan_and_a_volume_are_typed_out_of_100() {
    let mut s = open(Command::Mixer);
    type_in(&mut s, Id::MixerKnob(0, "pan"), "35");
    type_in(&mut s, Id::TrackVolume(0), "50");
    let track = s.track(0).unwrap();
    assert_eq!((track.pan, track.volume), (0.35, 0.5));
}

/// The number `typed` in the entry of control `id`.
fn type_in(s: &mut Session, id: Id, typed: &str) {
    let (width, height, scale) = s.chrome.panel_size;
    let items = s.panel_layout(width, height, scale).items;
    let Kind::Value { spec, .. } = panel::find(&items, id).unwrap().kind else { panic!("{id:?}") };
    s.show_entry(id, Some(spec), String::new(), typed.to_owned());
    s.commit_entry();
}

#[test]
fn the_master_s_compressor_and_filters_read_as_a_track_s() {
    let mut s = open(Command::Mixer);
    let master = [("ratio", "3.0:1"), ("threshold", "-24.0 dB"), ("attack", "20 ms"), ("release", "200 ms")];
    for (key, text) in master.into_iter().chain([("multiband", "0 %"), ("lowcut", "20 Hz"), ("ceiling", "-1.0 dB")]) {
        assert_eq!(shown(&s, Id::Master(key)).0, text, "{key}");
    }
    for (key, text) in [("compRatio", "4.0:1"), ("compThresholdDb", "-18.0 dB"), ("filterCutoff", "20 Hz")] {
        assert_eq!(shown(&s, Id::Fx(key)).0, text, "{key}");
    }
    type_in(&mut s, Id::Master("attack"), "15");
    assert_eq!(shown(&s, Id::Master("attack")), ("15 ms".to_owned(), 15.0));
    assert_eq!(s.message, "master: Attack 15 ms");
    s.set_returns_value("echoFeedback", 0.55);
    assert_eq!(s.message, "Echo feedback 55 %");
}

#[test]
fn an_lfo_s_ends_read_as_the_setting_it_moves() {
    let mut s = open(Command::Mixer);
    let ends = |s: &mut Session, i: u8| {
        s.open_lfo_popup(i, 0, Rect::default());
        [LfoParam::Min, LfoParam::Max].map(|param| shown(s, Id::Lfo(i, param)).0)
    };
    let expected = [
        ["20 Hz", "20.0 kHz"],
        ["0.71", "18.71"],
        ["0 %", "100 %"],
        ["L 100", "R 100"],
        ["-24 st", "+24 st"],
        ["0 %", "100 %"],
        ["60 ms", "600 ms"],
        ["0 %", "100 %"],
        ["0 %", "100 %"],
        ["0 %", "100 %"],
        ["0 %", "95 %"],
    ];
    for (i, texts) in (0..).zip(expected) {
        assert_eq!(ends(&mut s, i), texts, "LFO {i}");
    }
    s.open_lfo_popup(2, 0, Rect::default());
    type_in(&mut s, Id::Lfo(2, LfoParam::Max), "60");
    assert_eq!(ends(&mut s, 2), ["0 %", "60 %"]);
}

#[test]
fn a_loop_and_a_groove_read_alike_wherever_they_are_set() {
    let mut s = open(Command::Orbit);
    s.editors.tab = EditorTab::Loop;
    for id in [Id::OrbitLoop(0), Id::Loop("loopLength")] {
        assert_eq!(shown(&s, id), ("6".to_owned(), 6.0), "{id:?}");
    }
    assert_eq!(shown(&s, Id::PatternGrooveAmount).0, "0 %");
    type_in(&mut s, Id::Loop("grooveAmount"), "33");
    assert_eq!(shown(&s, Id::Loop("grooveAmount")), ("33 %".to_owned(), 33.0));
}
