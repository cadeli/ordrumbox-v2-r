//! A volume and a pan read and are typed the same way in every view.

use super::session;
use crate::command::Command;
use crate::panel::{self, Id, Kind};
use crate::scale::Scale;
use crate::session::Session;
use crate::view::{Shown, min_window_size};

const LIBRARY: &str =
    r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","volume":0.8,"pan":-0.2,"echoSend":0.25}]}]}"#;

/// The session on `view`, in a window that shows everything.
fn open(view: Command) -> Session {
    let (mut s, _) = session(LIBRARY);
    s.run(view);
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
    let (width, height, scale) = s.chrome.panel_size;
    for (id, typed) in [(Id::MixerKnob(0, "pan"), "35"), (Id::TrackVolume(0), "50")] {
        let items = s.panel_layout(width, height, scale).items;
        let Kind::Value { spec, .. } = panel::find(&items, id).unwrap().kind else { panic!("{id:?}") };
        s.show_entry(id, Some(spec), String::new(), typed.to_owned());
        s.commit_entry();
    }
    let track = s.track(0).unwrap();
    assert_eq!((track.pan, track.volume), (0.35, 0.5));
}
