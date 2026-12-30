//! What plays goes on where it is: a song or a pattern whose loop, tempo,
//! place in the library or neighbours change while it plays, and the notes
//! recorded meanwhile.

use super::super::Session;
use super::super::session_transport::LoopSpan;
use super::{BEAT_FRAMES, CALLBACK_FRAMES, KICKS, LIBRARY, LOOP_FRAMES, listen, playing_in_auto_mode, run, session};
use crate::command::Command;
use crate::menu_action::LoopTarget;
use crate::panel::{Id, Kind, TriggerLight};
use crate::play_mode::PlayMode;
use crate::test_support::SIZE;
use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Library, Trigger, json};
use ordrumbox_engine::AudioSide;

/// Two songs of 8 measures of a kick on every beat.
const TWO_SONGS: &str = r#"{"songs":[
    {"id":"a","name":"A","bpm":120,"clips":[{"pattern":"p","startMeasure":0,"measureCount":8}]},
    {"id":"b","name":"B","bpm":120,"clips":[{"pattern":"p","startMeasure":0,"measureCount":8}]}],
    "patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{},{"beat":1},{"beat":2},{"beat":3}]}]}]}"#;

/// `json` in song mode.
fn song_session(json: &str) -> (Session, AudioSide) {
    let (mut s, audio) = session(json);
    s.show_mode(PlayMode::Song);
    (s, audio)
}

/// Where the song playing is, in measures.
fn measure(s: &Session) -> f64 {
    s.song().unwrap().measure_at_tick(s.playback.tick().expect("playing"))
}

/// The ticks `first..end` of the pattern shown play in a loop.
fn loop_pattern(s: &mut Session, first: u32, end: u32) {
    s.transport.pattern_loop = Some(LoopSpan { of: s.pattern().unwrap().id.clone(), first, end });
    s.transport.is_loop_on = true;
}

/// The steps of the notes of track `t` of pattern `p`, four to a beat.
fn steps(s: &Session, p: usize, t: usize) -> Vec<i32> {
    s.editor.library().patterns[p].tracks[t].notes.iter().map(|n| n.beat * 4 + n.step).collect()
}

fn call(s: &mut Session, tool: &str, args: &str) {
    s.mcp_call(tool, &json::parse(args).unwrap()).unwrap();
}

// ─── the song goes on ───────────────────────────────────────────────────────

#[test]
fn a_song_goes_on_after_the_window_was_busy_for_measures() {
    let (mut s, mut audio) = song_session(LIBRARY);
    s.toggle_play();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    // An export: the sound goes on with no update from the window.
    let (mut left, mut right) = (vec![0.0; 2 * LOOP_FRAMES], vec![0.0; 2 * LOOP_FRAMES]);
    audio.render(&mut left, &mut right);
    let mut seen = Vec::new();
    listen(&mut s, &mut audio, 4 * LOOP_FRAMES, |s, _| {
        let now = measure(s) as u32;
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    });
    let after = seen.iter().position(|&m| m == 3).expect("the song has moved on");
    assert_eq!(seen[after..], [3, 0, 1, 2], "measure after measure again: {seen:?}");
}

#[test]
fn a_song_whose_loop_is_cleared_goes_on_from_the_measure_it_plays() {
    let (mut s, mut audio) = song_session(TWO_SONGS);
    // Measures 3 and 4, for a while: in measure 4, a quarter in.
    s.set_song_loop(32, 64);
    s.set_song_cursor(2);
    s.toggle_play();
    run(&mut s, &mut audio, 7 * LOOP_FRAMES + BEAT_FRAMES);
    let before = measure(&s);
    assert!((3.2..3.3).contains(&before), "{before}");
    s.clear_loop(LoopTarget::Song);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    let after = measure(&s);
    assert!((before..before + 0.05).contains(&after), "from {before} to {after}");
    run(&mut s, &mut audio, LOOP_FRAMES);
    assert_eq!(measure(&s) as u32, 4, "then the measure after the loop");

    // A loop set behind it: at its start, on the same beat.
    s.set_song_loop(0, 32);
    let before = measure(&s);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    let after = measure(&s);
    assert!((after - (before - 4.0)).abs() < 0.05, "from {before} to {after}");
    run(&mut s, &mut audio, 2 * LOOP_FRAMES);
    assert_eq!(measure(&s) as u32, 0, "round the loop");

    // Moved round the measure it plays: it stays there.
    s.set_song_loop(0, 48);
    let before = measure(&s);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert!((measure(&s) - before).abs() < 0.05);
}

#[test]
fn a_song_duplicated_while_it_plays_goes_on_from_its_measure() {
    let (mut s, mut audio) = song_session(LIBRARY);
    s.toggle_play();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    while (measure(&s) as u32) < 2 {
        run(&mut s, &mut audio, CALLBACK_FRAMES);
    }
    s.duplicate_song();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert!(s.is_song_playing(), "the copy plays");
    assert_eq!(measure(&s) as u32, 2, "not from the measure play started at");
}

#[test]
fn a_song_undone_while_it_plays_stops_and_space_never_leaves_it_playing() {
    let (mut s, mut audio) = song_session(LIBRARY);
    s.toggle_play();
    run(&mut s, &mut audio, 1000);
    s.duplicate_song();
    run(&mut s, &mut audio, 1000);
    assert!(s.is_song_playing(), "the copy plays");
    s.undo();
    assert!(!s.is_playing());
    assert!(s.message.starts_with("undone") && s.message.ends_with("(it played: stopped)"), "{}", s.message);

    // No song left, and something plays: Space stops it.
    s.show_mode(PlayMode::Pattern);
    s.toggle_play();
    s.show_mode(PlayMode::Song);
    s.editor.remove_song(None);
    assert!(s.is_playing() && s.song().is_none());
    s.toggle_play();
    assert!(!s.is_playing());
}

#[test]
fn the_song_playing_stays_the_same_when_an_undo_puts_another_before_it() {
    let (mut s, mut audio) = song_session(TWO_SONGS);
    s.select_song(1);
    s.toggle_play();
    run(&mut s, &mut audio, 1000);
    call(&mut s, "removeSong", r#"{"song":"A"}"#);
    run(&mut s, &mut audio, 1000);
    assert!(s.is_playing());
    s.undo();
    run(&mut s, &mut audio, 1000);
    assert_eq!(super::mode(&s), ordrumbox_engine::Mode::Song(1), "still B");
    assert!(s.is_playing());
}

#[test]
fn the_loop_and_the_lanes_taken_back_leave_with_their_song() {
    let (mut s, mut audio) = song_session(TWO_SONGS);
    s.editor.add_automation_lane(None, "KICK", ordrumbox_core::AutomationTarget::Volume, None).unwrap();
    let base = s.song().unwrap().automations[0].clone();
    let stroke = ordrumbox_core::AutomationStroke::Fill(Some(0.5));
    s.editor.paint_automation(None, 0, &base, (0, 1000), stroke, "a").unwrap();
    s.set_song_loop(16, 32);
    s.toggle_play();
    run(&mut s, &mut audio, 1000);
    s.set_value(Id::TrackVolume(0), 0.8);
    assert!(!s.overridden_lanes().is_empty() && s.song_loop_region().is_some());

    // Song B takes the place of A in the library.
    s.remove_song();
    assert_eq!(s.song().unwrap().id, "b");
    assert!(s.overridden_lanes().is_empty() && s.song_loop_region().is_none(), "A's, not B's");

    // Another library with a song of the same id.
    s.set_song_loop(16, 32);
    s.put_library(Library::parse(&TWO_SONGS.replace("\"id\":\"a\"", "\"id\":\"b\"")).unwrap().0, "another library");
    assert_eq!(s.song().unwrap().id, "b");
    assert!(s.song_loop_region().is_none());
}

#[test]
fn a_cursor_past_the_song_s_end_plays_where_it_is_shown() {
    let (mut s, mut audio) = song_session(LIBRARY);
    s.set_song_cursor(6);
    let shown = s.song_cursor_measure();
    assert_eq!(shown, 3.0, "the last measure");
    s.toggle_play();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert_eq!(measure(&s) as u32, 3);
    s.set_song_cursor(6);
    s.select_song(0);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert_eq!(measure(&s) as u32, 3);
}

#[test]
fn a_new_song_stops_the_one_that_plays() {
    let (mut s, mut audio) = song_session(LIBRARY);
    s.toggle_play();
    run(&mut s, &mut audio, 1000);
    s.add_song("next");
    assert!(!s.is_playing());
    assert!(s.message.contains("the song that played stopped"), "{}", s.message);
}

#[test]
fn a_clip_cut_by_the_song_s_end_starts_over_on_the_next_round() {
    // A pattern of 2 measures, its one kick at its start, over a song of 3.
    let (mut s, mut audio) = song_session(
        r#"{"songs":[{"name":"s","bpm":120,"clips":[{"pattern":"p","startMeasure":0,"measureCount":3}]}],
            "patterns":[{"name":"p","beatCount":8,"tracks":[{"name":"KICK","loopLength":32,"notes":[{}]}]}]}"#,
    );
    s.toggle_play();
    let heard = listen(&mut s, &mut audio, 9 * LOOP_FRAMES, |_, _| {});
    let kicks: Vec<usize> = (0..9)
        .filter(|measure| heard[measure * LOOP_FRAMES..][..BEAT_FRAMES / 4].iter().any(|s| s.abs() > 1e-2))
        .collect();
    assert_eq!(kicks, [0, 2, 3, 5, 6, 8], "each round as the first");
}

// ─── the pattern goes on ────────────────────────────────────────────────────

#[test]
fn a_tempo_or_a_loop_changed_keeps_the_place_in_the_pattern() {
    let (mut s, mut audio) = session(KICKS);
    s.toggle_play();
    run(&mut s, &mut audio, 2 * BEAT_FRAMES + BEAT_FRAMES / 2);
    let place = |s: &Session| s.playback.pattern_playing().expect("playing").exact_tick() / f64::from(TICK);
    let before = place(&s);
    s.editor.set_bpm(60.0, ordrumbox_logic::UndoStep::Own);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    let after = place(&s);
    assert!((before..before + 0.1).contains(&after), "from beat {before} to {after}");

    // A loop round it, then none.
    loop_pattern(&mut s, 2 * TICK, 4 * TICK);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert!((after..after + 0.1).contains(&place(&s)), "from beat {after} to {}", place(&s));
    let before = place(&s);
    s.clear_loop(LoopTarget::Pattern);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert!((before..before + 0.1).contains(&place(&s)), "from beat {before} to {}", place(&s));
}

#[test]
fn a_loop_ahead_in_auto_mode_is_heard_as_shown_when_the_pass_is_built_again() {
    let (mut s, mut audio) = playing_in_auto_mode();
    let (loops, step_frames) = (8, BEAT_FRAMES / 4);
    let mut shown = Vec::new();
    let heard = listen(&mut s, &mut audio, loops * LOOP_FRAMES, |s, at| {
        if at / LOOP_FRAMES == shown.len() && at % LOOP_FRAMES >= LOOP_FRAMES / 2 {
            shown.push(steps(s, 0, 0));
            // The same ticks as with no loop: only the passes are built again.
            match shown.len() % 2 {
                0 => s.clear_loop(LoopTarget::Pattern),
                _ => loop_pattern(s, 0, 4 * TICK),
            }
        }
    });
    for (index, notes) in shown.iter().enumerate() {
        let sounds = |step: i32| {
            let at = index * LOOP_FRAMES + step as usize * step_frames;
            heard[at + 8..at + step_frames / 4].iter().any(|s| s.abs() > 1e-2)
        };
        let played: Vec<i32> = (0..16).filter(|&step| sounds(step)).collect();
        assert!(notes.iter().all(|step| played.contains(step)), "loop {index}: {notes:?} shown, {played:?} heard");
    }
    assert!(shown.windows(2).any(|w| w[0] != w[1]), "the lines change");
}

#[test]
fn a_fill_lights_on_the_last_beat_of_the_pattern_heard() {
    let (mut s, mut audio) = session(&KICKS.replace(
        r#""patterns":["#,
        r#""patterns":[{"name":"long","beatCount":8,"tracks":[{"name":"KICK","notes":[{}]}]},"#,
    ));
    s.show_pattern(1);
    s.toggle_play();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    s.run(Command::Perform(Trigger::Fill));
    // The long pattern shown waits for the end of the loop.
    s.show_pattern(0);
    run(&mut s, &mut audio, 3 * BEAT_FRAMES + BEAT_FRAMES / 4);
    assert_eq!(s.playback.playing_pattern(), Some(1));
    assert_eq!(s.trigger_light(Trigger::Fill), TriggerLight::Heard);
}

// ─── recording ──────────────────────────────────────────────────────────────

#[test]
fn a_note_recorded_in_a_loop_goes_on_the_step_heard() {
    let (mut s, mut audio) = session(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK"}]}]}"#);
    s.run(Command::Record);
    loop_pattern(&mut s, 2 * TICK, 4 * TICK);
    s.toggle_play();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    s.record_note(0);
    assert_eq!(steps(&s, 0, 0), [8], "the loop's start is beat 3: {}", s.message);
    run(&mut s, &mut audio, BEAT_FRAMES);
    s.record_note(0);
    assert_eq!(steps(&s, 0, 0), [8, 12]);
    // Just before the loop's end: its start again, where a note is.
    run(&mut s, &mut audio, BEAT_FRAMES - 3 * CALLBACK_FRAMES);
    s.record_note(0);
    assert!(s.message.contains("a note is there already"), "{}", s.message);
    assert_eq!(steps(&s, 0, 0), [8, 12]);
}

#[test]
fn a_note_recorded_from_the_play_cursor_goes_on_the_step_heard() {
    let (mut s, mut audio) = session(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK"}]}]}"#);
    s.run(Command::Record);
    s.transport.pattern_cursor = Some((s.pattern().unwrap().id.clone(), 3 * TICK));
    s.toggle_play();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    s.record_note(0);
    assert_eq!(steps(&s, 0, 0), [12], "{}", s.message);
}

#[test]
fn a_note_recorded_while_another_pattern_waits_goes_in_the_one_heard() {
    let (mut s, mut audio) = session(
        r#"{"patterns":[{"name":"a","bpm":120,"tracks":[{"name":"SNARE"},{"name":"KICK"}]},
            {"name":"b","bpm":120,"tracks":[{"name":"KICK"},{"name":"CHH"}]}]}"#,
    );
    s.set_midi_open(true);
    s.run(Command::Record);
    s.toggle_play();
    run(&mut s, &mut audio, BEAT_FRAMES);
    s.show_pattern(1);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    // The key of B's first track, a KICK: A's second one.
    s.record_note(0);
    // GM 38, a SNARE.
    s.midi_note(9, 38, 0.5);
    // B's second track is an instrument A has not.
    s.record_note(1);
    assert_eq!(s.message, "recording: \"a\" plays, it has no CHH");
    assert_eq!((steps(&s, 0, 0), steps(&s, 0, 1)), (vec![4], vec![4]));
    assert!(steps(&s, 1, 0).is_empty() && steps(&s, 1, 1).is_empty());
}

#[test]
fn a_song_played_in_pattern_mode_is_told_and_its_moves_are_greyed_out_in_place() {
    /// The rect of every button of a move, and whether it is greyed out.
    fn moves(s: &Session) -> Vec<(crate::rect::Rect, bool)> {
        let is_move = |id| matches!(id, Id::Command(Command::Perform(_)) | Id::Stutter(_));
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        let moves = items.into_iter().filter(|item| item.id.is_some_and(is_move));
        moves.map(|item| (item.rect, matches!(item.kind, Kind::Disabled { .. }))).collect()
    }
    let (mut s, mut audio) = session(TWO_SONGS);
    let stopped = moves(&s);
    assert!(!stopped.is_empty() && stopped.iter().all(|&(_, is_greyed)| !is_greyed));

    // Shift+Space plays the song without leaving the pattern mode.
    s.toggle_play_song();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert!(!s.is_song_mode());
    assert_eq!(s.play_mode_heard(), Some(PlayMode::Song), "the badge says what is heard");
    let greyed = moves(&s);
    assert!(greyed.iter().all(|&(_, is_greyed)| is_greyed));
    let rects = |moves: &[(crate::rect::Rect, bool)]| moves.iter().map(|&(rect, _)| rect).collect::<Vec<_>>();
    assert_eq!(rects(&stopped), rects(&greyed), "greyed out where they are");

    s.run(Command::Perform(Trigger::Fill));
    assert!(s.message().contains("Space stops it"), "{}", s.message());
    assert_eq!(s.trigger_light(Trigger::Fill), TriggerLight::Off, "refused, not armed for ever");
    s.toggle_play_song();
    assert_eq!(moves(&s), stopped);
}
