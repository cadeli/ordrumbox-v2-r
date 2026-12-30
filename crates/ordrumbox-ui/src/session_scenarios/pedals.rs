//! The pedals played: each footswitch and the solo button clicked where they
//! are shown, and what is heard.

use super::super::Session;
use super::{BEAT_FRAMES, LOOP_FRAMES, WINDOW, demo_session, listen};
use crate::command::Command;
use crate::editors::FX_DEFS;
use crate::panel::{self, Id};
use crate::ui_input::Button;
use ordrumbox_core::{Library, Switch};
use ordrumbox_engine::AudioSide;
use ordrumbox_test_support::{ScratchDir, peak, rms, scratch_dir};

/// The pedals of the SNARE, which plays with the KICK that would duck it;
/// `settings` are more of its keys. Its samples go to folder `name`.
fn pedals(name: &str, settings: &str) -> (Session, AudioSide, ScratchDir) {
    let dir = scratch_dir(name);
    let (mut s, audio) = demo_session(&dir.join("samples"));
    let json = format!(
        r#"{{"patterns":[{{"name":"p","bpm":120,"tracks":[{{"name":"KICK","notes":[{{"beat":0}},{{"beat":2}}]}},
        {{"name":"SNARE","sidechainSource":"KICK"{settings},"notes":[{{"beat":0}},{{"beat":1}}]}}]}}]}}"#
    );
    s.put_library(Library::parse(&json).unwrap().0, "the test's library");
    s.set_size(WINDOW);
    s.select_track(1);
    s.run(Command::Pedals);
    // The master's compressor would level what a pedal changes.
    s.activate(Id::Master(crate::master::COMP_BYPASS));
    (s, audio, dir)
}

fn click(s: &mut Session, id: Id) {
    let items = s.panel_layout(WINDOW.0, WINDOW.1, WINDOW.2).items;
    let (x, y) = panel::find(&items, id).unwrap_or_else(|| panic!("{id:?} is not shown")).rect.center();
    assert!(s.mouse_down(WINDOW, x, y, Button::Left, false), "{id:?}");
    s.mouse_up();
}

/// A loop played from a stop, after the sound before it is cut.
fn heard(s: &mut Session, audio: &mut AudioSide) -> Vec<f32> {
    s.panic();
    // The settings changed are reached.
    listen(s, audio, LOOP_FRAMES, |_, _| {});
    s.toggle_play();
    let sound = listen(s, audio, LOOP_FRAMES, |_, _| {});
    s.toggle_play();
    sound
}

/// The most two sounds differ by.
fn difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

/// The least a pedal changes the sound by.
const HEARD: f32 = 0.002;

#[test]
fn every_footswitch_changes_the_sound_and_gives_it_back() {
    for (i, fx) in (0..).zip(&FX_DEFS) {
        // A flat equalizer has nothing to turn on; the others start at their defaults.
        let settings = if fx.key == "eqOn" { r#","eqOn":false,"eqHighDb":-12"# } else { "" };
        let (mut s, mut audio, _dir) = pedals("pedals-switches", settings);
        let dry = heard(&mut s, &mut audio);
        click(&mut s, Id::FxPower(i));
        let wet = heard(&mut s, &mut audio);
        assert!(difference(&dry, &wet) > HEARD, "{}: {}", fx.label, difference(&dry, &wet));
        click(&mut s, Id::FxPower(i));
        assert_eq!(difference(&dry, &heard(&mut s, &mut audio)), 0.0, "{}: off again", fx.label);
    }
}

#[test]
fn solo_plays_the_track_alone_muted_or_not() {
    // The loudest of a beat: the KICK plays on 0 and 2, the SNARE on 0 and 1.
    let beats = |sound: &[f32]| [0, 1, 2].map(|beat| peak(&sound[beat * BEAT_FRAMES..][..BEAT_FRAMES]));
    let (mut s, mut audio, _dir) = pedals("pedals-solo", "");
    let [together, snare, kick] = beats(&heard(&mut s, &mut audio));
    assert!(together > kick && kick > 0.0 && snare > 0.0);
    click(&mut s, Id::MixerToggle(1, Switch::Solo));
    assert_eq!(beats(&heard(&mut s, &mut audio)), [snare, snare, 0.0]);
    click(&mut s, Id::MixerToggle(1, Switch::Solo));
    assert_eq!(beats(&heard(&mut s, &mut audio)), [together, snare, kick]);

    let (mut s, mut audio, _dir) = pedals("pedals-muted", r#","mute":true"#);
    assert_eq!(beats(&heard(&mut s, &mut audio)), [kick, 0.0, kick], "muted");
    click(&mut s, Id::MixerToggle(1, Switch::Solo));
    assert_eq!(beats(&heard(&mut s, &mut audio)), [snare, snare, 0.0], "its solo wins over its mute");
}

#[test]
fn a_track_soloed_is_still_ducked_by_its_key_unless_that_is_muted() {
    // The SNARE plays on beats 0, with the KICK, and 1, alone.
    let beats = |sound: &[f32]| [0, 1, 2].map(|beat| rms(&sound[beat * BEAT_FRAMES..][..BEAT_FRAMES]));
    let (mut s, mut audio, _dir) = pedals("pedals-key", r#","duckAmount":1.0,"duckReleaseMs":10"#);
    click(&mut s, Id::MixerToggle(1, Switch::Solo));
    let [ducked, alone, kick] = beats(&heard(&mut s, &mut audio));
    assert!(ducked < alone * 0.85, "{ducked} of {alone}");
    assert_eq!(kick, 0.0, "the KICK is not heard");
    s.switch_track(0, Switch::Mute);
    let [with_kick, alone, _] = beats(&heard(&mut s, &mut audio));
    assert_eq!(with_kick, alone, "a muted track keys nothing");
}
