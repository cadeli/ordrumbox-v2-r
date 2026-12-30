//! Pause, rewind, loop, metronome, recording, MIDI input and preferences.

use super::super::Session;
use super::{CALLBACK_FRAMES, LIBRARY, position, run, session};
use crate::command::Command;
use crate::panel::Step;
use crate::play_mode::PlayMode;
use crate::ui::Ui;
use std::time::{Duration, Instant};

// ─── pause, rewind, loop, metronome, recording ─────────────────────────────

/// Frames of a song measure at 120 BPM.
const MEASURE_FRAMES: usize = 16_000;

#[test]
fn a_song_pauses_where_it_is_and_home_goes_back() {
    let (mut s, mut audio) = session(LIBRARY);
    s.show_mode(PlayMode::Song);
    s.toggle_play();
    run(&mut s, &mut audio, MEASURE_FRAMES * 5 / 2);
    s.toggle_play();
    assert!(!s.is_playing());
    assert_eq!(s.transport.song_cursor, 2, "paused in measure 3");
    assert!(s.message.starts_with("paused at measure 3"), "{}", s.message);
    // Space goes on from there.
    s.toggle_play();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert_eq!(position(&s).map(|p| p.pass), Some(2));
    // Home goes back to the first measure, and plays on from it.
    s.rewind();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert_eq!(position(&s).map(|p| p.pass), Some(0));
    assert!(s.is_playing());
    // Stopped, it only moves the cursor.
    s.toggle_play();
    s.transport.song_cursor = 3;
    s.rewind();
    assert!(!s.is_playing());
    assert_eq!(s.transport.song_cursor, 0);
}

#[test]
fn a_pattern_plays_again_from_its_first_beat_on_home() {
    let (mut s, mut audio) = session(LIBRARY);
    s.toggle_play();
    run(&mut s, &mut audio, 6000);
    assert!(position(&s).is_some_and(|p| p.frame > 4000));
    s.rewind();
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert!(position(&s).is_some_and(|p| p.frame <= CALLBACK_FRAMES as u64 + 8), "{:?}", position(&s));
    assert!(s.is_playing());
}

#[test]
fn a_loop_keeps_the_song_in_its_measures_and_playing_on() {
    let (mut s, mut audio) = session(LIBRARY);
    s.show_mode(PlayMode::Song);
    s.set_song_cursor(1);
    s.loop_to(2);
    assert_eq!(s.song_loop_region(), Some((16, 48)));
    assert!(s.message.starts_with("loop: 2 to 4"), "{}", s.message);
    s.toggle_play();
    let mut heard = 0.0;
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..(MEASURE_FRAMES * 7 / 1000) {
        heard += run(&mut s, &mut audio, 1000);
        let tick = s.playback.tick().expect("playing");
        let measure = s.song().unwrap().measure_at_tick(tick).floor();
        seen.insert(measure as u32);
    }
    assert!(s.is_playing());
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [1, 2], "only the looped measures play, again and again");
    assert!(heard > 0.0);
    // Cleared, the song goes on to its end.
    s.clear_loop(s.mode_loop());
    assert_eq!(s.song_loop_region(), None);
    s.clear_loop(s.mode_loop());
    assert!(s.message.starts_with("no loop"));
    // A loop of one song does not apply to another.
    s.loop_to(0);
    s.editor.add_song("other").unwrap();
    s.select_song(1);
    assert_eq!(s.song_loop_region(), None);
}

#[test]
fn a_loop_between_measures_plays_only_its_steps() {
    let (mut s, mut audio) = session(LIBRARY);
    s.show_mode(PlayMode::Song);
    // From the fifth step of measure 1 to the ninth of measure 2.
    s.set_song_loop(4, 24);
    s.toggle_play();
    let step_ticks = u64::from(ordrumbox_core::automation::STEP_TICKS);
    let mut steps = Vec::new();
    for _ in 0..(MEASURE_FRAMES * 4 / 1000) {
        run(&mut s, &mut audio, 1000);
        steps.push(s.playback.tick().expect("playing") / step_ticks);
    }
    // Play starts at the song's start: the loop is what follows its end.
    let end = steps.iter().position(|&step| step == 23).expect("the loop's last step");
    let looped: std::collections::BTreeSet<u64> = steps[end..].iter().copied().collect();
    assert_eq!(looped, (4..24).collect(), "round the loop: {steps:?}");
}

#[test]
fn the_metronome_clicks_an_empty_pattern_and_stops_when_off() {
    let (mut s, mut audio) = session(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#);
    s.toggle_play();
    assert_eq!(run(&mut s, &mut audio, 8000), 0.0, "an empty pattern is silent");
    s.run(Command::Metronome);
    assert!(s.transport.is_metronome_on && s.message == "metronome on");
    // The pass playing is rebuilt with the clicks, the next ones follow.
    assert!(run(&mut s, &mut audio, 16_000) > 0.0, "clicks");
    s.run(Command::Metronome);
    run(&mut s, &mut audio, 16_000);
    assert_eq!(run(&mut s, &mut audio, 8000), 0.0, "off again");
}

#[test]
fn panic_cuts_the_sound_and_the_pass_plays_on() {
    let (mut s, mut audio) =
        session(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK","notes":[{}]}]}]}"#);
    s.toggle_play();
    assert!(run(&mut s, &mut audio, 128) > 0.0, "the note sounds");
    let before = position(&s).expect("playing");
    s.panic();
    assert_eq!(s.message, "panic: every sound cut");
    assert!(s.is_playing(), "the transport is untouched");
    run(&mut s, &mut audio, 256);
    assert_eq!(run(&mut s, &mut audio, 2048), 0.0, "silent within a few milliseconds");
    assert!(position(&s).expect("still playing").frame > before.frame, "the pass plays on");
}

#[test]
fn recording_puts_a_note_on_the_step_the_pattern_plays() {
    let (mut s, mut audio) = session(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK"}]}]}"#);
    // Not playing: told, nothing recorded.
    s.run(Command::Record);
    assert!(s.is_recording());
    s.record_note(0);
    assert!(s.message.contains("Space plays"), "{}", s.message);
    assert!(s.pattern().unwrap().tracks[0].notes.is_empty());
    s.toggle_play();
    // 4 beats of 4 steps at 120 BPM: a step is 2000 frames; step 4 (beat 1) is at 8000.
    run(&mut s, &mut audio, 8000);
    s.record_note(0);
    let notes: Vec<_> = s.pattern().unwrap().tracks[0].notes.iter().map(|n| (n.beat, n.step)).collect();
    assert_eq!(notes.len(), 1, "{}", s.message);
    assert!(s.message.starts_with("recorded KICK at"), "{}", s.message);
    // The same step again: told, not doubled.
    let before = s.pattern().unwrap().tracks[0].notes.len();
    s.record_note(0);
    assert_eq!(s.pattern().unwrap().tracks[0].notes.len(), before);
    assert!(s.message.contains("a note is there already"), "{}", s.message);
    // Off: nothing recorded.
    s.run(Command::Record);
    run(&mut s, &mut audio, 6000);
    let count = s.pattern().unwrap().tracks[0].notes.len();
    s.record_note(0);
    assert_eq!(s.pattern().unwrap().tracks[0].notes.len(), count);
}

#[test]
fn recording_off_the_grid_keeps_how_late_the_note_was_played() {
    let (mut s, mut audio) = session(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK"}]}]}"#);
    s.run(Command::Record);
    s.toggle_play();
    // On the grid, the default: a note played between two steps goes on the nearest, unshifted.
    run(&mut s, &mut audio, 8500);
    s.record_note(0);
    let shifts = |s: &Session| s.pattern().unwrap().tracks[0].notes.iter().map(|n| n.shift_steps).collect::<Vec<_>>();
    assert_eq!(shifts(&s), [0.0], "{}", s.message);
    // Off the grid: the next one keeps its place between the steps.
    s.run(Command::RecordTiming);
    run(&mut s, &mut audio, 4000);
    s.record_note(0);
    let recorded = shifts(&s);
    assert_eq!(recorded.len(), 2, "{}", s.message);
    assert!(recorded[1] != 0.0 && recorded[1].abs() <= 0.5, "{recorded:?}");
    assert_eq!(recorded[1], (recorded[1] * 100.0).round() / 100.0, "two decimals, as it is saved");
}

#[test]
fn f11_asks_for_full_screen_and_ctrl_w_quits() {
    use crate::ui::Ui;
    use crate::ui_input::{Key, KeyEvent, Modifiers};
    let (s, _) = session(LIBRARY);
    let mut ui = Ui::new(s);
    let press = |ui: &mut Ui, modifiers: Modifiers, key: Key| {
        ui.set_modifiers(modifiers);
        let event = KeyEvent { key, pressed: true, repeat: false, text: None, unmodified: None };
        assert!(ui.key(&event), "{key:?}");
        ui.set_modifiers(Modifiers::default());
    };
    press(&mut ui, Modifiers::default(), Key::F(11));
    assert_eq!(ui.session.take_fullscreen_request(), Some(true));
    assert_eq!(ui.session.take_fullscreen_request(), None, "asked once");
    press(&mut ui, Modifiers::default(), Key::F(11));
    assert_eq!(ui.session.take_fullscreen_request(), Some(false));
    assert!(!ui.session.quit_requested());
    press(&mut ui, Modifiers::CONTROL, Key::Letter('W'));
    assert!(ui.session.quit_requested());
}

// ─── MIDI input, preferences ────────────────────────────────────────────────

#[test]
fn a_midi_note_is_recorded_on_the_track_that_key_plays_at_its_velocity() {
    let (mut s, mut audio) =
        session(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK"},{"name":"SNARE"}]}]}"#);
    s.set_midi_open(true);
    // Not recording: heard, never written.
    s.midi_note(9, 36, 0.5);
    assert!(s.pattern().unwrap().tracks[0].notes.is_empty());
    s.run(Command::Record);
    s.toggle_play();
    run(&mut s, &mut audio, 8000);
    // GM 36 is the kick, 38 the snare.
    s.midi_note(9, 36, 0.5);
    let kick = &s.pattern().unwrap().tracks[0].notes;
    assert_eq!(kick.len(), 1, "{}", s.message);
    assert!((kick[0].velocity - 0.5).abs() < 1e-9);
    s.midi_note(9, 38, 1.0);
    assert_eq!(s.pattern().unwrap().tracks[1].notes.len(), 1);
    // A key no track plays is said.
    s.midi_note(9, 100, 1.0);
    assert!(s.message.contains("no track plays MIDI key 100"), "{}", s.message);
    s.undo();
    assert!(s.pattern().unwrap().tracks[1].notes.is_empty(), "one undo step a note");
}

#[test]
fn the_preferences_keep_what_ok_applies_and_esc_leaves() {
    use crate::overlay_key::OverlayKey;
    let (mut s, _audio) = session(LIBRARY);
    s.run(Command::Preferences);
    assert!(s.overlay_open());
    // With no sound device or MIDI port offered: colour scheme, text size, toasts.
    let scheme = s.chrome.color_scheme;
    s.overlay_key(OverlayKey::Side(Step::Previous));
    let shown = s.chrome.color_scheme;
    assert_ne!(shown, scheme, "the scheme chosen is shown at once");
    s.overlay_key(OverlayKey::Move(2));
    s.overlay_key(OverlayKey::Letter(' '));
    assert!(!s.flash.is_hidden, "a draft: nothing else changes before OK");
    // A click beside it loses nothing.
    s.overlay_click(800, 600, crate::scale::Scale::ONE, 1, 1);
    assert!(s.overlay_open(), "{}", s.message);
    s.overlay_key(OverlayKey::Escape);
    assert!(!s.overlay_open() && !s.flash.is_hidden, "Esc leaves everything");
    assert_eq!(s.chrome.color_scheme, scheme);

    s.run(Command::Preferences);
    s.overlay_key(OverlayKey::Side(Step::Previous));
    s.overlay_key(OverlayKey::Move(2));
    s.overlay_key(OverlayKey::Letter(' '));
    // Enter is OK, wherever the focus is.
    s.overlay_key(OverlayKey::Enter);
    assert!(!s.overlay_open());
    assert!(s.flash.is_hidden);
    assert_eq!(s.chrome.color_scheme, shown);
    assert_eq!(s.message, "preferences kept");

    // Nothing changed: a click beside it leaves it.
    s.run(Command::Preferences);
    s.overlay_click(800, 600, crate::scale::Scale::ONE, 1, 1);
    assert!(!s.overlay_open());
}

#[test]
fn the_preferences_list_the_devices_and_ports_the_program_offers() {
    use crate::overlay_key::OverlayKey;
    let (mut s, _audio) = session(LIBRARY);
    s.offer_devices(|| Ok(vec!["Speakers".into()]));
    s.offer_midi_inputs(|| Ok(vec!["Pad".into(), "Keys".into()]));
    s.run(Command::Preferences);
    let items = |s: &Session| s.form_modal().unwrap().items((800, 600), crate::scale::Scale::ONE).1;
    let texts: Vec<String> = items(&s)
        .into_iter()
        .filter_map(|item| match item.kind {
            crate::panel::Kind::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts[1..3], ["Audio output", "MIDI input"], "{texts:?}");
    // The modal keeps its layout whichever value is shown.
    let rects = |s: &Session| items(s).iter().map(|item| item.rect).collect::<Vec<_>>();
    let before = rects(&s);
    s.overlay_key(OverlayKey::Move(1));
    for _ in 0..4 {
        s.overlay_key(OverlayKey::Side(Step::Next));
        assert_eq!(rects(&s), before, "no layout shift");
    }
    // Space opens the list of what is offered, whole; a line picked is the one shown.
    s.overlay_key(OverlayKey::Letter(' '));
    let list = s.chrome.widgets.dropdown().unwrap();
    assert_eq!(list.labels(), ["First available", "None", "Pad", "Keys"]);
    assert_eq!(list.at(), 3, "where the arrows went");
    s.pick(2);
    assert!(s.chrome.widgets.dropdown().is_none() && s.overlay_open());
    s.overlay_key(OverlayKey::Letter(' '));
    assert_eq!(s.chrome.widgets.dropdown().unwrap().at(), 2);
}

#[test]
fn a_midi_note_on_the_pattern_channel_leaves_the_pattern_playing_for_the_chosen_one_at_once() {
    let (mut s, mut audio) = session(
        r#"{"patterns":[{"name":"a","bpm":120,"tracks":[{"name":"KICK","notes":[{}]}]},
            {"name":"b","bpm":120,"beatCount":2,"tracks":[{"name":"KICK","notes":[{}]}]}]}"#,
    );
    s.toggle_play();
    run(&mut s, &mut audio, 3000);
    super::assert_pass_frames(&s, 4.0, 120.0);
    assert!(s.select_pattern_now(1));
    run(&mut s, &mut audio, CALLBACK_FRAMES * 2);
    assert!(s.is_playing());
    assert_eq!(s.pattern_index, 1);
    super::assert_pass_frames(&s, 2.0, 120.0);
    assert!(!s.select_pattern_now(9), "no such pattern");
    assert!(s.message.contains("no pattern 10"), "{}", s.message);
    assert_eq!(s.pattern_index, 1);
}

#[test]
fn quantize_takes_the_shift_off_the_notes_of_the_zone_or_track_and_undo_puts_it_back() {
    use crate::overlay_key::OverlayKey;
    let (mut s, _audio) = session(
        r#"{"patterns":[{"name":"p","bpm":120,"tracks":[
            {"name":"KICK","notes":[{"step":1,"shiftSteps":0.3},{"beat":1,"shiftSteps":-0.4}]},
            {"name":"SNARE","notes":[{"step":2,"shiftSteps":0.2}]}]}]}"#,
    );
    let shifts = |s: &Session, t: usize| -> Vec<f64> {
        s.pattern().unwrap().tracks[t].notes.iter().map(|n| n.shift_steps).collect()
    };
    // No cursor, no zone: the pattern. Half the way first: Strength is the second line.
    s.run(Command::Quantize);
    s.overlay_key(OverlayKey::Move(1));
    s.overlay_key(OverlayKey::Side(Step::Previous));
    // Past Cancel, to Quantize.
    s.overlay_key(OverlayKey::Move(2));
    s.overlay_key(OverlayKey::Enter);
    assert!(!s.overlay_open());
    assert!(s.message.contains("at 75 %"), "{}", s.message);
    assert_eq!(shifts(&s, 1), [0.05]);
    // Then all the way, on the cursor's track only.
    s.selection.put_cursor(ordrumbox_logic::block::StepAt::FIRST);
    s.run(Command::Quantize);
    s.overlay_key(OverlayKey::Move(3));
    s.overlay_key(OverlayKey::Enter);
    assert_eq!(shifts(&s, 0), [0.0, 0.0]);
    assert_eq!(shifts(&s, 1), [0.05], "the other track is left");
    s.undo();
    assert_eq!(shifts(&s, 0), [0.07, -0.1]);
}

#[test]
fn humanize_moves_the_cursor_track_within_its_ranges_and_undo_puts_it_back() {
    use crate::overlay_key::OverlayKey;
    let (mut s, _audio) = session(
        r#"{"patterns":[{"name":"p","bpm":120,"tracks":[
            {"name":"KICK","notes":[{"velocity":0.8},{"beat":1,"velocity":0.5},{"beat":2,"velocity":1}]},
            {"name":"SNARE","notes":[{"step":2,"velocity":0.6}]}]}]}"#,
    );
    let notes = |s: &Session, t: usize| s.pattern().unwrap().tracks[t].notes.clone();
    let (kick, snare) = (notes(&s, 0), notes(&s, 1));
    s.selection.put_cursor(ordrumbox_logic::block::StepAt::FIRST);
    // The defaults, ±10 % and ±10 %: straight to the button, past Cancel.
    s.run(Command::Humanize);
    s.overlay_key(OverlayKey::Move(3));
    s.overlay_key(OverlayKey::Enter);
    assert!(!s.overlay_open());
    assert!(s.message.contains("Humanized") && s.message.contains("track 1 KICK"), "{}", s.message);
    for (after, before) in notes(&s, 0).iter().zip(&kick) {
        assert_eq!((after.beat, after.step), (before.beat, before.step));
        assert!(after.shift_steps.abs() <= 0.1, "{}", after.shift_steps);
        assert!((after.velocity - before.velocity).abs() <= before.velocity * 0.1 + 0.005);
    }
    assert_ne!(notes(&s, 0), kick);
    assert_eq!(notes(&s, 1), snare, "the other track is left");
    s.undo();
    assert_eq!(notes(&s, 0), kick);
}

#[test]
fn a_list_that_fails_is_said_and_the_preferences_still_open() {
    let (mut s, _audio) = session(LIBRARY);
    s.offer_devices(|| Err("audio devices: host gone".into()));
    s.offer_midi_inputs(|| Ok(vec!["Pad".into()]));
    s.run(Command::Preferences);
    assert!(s.overlay_open());
    assert_eq!(s.message, "preferences: audio devices: host gone");
}

#[test]
fn the_cursor_reaches_the_last_measure_of_a_song_that_ends_inside_it() {
    let (mut s, _audio) = session(
        r#"{"songs":[{"name":"s","clips":[{"pattern":"p","startMeasure":0,"measureCount":2.5}]}],
            "patterns":[{"name":"p","tracks":[]}]}"#,
    );
    s.show_mode(PlayMode::Song);
    s.move_song_cursor(2);
    assert_eq!((s.transport.song_cursor, s.song_cursor_measure(), s.playhead_measure()), (2, 2.0, 2));
    assert_eq!(s.message, "cursor at measure 3");
    s.move_song_cursor(1);
    assert_eq!(s.transport.song_cursor, 2, "the last measure, the one the song ends in");
    s.move_song_cursor(-1);
    assert_eq!(s.transport.song_cursor, 1);
}

#[test]
fn a_song_playing_draws_one_frame_per_refresh_of_the_display() {
    let (mut s, _audio) = session(LIBRARY);
    s.show_mode(PlayMode::Song);
    s.toggle_play();
    let mut ui = Ui::new(s);
    ui.set_refresh_rate(Some(60_000));
    let frame = Duration::from_secs_f64(1.0 / 60.0);

    // The first frame at once, the next one a refresh later, not sooner.
    let start = Instant::now();
    assert!(ui.idle().redraw);
    let idle = ui.idle();
    assert!(!idle.redraw, "no frame drawn again at once");
    let planned = idle.wake_at.expect("woken for the next frame");
    assert!(planned >= start + frame && planned <= Instant::now() + frame, "{planned:?}");
    assert_eq!(ui.idle().wake_at, Some(planned), "the same frame waited for");
}
