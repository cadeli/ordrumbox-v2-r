//! Perform's controls held: a stutter repeats the stretch heard last while
//! it is held, or to the loop's start when clicked, then the pattern plays on
//! where it would have been; a trigger held past its first beat stops on the
//! next beat once let go, a click leaves it on.

use std::time::{Duration, Instant};

use super::{CALLBACK, session};
use crate::panel::TriggerLight;
use crate::session::{Holder, PerformControl, Session};
use ordrumbox_core::{Stutter, Trigger};

/// Frames of a loop: 4 beats at 120 bpm, at 8000 Hz.
const LOOP: usize = 16_000;
const BEAT: usize = LOOP / 4;
/// The frames of a second.
const RATE: f64 = 8000.0;
/// A kick on the first beat only.
const ONE_KICK: &str = r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK","notes":[{"beat":0}]}]}]}"#;
/// A kick on every beat.
const KICKS: &str = r#"{"patterns":[{"name":"p","bpm":120,"tracks":[
    {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]}]}]}"#;

/// A control pressed, or let go, by the mouse.
#[derive(Debug, Clone, Copy)]
enum Act {
    Hold(PerformControl),
    LetGo(PerformControl),
}

/// `loops` loops of the session playing, each act of `acts` done after its
/// frames, at the time those frames take; what was heard.
fn play_holding(
    s: &mut Session,
    audio: &mut ordrumbox_engine::AudioSide,
    loops: usize,
    acts: &[(usize, Act)],
) -> Vec<f32> {
    let start = Instant::now();
    s.toggle_play();
    let (mut left, mut right) = (vec![0.0; CALLBACK], vec![0.0; CALLBACK]);
    let mut heard = Vec::new();
    while heard.len() < loops * LOOP {
        let now = start + Duration::from_secs_f64(heard.len() as f64 / RATE);
        for &(_, act) in acts.iter().filter(|(at, _)| heard.len() == at.next_multiple_of(CALLBACK)) {
            match act {
                Act::Hold(control) => s.press_perform(control, Holder::Pointer, now),
                Act::LetGo(control) => {
                    s.release_perform(Holder::Pointer, Some(control), now);
                }
            }
        }
        s.update();
        audio.render(&mut left, &mut right);
        heard.extend_from_slice(&left);
    }
    heard
}

/// Whether the first frames of beat `beat` (from the first loop's start) sound in `heard`.
fn beat_sounds(heard: &[f32], beat: usize) -> bool {
    heard[beat * BEAT..beat * BEAT + BEAT / 8].iter().any(|v| v.abs() > 1e-4)
}

#[test]
fn a_stutter_held_repeats_the_last_beat_until_let_go() {
    let (mut s, mut audio) = session(ONE_KICK);
    let beat = PerformControl::Stutter(Stutter::Beat);
    let acts = [(BEAT / 2, Act::Hold(beat)), (2 * BEAT + BEAT / 2, Act::LetGo(beat))];
    let heard = play_holding(&mut s, &mut audio, 2, &acts);
    let kicks: Vec<usize> = (0..8).filter(|&b| beat_sounds(&heard, b)).collect();
    assert_eq!(kicks, [0, 1, 2, 4], "beats 1 and 2 play beat 0 again; let go, beat 3 as written");
}

#[test]
fn a_stutter_held_across_the_loop_s_end_goes_on_then_lets_the_pattern_play_where_it_is() {
    let (mut s, mut audio) = session(ONE_KICK);
    // From beat 1, the silent half of beat 0 again and again, past the loop's end.
    let half = PerformControl::Stutter(Stutter::Half);
    let acts = [(BEAT / 2, Act::Hold(half)), (LOOP + BEAT / 2, Act::LetGo(half))];
    let heard = play_holding(&mut s, &mut audio, 3, &acts);
    let kicks: Vec<usize> = (0..12).filter(|&b| beat_sounds(&heard, b)).collect();
    assert_eq!(kicks, [0, 8], "the second loop's kick stuttered away; the third plays as written");
}

#[test]
fn a_stutter_clicked_before_its_first_stretch_plays_to_the_start_of_the_loop() {
    let (mut s, mut audio) = session(ONE_KICK);
    let beat = PerformControl::Stutter(Stutter::Beat);
    // Pressed between two beats: it starts on the next one, repeating the kick before it.
    let acts = [(BEAT / 2, Act::Hold(beat)), (BEAT / 2 + CALLBACK, Act::LetGo(beat))];
    let heard = play_holding(&mut s, &mut audio, 2, &acts);
    let kicks: Vec<usize> = (0..8).filter(|&b| beat_sounds(&heard, b)).collect();
    assert_eq!(kicks, [0, 1, 2, 3, 4], "the loop stutters to its start, then plays as written");
    assert!(s.message().contains("start of the loop"));
}

#[test]
fn a_stutter_clicked_at_a_beat_rolls_to_the_start_of_the_loop() {
    let (mut s, mut audio) = session(KICKS);
    let eighth = PerformControl::Stutter(Stutter::Eighth);
    let acts = [(BEAT, Act::Hold(eighth)), (BEAT + CALLBACK, Act::LetGo(eighth))];
    let heard = play_holding(&mut s, &mut audio, 2, &acts);
    let kicks: Vec<usize> = (0..8).filter(|&b| beat_sounds(&heard, b)).collect();
    assert_eq!(kicks, [0, 1, 4, 5, 6, 7], "the silent eighth rolled to the loop's start; the next loop as written");
}

#[test]
fn a_stutter_lights_armed_while_held_then_heard() {
    let (mut s, mut audio) = session(KICKS);
    let beat = PerformControl::Stutter(Stutter::Beat);
    s.press_perform(beat, Holder::Key, Instant::now());
    assert!(s.message().contains("Space plays"), "refused while stopped");
    s.release_perform(Holder::Key, Some(beat), Instant::now());
    s.toggle_play();
    super::run(&mut s, &mut audio, CALLBACK);
    s.press_perform(beat, Holder::Key, Instant::now());
    assert_eq!(s.stutter_light(Stutter::Beat), TriggerLight::Armed);
    super::run(&mut s, &mut audio, BEAT);
    assert_eq!(s.stutter_light(Stutter::Beat), TriggerLight::Heard);
    s.toggle_play();
    assert_eq!(s.stutter_light(Stutter::Beat), TriggerLight::Off, "forgotten on stop");
}

#[test]
fn a_drop_held_stops_on_the_beat_after_it_is_let_go() {
    let (mut s, mut audio) = session(KICKS);
    let drop = PerformControl::Trigger(Trigger::Drop);
    let acts = [(BEAT / 2, Act::Hold(drop)), (2 * BEAT + BEAT / 2, Act::LetGo(drop))];
    let heard = play_holding(&mut s, &mut audio, 1, &acts);
    let kicks: Vec<usize> = (0..4).filter(|&b| beat_sounds(&heard, b)).collect();
    assert_eq!(kicks, [0, 3]);
    assert!(s.message().contains("let go"));
}

#[test]
fn a_drop_clicked_stays_on_to_the_loop_s_end() {
    let (mut s, mut audio) = session(KICKS);
    let drop = PerformControl::Trigger(Trigger::Drop);
    let acts = [(BEAT / 2, Act::Hold(drop)), (BEAT / 2 + CALLBACK, Act::LetGo(drop))];
    let heard = play_holding(&mut s, &mut audio, 1, &acts);
    let kicks: Vec<usize> = (0..4).filter(|&b| beat_sounds(&heard, b)).collect();
    assert_eq!(kicks, [0], "a click, not a hold");
}
