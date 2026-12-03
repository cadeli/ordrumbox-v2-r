//! Perform's triggers played by hand: armed while a pattern plays, heard on
//! the next loop only, refused while stopped.

use super::{CALLBACK, session};
use crate::menu::Command;
use ordrumbox_core::Trigger;

/// Frames of a loop: 4 beats at 120 bpm, at 8000 Hz.
const LOOP: usize = 16_000;
const BEAT: usize = LOOP / 4;
/// A kick on every beat.
const KICKS: &str = r#"{"patterns":[{"name":"p","bpm":120,"tracks":[
    {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]}]}]}"#;

#[test]
fn a_break_silences_the_last_beat_of_the_next_loop_only() {
    let (mut s, mut audio) = session(KICKS);
    s.run(Command::Perform(Trigger::Break));
    assert!(s.message().contains("Space plays") && !s.is_trigger_lit(Trigger::Break), "refused while stopped");

    s.toggle_play();
    let (mut left, mut right) = (vec![0.0; CALLBACK], vec![0.0; CALLBACK]);
    let mut heard = Vec::new();
    while heard.len() < 4 * LOOP {
        if heard.len() == 4 * CALLBACK {
            s.run(Command::Perform(Trigger::Break));
            assert!(s.is_trigger_lit(Trigger::Break), "armed");
        }
        s.update();
        audio.render(&mut left, &mut right);
        heard.extend_from_slice(&left);
    }
    let last_beat_heard = |k: usize| heard[k * LOOP + 3 * BEAT..(k + 1) * LOOP].iter().any(|v| v.abs() > 1e-4);
    let silent: Vec<usize> = (0..4).filter(|&k| !last_beat_heard(k)).collect();
    assert_eq!(silent.len(), 1, "one loop breaks: {silent:?}");
    assert!(silent[0] >= 1, "the next loop, not the one playing");
    let first_beats = |k: usize| heard[k * LOOP..k * LOOP + 3 * BEAT].iter().any(|v| v.abs() > 1e-4);
    assert!(first_beats(silent[0]), "the loop's other beats play");
    assert!(!s.is_trigger_lit(Trigger::Break), "over after its loop");
}

#[test]
fn a_trigger_pressed_twice_is_called_off_and_stop_forgets_it() {
    let (mut s, mut audio) = session(KICKS);
    s.toggle_play();
    super::run(&mut s, &mut audio, CALLBACK);
    s.run(Command::Perform(Trigger::Drop));
    s.run(Command::Perform(Trigger::Drop));
    assert!(!s.is_trigger_lit(Trigger::Drop) && s.message().contains("called off"));
    s.run(Command::Perform(Trigger::Sweep));
    s.toggle_play();
    assert!(!s.is_trigger_lit(Trigger::Sweep), "forgotten on stop");
}

#[test]
fn perform_by_itself_breaks_the_last_loop_of_the_intro() {
    // Full variation: the intro's last loop (the 4th) surely sweeps, then breaks.
    let (mut s, mut audio) = session(
        r#"{"patterns":[{"name":"p","bpm":120,"composeVariation":100,"tracks":[
            {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]}]}]}"#,
    );
    s.run(Command::PerformAuto);
    assert!(s.perform_auto());
    s.toggle_play();
    let (mut left, mut right) = (vec![0.0; CALLBACK], vec![0.0; CALLBACK]);
    let mut heard = Vec::new();
    while heard.len() < 5 * LOOP {
        s.update();
        audio.render(&mut left, &mut right);
        heard.extend_from_slice(&left);
    }
    let last_beat_heard = |k: usize| heard[k * LOOP + 3 * BEAT..(k + 1) * LOOP].iter().any(|v| v.abs() > 1e-4);
    assert_eq!((0..5).map(last_beat_heard).collect::<Vec<_>>(), [true, true, true, false, true]);

    s.run(Command::Undo);
    assert!(!s.perform_auto(), "one undo step");
}
