//! Perform's triggers played by hand: heard from the next beat of the loop
//! playing (else on the next loop) to its end, stopped on a beat when
//! pressed again, refused while stopped.

use super::{BEAT_FRAMES, CALLBACK_FRAMES, KICKS, LOOP_FRAMES, listen, session};
use crate::command::Command;
use crate::panel::TriggerLight;
use ordrumbox_core::Trigger;

/// [`session`], the master's compressor off: letting go slowly, it would
/// carry what a loop played into the start of the next.
fn session_out_of_the_compressor(json: &str) -> (super::Session, ordrumbox_engine::AudioSide) {
    let (mut s, audio) = session(json);
    s.set_master_value(crate::master::COMP_BYPASS, 1.0);
    (s, audio)
}

/// `loops` loops of the session playing, each command of `presses` run
/// after its frames; what was heard.
fn play_pressing(
    s: &mut super::Session,
    audio: &mut ordrumbox_engine::AudioSide,
    loops: usize,
    presses: &[(usize, Command)],
) -> Vec<f32> {
    s.toggle_play();
    listen(s, audio, loops * LOOP_FRAMES, |s, heard| {
        for &(_, press) in presses.iter().filter(|(at, _)| heard == at.next_multiple_of(CALLBACK_FRAMES)) {
            s.run(press);
        }
    })
}

/// Whether anything sounds over frames `from..to` of `heard`.
fn sounds(heard: &[f32], from: usize, to: usize) -> bool {
    heard[from..to].iter().any(|v| v.abs() > 1e-4)
}

/// Those of `loops` whose frames `from..to` (from the loop's start) differ
/// from loop `played`'s in `heard`. The first loop has no tail of another:
/// a loop played after one as written is the one to compare with.
fn changed(heard: &[f32], played: usize, loops: std::ops::Range<usize>, from: usize, to: usize) -> Vec<usize> {
    loops.filter(|&k| differs(heard, (k * LOOP_FRAMES, played * LOOP_FRAMES), from, to)).collect()
}

/// Whether frames `from..to` of the loops that start at `a` and at `b` differ in `heard`.
fn differs(heard: &[f32], (a, b): (usize, usize), from: usize, to: usize) -> bool {
    let part = |start: usize| &heard[start + from..start + to];
    part(a).iter().zip(part(b)).any(|(x, y)| (x - y).abs() > 1e-4)
}

#[test]
fn a_fill_pressed_early_rolls_the_last_beat_of_its_own_loop_only() {
    let (mut s, mut audio) = session_out_of_the_compressor(KICKS);
    s.run(Command::Perform(Trigger::Fill));
    assert!(
        s.message().contains("Space plays") && s.trigger_light(Trigger::Fill) == TriggerLight::Off,
        "refused while stopped"
    );

    let heard = play_pressing(&mut s, &mut audio, 4, &[(BEAT_FRAMES / 2, Command::Perform(Trigger::Fill))]);
    assert_eq!(changed(&heard, 3, 0..3, 3 * BEAT_FRAMES, LOOP_FRAMES), [0], "the loop playing, and it alone");
    assert!(changed(&heard, 3, 0..1, BEAT_FRAMES, 3 * BEAT_FRAMES).is_empty(), "the loop's other beats as written");
    assert!(sounds(&heard, 3 * BEAT_FRAMES + BEAT_FRAMES / 2, LOOP_FRAMES), "no blank: the roll sounds to the end");
    assert!(s.trigger_light(Trigger::Fill) == TriggerLight::Off, "over after its loop");
}

#[test]
fn a_fill_lights_armed_then_heard_on_its_last_beat_only() {
    let (mut s, mut audio) = session(KICKS);
    s.toggle_play();
    super::run(&mut s, &mut audio, CALLBACK_FRAMES);
    s.run(Command::Perform(Trigger::Fill));
    assert!(s.message().contains("next beat"));
    assert_eq!(s.trigger_light(Trigger::Fill), TriggerLight::Armed, "armed");
    super::run(&mut s, &mut audio, 2 * BEAT_FRAMES);
    assert_eq!(s.trigger_light(Trigger::Fill), TriggerLight::Armed, "before the roll");
    super::run(&mut s, &mut audio, BEAT_FRAMES);
    assert_eq!(s.trigger_light(Trigger::Fill), TriggerLight::Heard, "the roll");
    super::run(&mut s, &mut audio, BEAT_FRAMES);
    assert_eq!(s.trigger_light(Trigger::Fill), TriggerLight::Off, "over after its loop");
}

#[test]
fn a_drop_is_heard_from_the_next_beat_to_the_loop_s_end() {
    let (mut s, mut audio) = session(KICKS);
    let heard = play_pressing(&mut s, &mut audio, 2, &[(CALLBACK_FRAMES, Command::Perform(Trigger::Drop))]);
    assert!(sounds(&heard, 0, BEAT_FRAMES / 2), "the beat it was pressed on plays");
    assert!(!sounds(&heard, BEAT_FRAMES, LOOP_FRAMES), "the kick out from the next beat");
    assert!(sounds(&heard, LOOP_FRAMES, LOOP_FRAMES + BEAT_FRAMES / 2), "back on the next loop");

    let (mut s, mut audio) = session(KICKS);
    s.toggle_play();
    super::run(&mut s, &mut audio, CALLBACK_FRAMES);
    s.run(Command::Perform(Trigger::Drop));
    super::run(&mut s, &mut audio, BEAT_FRAMES);
    assert_eq!(s.trigger_light(Trigger::Drop), TriggerLight::Heard);
}

#[test]
fn a_drop_pressed_again_stops_on_the_next_beat() {
    let (mut s, mut audio) = session(KICKS);
    let drop = Command::Perform(Trigger::Drop);
    let heard = play_pressing(&mut s, &mut audio, 1, &[(BEAT_FRAMES / 2, drop), (BEAT_FRAMES + BEAT_FRAMES / 2, drop)]);
    assert!(s.message().contains("stops"));
    assert!(!sounds(&heard, BEAT_FRAMES, 2 * BEAT_FRAMES), "beat 1 dropped");
    assert!(
        sounds(&heard, 2 * BEAT_FRAMES, 2 * BEAT_FRAMES + BEAT_FRAMES / 2)
            && sounds(&heard, 3 * BEAT_FRAMES, 3 * BEAT_FRAMES + BEAT_FRAMES / 2)
    );

    // Pressed once more after it stopped: dropped again.
    let (mut s, mut audio) = session(KICKS);
    let presses = [0, 1, 2].map(|beat| (beat * BEAT_FRAMES + BEAT_FRAMES / 2, drop));
    let heard = play_pressing(&mut s, &mut audio, 1, &presses);
    let kicks: Vec<usize> =
        (0..4).filter(|b| sounds(&heard, b * BEAT_FRAMES, b * BEAT_FRAMES + BEAT_FRAMES / 2)).collect();
    assert_eq!(kicks, [0, 2]);
}

#[test]
fn a_fill_called_off_before_its_last_beat_is_not_heard() {
    let (mut s, mut audio) = session(KICKS);
    let fill = Command::Perform(Trigger::Fill);
    let heard = play_pressing(&mut s, &mut audio, 3, &[(BEAT_FRAMES / 2, fill), (BEAT_FRAMES + BEAT_FRAMES / 2, fill)]);
    assert!(s.message().contains("called off"));
    assert!(changed(&heard, 2, 0..2, 3 * BEAT_FRAMES, LOOP_FRAMES).is_empty(), "every last beat as written");
}

#[test]
fn a_trigger_pressed_late_in_a_loop_still_plays_on_the_next() {
    let (mut s, mut audio) = session(KICKS);
    // On the last beat of the second loop: the third loop drops the kick.
    let drop = Command::Perform(Trigger::Drop);
    let heard = play_pressing(&mut s, &mut audio, 4, &[(LOOP_FRAMES + 3 * BEAT_FRAMES + BEAT_FRAMES / 2, drop)]);
    let dropped: Vec<usize> = (0..4).filter(|&k| !sounds(&heard, k * LOOP_FRAMES, (k + 1) * LOOP_FRAMES)).collect();
    assert_eq!(dropped, [2]);
}

#[test]
fn a_trigger_pressed_twice_is_called_off_and_stop_forgets_it() {
    let (mut s, mut audio) = session(KICKS);
    s.toggle_play();
    super::run(&mut s, &mut audio, CALLBACK_FRAMES);
    s.run(Command::Perform(Trigger::Drop));
    s.run(Command::Perform(Trigger::Drop));
    assert!(s.trigger_light(Trigger::Drop) == TriggerLight::Off && s.message().contains("called off"));
    s.run(Command::Perform(Trigger::Sweep));
    s.toggle_play();
    assert!(s.trigger_light(Trigger::Sweep) == TriggerLight::Off, "forgotten on stop");
}

#[test]
fn perform_by_itself_fills_the_last_loop_of_the_intro() {
    // Full variation: the intro's last loop (the 4th) surely sweeps, then fills.
    let (mut s, mut audio) = session(
        r#"{"patterns":[{"name":"p","bpm":120,"composeVariation":100,"tracks":[
            {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]}]}]}"#,
    );
    s.run(Command::PerformAuto);
    assert!(s.is_perform_auto());
    s.toggle_play();
    let mut lights = Vec::new();
    let heard = listen(&mut s, &mut audio, 5 * LOOP_FRAMES, |s, at| {
        lights.push((at, s.trigger_light(Trigger::Sweep), s.trigger_light(Trigger::Fill)));
    });
    assert_eq!(changed(&heard, 1, 2..4, 0, LOOP_FRAMES), [3]);
    let sweep_heard: Vec<usize> =
        lights.iter().filter(|(_, sweep, _)| *sweep == TriggerLight::Heard).map(|(at, ..)| at / LOOP_FRAMES).collect();
    assert!(!sweep_heard.is_empty() && sweep_heard.iter().all(|&l| l == 3), "the sweep's button, in its loop");
    let fill_heard = lights.iter().filter(|(_, _, fill)| *fill == TriggerLight::Heard).map(|(at, ..)| *at);
    assert!(fill_heard.clone().count() > 0, "the fill's button lights");
    assert!(
        fill_heard
            .clone()
            .all(|at| (3 * LOOP_FRAMES + 3 * BEAT_FRAMES - CALLBACK_FRAMES..4 * LOOP_FRAMES).contains(&at)),
        "on its last beat"
    );
    let fill_armed = lights.iter().any(|(at, _, fill)| *fill == TriggerLight::Armed && *at < 3 * LOOP_FRAMES);
    assert!(fill_armed, "lit ahead, as when pressed");
    assert!(
        sounds(&heard, 3 * LOOP_FRAMES + 3 * BEAT_FRAMES + BEAT_FRAMES / 2, 4 * LOOP_FRAMES),
        "its last beat rolls"
    );

    s.run(Command::Undo);
    assert!(!s.is_perform_auto(), "one undo step");
}

/// A pattern Perform fills and sweeps by itself in its 4th loop, and one without.
const TWO_PATTERNS: &str = r#"{"patterns":[
    {"name":"a","bpm":120,"autoPerform":true,"composeVariation":100,"tracks":[
        {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]}]},
    {"name":"b","bpm":120,"tracks":[
        {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]}]}]}"#;

#[test]
fn a_pattern_chosen_after_the_next_loop_is_posted_plays_without_the_other_s_moves() {
    let (mut s, mut audio) = session(TWO_PATTERNS);
    s.toggle_play();
    let heard = listen(&mut s, &mut audio, 5 * LOOP_FRAMES, |s, at| {
        if at == (2 * LOOP_FRAMES + 3 * BEAT_FRAMES).next_multiple_of(CALLBACK_FRAMES) {
            s.show_pattern(1);
        }
    });
    assert!(changed(&heard, 4, 3..4, BEAT_FRAMES, LOOP_FRAMES).is_empty(), "b's first loop as written");
}

#[test]
fn a_pattern_launched_at_once_plays_without_the_other_s_moves() {
    let (mut s, mut audio) = session_out_of_the_compressor(TWO_PATTERNS);
    s.toggle_play();
    // In the loop of `a` that fills.
    let launched = (3 * LOOP_FRAMES + BEAT_FRAMES / 2).next_multiple_of(CALLBACK_FRAMES);
    let heard = listen(&mut s, &mut audio, launched + 2 * LOOP_FRAMES, |s, at| {
        if at == launched {
            s.select_pattern_now(1);
        }
    });
    assert!(
        !differs(&heard, (launched, launched + LOOP_FRAMES), BEAT_FRAMES, LOOP_FRAMES),
        "b as written from the launch"
    );
}

#[test]
fn a_track_removed_while_a_drop_plays_leaves_the_drop_on_its_own_tracks() {
    let (mut s, mut audio) = session(
        r#"{"patterns":[{"name":"p","bpm":120,"tracks":[
            {"name":"KICK","notes":[{"beat":0},{"beat":2}]},
            {"name":"SNARE","samplePath":"k","autoAssign":false,"notes":[{"beat":1},{"beat":3}]}]}]}"#,
    );
    s.toggle_play();
    super::run(&mut s, &mut audio, CALLBACK_FRAMES);
    s.run(Command::Perform(Trigger::Drop));
    super::run(&mut s, &mut audio, LOOP_FRAMES);
    assert_eq!(s.editor.remove_track(0, 0), Ok(()));
    s.edited();
    // The rest of the drop's loop: the snare of beats 1 and 3.
    assert!(super::run(&mut s, &mut audio, 3 * BEAT_FRAMES) > 1.0, "the snare plays on");
}

#[test]
fn a_trigger_pressed_too_close_to_the_loop_s_end_waits_for_the_loop_after() {
    let (mut s, mut audio) = session(KICKS);
    // 64 ms before the second loop ends: the engine may be past it already.
    let drop = Command::Perform(Trigger::Drop);
    let heard = play_pressing(&mut s, &mut audio, 4, &[(2 * LOOP_FRAMES - 2 * CALLBACK_FRAMES, drop)]);
    let dropped: Vec<usize> = (0..4).filter(|&k| !sounds(&heard, k * LOOP_FRAMES, (k + 1) * LOOP_FRAMES)).collect();
    assert_eq!(dropped, [3]);
}

#[test]
fn a_trigger_waiting_for_the_loop_after_is_called_off_by_a_second_press() {
    let (mut s, mut audio) = session(KICKS);
    // Both presses too close to the loop's end for the next one.
    let drop = Command::Perform(Trigger::Drop);
    let presses = [2, 1].map(|callbacks| (2 * LOOP_FRAMES - callbacks * CALLBACK_FRAMES, drop));
    let heard = play_pressing(&mut s, &mut audio, 5, &presses);
    assert!(s.message().contains("called off"), "{}", s.message());
    assert!((0..5).all(|k| sounds(&heard, k * LOOP_FRAMES, (k + 1) * LOOP_FRAMES)), "no loop drops the kick");
}
