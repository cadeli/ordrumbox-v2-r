use super::*;
use crate::UndoStep;
use crate::generate::MelodicKind;
use ordrumbox_core::drum_taxonomy::{HAT_CHOKE_GROUP, pan_from_track_name};
use ordrumbox_core::groove::PICKED_GROOVE_AMOUNT;
use ordrumbox_core::note::ACCENTED_VELOCITY;
use ordrumbox_core::track::MAX_TRACKS;
use ordrumbox_core::{FilterType, Groove, Note, ReverbType, Scales, Styles};

fn editor() -> Editor {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"rock","bpm":100,"tracks":[
            {"name":"KICK","notes":[{"beat":0},{"beat":2}]},
            {"name":"SNARE","stepsPerBeat":8,"loopAtStep":32,"notes":[{"beat":1,"step":7}]}]}]}"#,
    )
    .unwrap();
    let mut editor = Editor::new(library);
    editor.set_clock(Some(0.0));
    editor
}

fn pattern(editor: &Editor) -> &Pattern {
    &editor.library().patterns[0]
}

fn styles() -> Styles {
    let text = ordrumbox_test_support::asset_text("styles.json");
    Styles::from_json(&ordrumbox_core::json::parse(&text).unwrap()).0
}

#[test]
fn an_accent_toggles_on_the_notes_of_a_step_in_one_undo_step() {
    let mut e = editor();
    let velocity = |e: &Editor| e.library().patterns[0].tracks[0].notes[0].velocity;
    assert_eq!(e.toggle_accent(0, 0, 0, 0), Some(true));
    assert_eq!(velocity(&e), ACCENTED_VELOCITY);
    assert_eq!(e.toggle_accent(0, 0, 0, 0), Some(false));
    assert_eq!(velocity(&e), Note::default().velocity);
    assert_eq!(e.toggle_accent(0, 0, 1, 0), None, "no note on that step");
    assert_eq!(e.toggle_accent(0, 0, 0, 0), Some(true));
    assert_eq!(e.undo().as_deref(), Some("Accent on KICK"));
    assert_eq!(velocity(&e), Note::default().velocity);
}

#[test]
fn a_track_added_or_renamed_as_a_bass_is_mono() {
    let mut e = editor();
    let t = e.add_track(0, "BASS", 4).unwrap();
    assert!(pattern(&e).tracks[t].mono);
    assert!(!pattern(&e).tracks[1].mono);
    assert_eq!(e.change_track_name(0, 1, "SUB BASS"), Ok(true));
    assert!(pattern(&e).tracks[1].mono);
    assert_eq!(e.change_track_name(0, 1, "SNARE"), Ok(true));
    assert!(pattern(&e).tracks[1].mono, "renaming away from a bass keeps mono");
    e.undo();
    e.undo();
    assert!(!pattern(&e).tracks[1].mono);
}

#[test]
fn a_track_added_or_renamed_as_a_hat_joins_the_hats_choke_group() {
    let mut e = editor();
    let t = e.add_track(0, "OHH", 4).unwrap();
    assert_eq!(pattern(&e).tracks[t].choke_group, Some(HAT_CHOKE_GROUP));
    assert_eq!(pattern(&e).tracks[1].choke_group, None);
    assert_eq!(e.change_track_name(0, 1, "CHH"), Ok(true));
    assert_eq!(pattern(&e).tracks[1].choke_group, Some(HAT_CHOKE_GROUP));
    assert!(e.update_track(0, 0, &[("chokeGroup", Value::Number(3.0))], None, UndoStep::Own));
    assert_eq!(e.change_track_name(0, 0, "PEDAL HAT"), Ok(true));
    assert_eq!(pattern(&e).tracks[0].choke_group, Some(3), "a track in a group keeps it");
    assert!(e.update_track(0, 0, &[("chokeGroup", Value::Number(12.0))], None, UndoStep::Own));
    assert_eq!(pattern(&e).tracks[0].choke_group, Some(8), "an edit stays within the groups");
    assert!(e.update_track(0, 0, &[("chokeGroup", Value::Null)], None, UndoStep::Own));
    assert_eq!(pattern(&e).tracks[0].choke_group, None);
}

#[test]
fn deleting_a_note_removes_that_one_among_twins() {
    let mut e = editor();
    let first = e.add_note(0, 0, 1, 0, 0.0).unwrap();
    let second = e.add_note(0, 0, 1, 0, 0.0).unwrap();
    assert!(e.update_note(0, 0, first, &[("velocity", Value::Number(0.25))], None, UndoStep::Own));
    assert!(e.delete_note(0, 0, first));
    let notes = &pattern(&e).tracks[0].notes;
    assert_eq!(notes.len(), 3);
    // The notes stay sorted by place: `first`, before `second`, gone, `second` is one lower.
    assert_eq!(notes[second - 1].velocity, Note::default().velocity, "the other twin stays");
    assert!(notes.iter().all(|n| n.velocity != 0.25), "the note asked for went");
}

#[test]
fn compacting_a_pattern_is_one_undo_step() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"loop","tracks":[
            {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]},
            {"name":"CHH","notes":[{"beat":0},{"beat":2}]}]}]}"#,
    )
    .unwrap();
    let mut e = Editor::new(library);
    let before = pattern(&e).clone();
    assert_eq!(e.compact_pattern(0), 2);
    assert_eq!(e.history().undo_len(), 1);
    assert_eq!(e.undo().as_deref(), Some("Compact the tracks of \"loop\""));
    assert_eq!(*pattern(&e), before);
}

#[test]
fn add_and_delete_notes_undo_redo() {
    let mut e = editor();
    let original = pattern(&e).clone();
    assert_eq!(e.add_note(0, 0, 1, 2, 0.0), Some(2));
    assert_eq!(e.history().next_undo(), Some("Add note on KICK in \"rock\""));
    assert!(e.delete_note(0, 0, 0));
    assert!(!e.delete_note(0, 0, 5));
    assert_eq!(pattern(&e).tracks[0].notes.len(), 2);
    assert_eq!(e.history().undo_len(), 2);
    e.undo();
    e.undo();
    assert_eq!(*pattern(&e), original);
    e.redo();
    assert_eq!(pattern(&e).tracks[0].notes.len(), 3);
    assert_eq!(e.revision(), 5);
}

#[test]
fn update_track_clamps_and_filters() {
    let mut e = editor();
    let updates = [
        ("velocity", Value::Number(-3.0)),
        ("scaleName", Value::from("major")),
        ("mute", Value::from("yes")),
        ("filterCutoff", Value::Number(50_000.0)),
    ];
    assert!(e.update_track(0, 0, &updates, None, UndoStep::Own));
    let track = &pattern(&e).tracks[0];
    assert_eq!(
        (track.volume, track.filter_cutoff, track.mute, track.scale_name.as_deref()),
        (0.0, 20_000.0, false, None)
    );
    assert_eq!(e.history().next_undo(), Some("Update KICK"));
    // No change, no step.
    assert!(!e.update_track(0, 0, &[("velocity", Value::Number(0.0))], None, UndoStep::Own));
    assert_eq!(e.history().undo_len(), 1);
    assert!(e.toggle_track(0, 1, "mute"));
    assert!(pattern(&e).tracks[1].mute);
}

#[test]
fn the_pattern_groove_is_set_in_one_step_and_a_track_amount_makes_it_its_own() {
    let mut e = editor();
    let swing = Groove::preset("Swing 16th").unwrap();
    assert!(e.set_pattern_groove(0, swing.clone()));
    assert_eq!((&pattern(&e).groove, pattern(&e).groove_amount), (&swing, PICKED_GROOVE_AMOUNT), "heard at once");
    assert!(!e.set_pattern_groove(0, swing.clone()), "no change, no step");
    for (i, amount) in [0.1, 0.2, 7.0].into_iter().enumerate() {
        e.set_clock(Some(i as f64 * 100.0));
        assert!(e.set_pattern_groove_amount(0, amount));
    }
    assert_eq!(pattern(&e).groove_amount, 1.0, "kept within its range");
    assert_eq!(e.history().undo_len(), 2, "the drag is one step");
    assert!(!e.set_pattern_groove_amount(0, f64::NAN));
    let kick = &pattern(&e).tracks[0];
    assert_eq!(pattern(&e).groove_of(kick), (&swing, 1.0), "a track plays the pattern's groove");

    // The amount moved on a track that plays the pattern's groove: that groove becomes its own.
    e.update_track(0, 0, &[("grooveAmount", Value::Number(0.3))], None, UndoStep::Own);
    let kick = &pattern(&e).tracks[0];
    assert_eq!((kick.groove.as_ref(), kick.groove_amount), (Some(&swing), 0.3));
    assert!(e.set_pattern_groove(0, Groove::default()));
    assert_eq!(pattern(&e).groove_of(&pattern(&e).tracks[0]), (&swing, 0.3), "its own stays");
    assert_eq!(pattern(&e).groove_of(&pattern(&e).tracks[1]), (&Groove::default(), 1.0));
}

#[test]
fn an_equalizer_setting_switches_it_on_unless_the_edit_says_off() {
    let mut e = editor();
    e.update_track(0, 0, &[("eqOn", Value::Bool(false))], None, UndoStep::Own);
    e.update_track(0, 0, &[("eqMidDb", Value::Number(30.0)), ("eqOn", Value::Bool(false))], None, UndoStep::Own);
    assert_eq!((pattern(&e).tracks[0].eq_mid_db, pattern(&e).tracks[0].eq_on), (12.0, false));
    e.update_track(0, 0, &[("volume", Value::Number(0.5))], None, UndoStep::Own);
    assert!(!pattern(&e).tracks[0].eq_on, "another setting leaves it off");
    e.update_track(0, 0, &[("eqMidHz", Value::Number(400.0))], None, UndoStep::Own);
    assert!(pattern(&e).tracks[0].eq_on);
}

#[test]
fn an_effect_s_type_puts_it_on_unless_the_edit_gives_its_amount() {
    let mut e = editor();
    let mut set = |updates: &[(&str, Value)]| {
        e.update_track(0, 0, updates, None, UndoStep::Own);
        pattern(&e).tracks[0].clone()
    };
    assert_eq!(set(&[("delayType", "slap".into())]).delay_mix, FX_ON_AMOUNT);
    assert_eq!(set(&[("delayMix", 0.2.into())]).delay_mix, 0.2);
    assert_eq!(set(&[("delayType", "tape".into())]).delay_mix, 0.2, "the amount it has stays");
    let off = set(&[("reverbType", "hall".into()), ("reverbAmount", 0.0.into())]);
    assert_eq!((off.reverb_type, off.reverb_mix), (ReverbType::Hall, 0.0), "off, as asked");
    assert_eq!(set(&[("reverbType", "none".into())]).reverb_mix, 0.0);
    assert_eq!(set(&[("saturationType", "loud".into())]).saturation_drive, 0.0, "no such type");
    assert_eq!(set(&[("saturationType", "tube".into())]).saturation_drive, FX_ON_AMOUNT);
    assert_eq!(set(&[("filterType", "lowpass".into())]).filter_cutoff, 1_000.0, "20 Hz would be silence");
    set(&[("filterType", "allpass".into()), ("filterCutoff", 20.0.into())]);
    let given = set(&[("filterType", "highpass".into()), ("filterCutoff", 60.0.into())]);
    assert_eq!((given.filter_type, given.filter_cutoff), (FilterType::Highpass, 60.0));
}

#[test]
fn a_groove_picked_gets_an_amount_unless_the_edit_gives_one() {
    let mut e = editor();
    let swing = Groove::preset("Swing 16th").unwrap().to_json();
    let mut set = |updates: &[(&str, Value)]| {
        e.update_track(0, 0, updates, None, UndoStep::Own);
        pattern(&e).tracks[0].groove_amount
    };
    assert_eq!(set(&[("groove", Groove::default().to_json())]), 0.0, "straight time needs none");
    assert_eq!(set(&[("groove", swing.clone()), ("grooveAmount", 0.0.into())]), 0.0, "none, as asked");
    assert_eq!(set(&[("groove", swing.clone())]), PICKED_GROOVE_AMOUNT);
    assert_eq!(set(&[("grooveAmount", 0.2.into())]), 0.2);
    assert_eq!(set(&[("groove", swing)]), 0.2, "the amount it has stays");
}

#[test]
fn coalesced_drag_is_one_step() {
    let mut e = editor();
    for (i, v) in [0.2, 0.3, 0.4].iter().enumerate() {
        e.set_clock(Some(i as f64 * 100.0));
        e.update_track(0, 0, &[("velocity", Value::Number(*v))], Some("Volume on KICK"), UndoStep::Joined);
    }
    assert_eq!(e.history().undo_len(), 1);
    e.undo();
    assert_eq!(pattern(&e).tracks[0].volume, 1.0);
}

#[test]
fn a_painted_lane_is_one_step() {
    let mut e = editor();
    assert!(e.set_note_values(0, 0, "velocity", &[(0, Value::Number(0.5))], "Edit velocity", UndoStep::Joined));
    e.set_clock(Some(100.0));
    assert!(e.set_note_values(
        0,
        0,
        "velocity",
        &[(0, Value::Number(0.4)), (1, Value::Number(0.3)), (9, Value::Number(1.0))],
        "Edit velocity",
        UndoStep::Joined
    ));
    assert!(e.set_note_values(0, 0, "retriggerCount", &[(1, Value::Number(3.0))], "Edit retrigger", UndoStep::Own));
    let notes = &pattern(&e).tracks[0].notes;
    assert_eq!((notes[0].velocity, notes[1].velocity, notes[1].retrigger_count), (0.4, 0.3, 3));
    // The same values: no change, no step.
    assert!(!e.set_note_values(0, 0, "velocity", &[(0, Value::Number(0.4))], "Edit velocity", UndoStep::Joined));
    assert_eq!(e.history().undo_len(), 2);
    e.undo();
    e.undo();
    assert_eq!(pattern(&e).tracks[0].notes[1].velocity, 0.8);
}

#[test]
fn steps_per_beat_keeps_positions_by_percent() {
    let mut e = editor();
    // SNARE: beat 1 step 7 of 8 (88 %), loop at 32 > 4 beats × 3.
    assert!(e.set_steps_per_beat(0, 1, 3.0, UndoStep::Own));
    let track = &pattern(&e).tracks[1];
    assert_eq!((track.notes[0].step, track.loop_steps), (2, Some(12)));
    assert!(e.set_steps_per_beat(0, 1, 8.0, UndoStep::Own));
    assert_eq!(pattern(&e).tracks[1].notes[0].step, 7, "back to its step, as stepPercent is kept");
    assert!(!e.set_steps_per_beat(0, 1, 8.0, UndoStep::Own));
    assert!(e.next_steps_per_beat(0, 1));
    assert_eq!(pattern(&e).tracks[1].steps_per_beat, 1);
}

#[test]
fn every_step_comes_back_after_going_down_to_one_and_up_again() {
    let mut e = editor();
    // SNARE at 8 steps per beat: a note on every step of beats 0 and 3.
    for beat in [0, 3] {
        for step in 0..8 {
            e.add_note(0, 1, beat, step, 0.0);
        }
    }
    let places = |e: &Editor| pattern(e).tracks[1].notes.iter().map(|n| (n.beat, n.step)).collect::<Vec<_>>();
    let original = places(&e);
    let loops = pattern(&e).tracks[1].loops_whole();
    for grid in (1..8).rev() {
        assert!(e.set_steps_per_beat(0, 1, f64::from(grid), UndoStep::Joined));
    }
    assert!(places(&e).iter().all(|&(_, step)| step == 0), "one step per beat");
    // Saved and opened again at one step per beat: the positions are in the file.
    let (library, report) = Library::parse(&e.library().to_file_text()).unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    let mut e = Editor::new(library);
    for _ in 1..8 {
        assert!(e.next_steps_per_beat(0, 1));
    }
    assert_eq!(pattern(&e).tracks[1].steps_per_beat, 8);
    assert_eq!(places(&e), original);
    assert_eq!(pattern(&e).tracks[1].loops_whole(), loops);
}

#[test]
fn a_moved_note_forgets_its_place_in_the_beat() {
    let mut e = editor();
    // SNARE: beat 1 step 7 of 8, brought down to 1 step per beat, moved to beat 2.
    assert!(e.set_steps_per_beat(0, 1, 1.0, UndoStep::Own));
    assert!(e.update_note(0, 1, 0, &[("beat", Value::from(2))], None, UndoStep::Own));
    assert!(e.set_steps_per_beat(0, 1, 8.0, UndoStep::Own));
    let note = &pattern(&e).tracks[1].notes[0];
    assert_eq!((note.beat, note.step), (2, 0), "where it was put, not at step 7");
}

#[test]
fn loop_point_and_clean() {
    let mut e = editor();
    assert!(e.shorten_loop(0, 0));
    assert_eq!(pattern(&e).tracks[0].loop_steps, Some(15));
    e.set_steps_per_beat(0, 0, 1.0, UndoStep::Own); // 4 steps
    for _ in 0..4 {
        e.shorten_loop(0, 0);
    }
    assert_eq!(pattern(&e).tracks[0].loop_steps, Some(4), "wrapped from 1 to the track end");
    assert!(e.clear_pattern(0));
    assert!(pattern(&e).tracks.iter().all(|t| t.notes.is_empty()));
    assert_eq!(e.history().next_undo(), Some("Clear \"rock\""));
}

#[test]
fn evolve_names_its_step_after_what_it_did() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"p","tracks":[
            {"name":"KICK","autoMode":true,"composeLock":true},{"name":"SNARE"}]}]}"#,
    )
    .unwrap();
    let mut e = Editor::new(library);
    assert_eq!(e.toggle_pattern_auto(0), Some(true));
    assert_eq!(e.history().next_undo(), Some("Auto on"));
    assert_eq!(e.toggle_pattern_auto(0), Some(false));
    assert!(pattern(&e).tracks[0].auto_mode, "a locked track stays in auto mode");
    assert_eq!(e.history().next_undo(), Some("Auto off"), "what EVOLVE did, not what the pattern has");
}

#[test]
fn a_full_pattern_takes_no_more_tracks() {
    let mut e = editor();
    while e.room_for_tracks(0, 1).is_ok() {
        e.add_track(0, "T", 4).expect("room");
    }
    assert_eq!(pattern(&e).tracks.len(), MAX_TRACKS);
    let kick = pattern(&e).tracks[0].clone();
    let full = Err(format!("a pattern holds at most {MAX_TRACKS} tracks"));
    assert_eq!(e.add_track(0, "T", 4), full);
    assert_eq!(e.paste_track(0, Some(0), &kick), full);
}

#[test]
fn a_batch_that_fails_leaves_the_library_as_it_was() {
    let mut e = editor();
    let before = e.library().clone();
    let undo_len = e.history().undo_len();
    let added = e.try_batch("Add pattern", |editor| {
        let p = editor.add_pattern(Some("full"));
        for _ in 0..=MAX_TRACKS {
            editor.add_track(p, "T", 4)?;
        }
        Ok(p)
    });
    assert_eq!(added, Err(format!("a pattern holds at most {MAX_TRACKS} tracks")));
    assert!(*e.library() == before, "no pattern of {MAX_TRACKS} tracks is left");
    assert_eq!(e.history().undo_len(), undo_len, "nothing to undo");
    assert_eq!(e.try_batch("Rename", |editor| editor.rename_pattern(0, "kept")), Ok(true));
    assert_eq!(e.history().undo_len(), undo_len + 1);
}

#[test]
fn a_pattern_keeps_its_last_track() {
    let mut e = editor();
    assert_eq!(e.remove_track(0, 1), Ok(()));
    let undo_len = e.history().undo_len();
    assert_eq!(e.can_remove_track(0), Err("the last track of a pattern stays".into()));
    assert_eq!(e.remove_track(0, 0), Err("the last track of a pattern stays".into()));
    assert_eq!((pattern(&e).tracks.len(), e.history().undo_len()), (1, undo_len));
}

#[test]
fn tracks_paste_and_remove() {
    let mut e = editor();
    let kick = pattern(&e).tracks[0].clone();
    assert_eq!(e.paste_track(0, Some(1), &kick), Ok(1));
    assert_eq!(e.paste_track(0, Some(99), &kick), Ok(3));
    let names: Vec<_> = pattern(&e).tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["KICK", "KICK copy", "SNARE", "KICK copy 2"]);
    assert_eq!(e.remove_track(0, 0), Ok(()));
    assert_eq!(e.add_track(0, "CHH", 4), Ok(3));
    let chh = &pattern(&e).tracks[3];
    assert_eq!((chh.beat_count, chh.loop_steps, chh.pan), (4, Some(16), pan_from_track_name("CHH")));
}

#[test]
fn tracks_move_as_one_step() {
    let mut e = editor();
    let names = |e: &Editor| pattern(e).tracks.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    e.add_track(0, "CHH", 4).expect("room");
    assert!(!e.move_track(0, 1, 1));
    assert!(!e.move_track(0, 5, 0));
    assert!(e.move_track(0, 0, 99));
    assert_eq!(names(&e), ["SNARE", "CHH", "KICK"]);
    assert!(e.move_track(0, 1, 0));
    assert_eq!(names(&e), ["CHH", "SNARE", "KICK"]);
    assert_eq!(e.undo().as_deref(), Some("Move track CHH"));
    assert_eq!(names(&e), ["SNARE", "CHH", "KICK"]);
}

#[test]
fn patterns_move_as_one_step() {
    let mut e = editor();
    e.add_pattern(Some("verse"));
    e.add_pattern(Some("chorus"));
    let ids = |e: &Editor| e.library().patterns.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    assert!(!e.move_pattern(1, 1));
    assert!(!e.move_pattern(5, 0));
    assert!(e.move_pattern(0, 99));
    assert_eq!(ids(&e), ["verse", "chorus", "rock"]);
    assert!(e.move_pattern(1, 0));
    assert_eq!(ids(&e), ["chorus", "verse", "rock"]);
    assert_eq!(e.undo().as_deref(), Some("Move pattern \"chorus\""));
    assert_eq!(ids(&e), ["verse", "chorus", "rock"]);
}

#[test]
fn patterns_are_added_resized_renamed_and_duplicated_one_step_each() {
    let mut e = editor();
    assert_eq!(e.remove_pattern(0), Err("The last pattern of the library stays".into()));
    assert_eq!(e.add_pattern(None), 1);
    assert_eq!(e.add_pattern(Some("rock")), 2);
    let ids: Vec<_> = e.library().patterns.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["rock", "newpat-1", "rock-2"]);
    assert_eq!(e.set_pattern_beat_count(0, 2), Ok(true));
    assert_eq!(e.set_pattern_beat_count(0, 2), Ok(false), "the same length changes nothing");
    assert_eq!(e.set_pattern_beat_count(9, 2), Err("no such pattern".into()));
    assert!(e.set_pattern_tags(0, &["live".into()]) && !e.set_pattern_tags(0, &[" live ".into()]));
    assert!(e.set_pattern_description(0, "intro") && !e.set_pattern_description(0, "intro"));
    assert!(!e.set_pattern_description(9, "intro"), "no such pattern");
    assert!(pattern(&e).tracks.iter().all(|t| t.beat_count == 2));
    assert_eq!(pattern(&e).tracks[1].loop_steps, Some(16));
    assert_eq!(e.set_pattern_beat_count(0, 80), Err("a pattern has 1 to 64 beats, not 80".into()));
    assert_eq!(e.set_pattern_beat_count(0, 0), Err("a pattern has 1 to 64 beats, not 0".into()));
    assert_eq!(pattern(&e).beat_count, 2, "a length refused changes nothing");
    // The tempo is the library's, from the file's first pattern.
    assert_eq!(e.library().bpm, 100.0);
    assert!(e.set_bpm(f64::NAN, UndoStep::Own));
    assert_eq!(e.library().bpm, 120.0);
    assert!(e.set_bpm(400.0, UndoStep::Own), "clamped to the highest tempo");
    assert_eq!(e.library().bpm, 300.0);
    assert_eq!(e.rename_pattern(0, "  "), Err("a pattern name cannot be empty".into()));
    assert_eq!(pattern(&e).name.as_deref(), Some("rock"));
    assert_eq!(e.rename_pattern(0, "  Rock II "), Ok(true));
    assert_eq!((pattern(&e).id.as_str(), pattern(&e).name.as_deref()), ("rock", Some("Rock II")));
    assert_eq!(e.history().next_undo(), Some("Rename pattern → \"Rock II\""));
    e.undo();
    assert!(e.remove_pattern(1).is_ok());
    e.undo();
    assert_eq!(e.library().patterns.len(), 3);
    assert_eq!(e.duplicate_pattern(0), Some(3));
    let copy = &e.library().patterns[3];
    assert_eq!((copy.id.as_str(), copy.name.as_deref(), copy.tracks.len()), ("rock-copy", Some("rock copy"), 2));
}

/// Note edits survive an undo that restores copies of the notes (removing
/// the track, a steps-per-beat change): steps hold patterns, not links to
/// the objects they edited.
#[test]
fn note_edits_survive_track_level_undo() {
    let mut e = editor();
    e.update_note(0, 1, 0, &[("velocity", Value::Number(0.3))], None, UndoStep::Own);
    e.set_steps_per_beat(0, 1, 4.0, UndoStep::Own);
    e.remove_track(0, 1).unwrap();
    while e.undo().is_some() {}
    assert_eq!(pattern(&e).tracks[1].notes[0].velocity, 0.8);
    while e.redo().is_some() {}
    assert_eq!(pattern(&e).tracks.len(), 1);
    e.undo();
    e.undo();
    assert_eq!(pattern(&e).tracks[1].notes[0].velocity, 0.3);
}

#[test]
fn nudges_and_paste_step() {
    let mut e = editor();
    assert!(e.nudge_note(0, 0, 0, Nudge::VelocityUp));
    assert!(e.nudge_note(0, 0, 0, Nudge::VelocityUp));
    assert_eq!(pattern(&e).tracks[0].notes[0].velocity, 0.9);
    assert_eq!(e.history().undo_len(), 1, "held nudges coalesce");
    assert_eq!(nudge_velocity(1.0, NudgeDirection::Up), 1.0);
    assert_eq!(nudge_pitch(47.0, NudgeDirection::Up, 0.0), 48.0, "the top key is reached");
    assert_eq!(nudge_pitch(48.0, NudgeDirection::Up, 0.0), 48.0);
    assert_eq!(nudge_pitch(2.4, NudgeDirection::Down, 0.0), 1.0);
    let notes = pattern(&e).tracks[0].notes[..1].to_vec();
    assert!(e.paste_step_notes(0, 1, 3, 1, &notes));
    let pasted = pattern(&e).tracks[1].notes.last().unwrap().clone();
    assert_eq!((pasted.beat, pasted.step, pasted.velocity), (3, 1, 0.9));
    assert!(e.delete_step(0, 1, 3, 1));
}

#[test]
fn each_generation_command_is_one_undo_step_and_spares_a_locked_track() {
    let mut e = editor();
    let (scales, styles) = (Scales::default(), styles());
    let mut rng = ordrumbox_core::Rng::new(5);
    // B: a new generated pattern in the asked style, one undo step.
    let undo = e.history().undo_len();
    let p = e.generate_pattern(&scales, &styles, Some("rap"), &mut rng);
    assert_eq!(p, 1);
    let generated = &e.library().patterns[p];
    assert!(generated.tracks.iter().any(|t| t.name == "KICK" && !t.notes.is_empty()));
    assert_eq!(generated.extra.get("autoGenre").and_then(|g| g.as_str()), Some("hiphop"));
    assert_eq!(e.history().undo_len(), undo + 1);
    assert_eq!(e.history().next_undo(), Some("Generate pattern \"NewPat_1\""));

    // ♫ Drum on: KICK and SNARE in auto mode.
    assert_eq!(e.toggle_drums(0, &scales, &styles, Some("funk"), &mut rng), Ok(true));
    assert!(pattern(&e).tracks.iter().all(|t| t.auto_mode));
    assert_eq!(e.history().next_undo(), Some("Generate drums"));
    // Funk lines vary loop after loop, with no undo step.
    let (undo, before) = (e.history().undo_len(), pattern(&e).clone());
    assert!(e.auto_loop(0, 1, &scales, &styles, &mut rng));
    assert_eq!(e.history().undo_len(), undo);
    assert_ne!(*pattern(&e), before);
    // ♫ Drum again: auto off.
    assert_eq!(e.toggle_drums(0, &scales, &styles, None, &mut rng), Ok(false));
    assert!(pattern(&e).tracks.iter().all(|t| !t.auto_mode));
    assert!(!e.auto_loop(0, 2, &scales, &styles, &mut rng));

    // ♫ on one track: a new line, one undo step.
    assert_eq!(e.regenerate_track(0, 1, &scales, &styles, &mut rng), Ok(true));
    assert_eq!(e.history().next_undo(), Some("Generate SNARE"));

    // ♫ Bass: a synth BASS track with a line, in auto mode.
    assert_eq!(e.toggle_melodic(0, MelodicKind::Bass, &scales, &styles, &mut rng), Ok(true));
    let bass = pattern(&e).tracks.last().unwrap();
    assert!(bass.name == "BASS" && bass.use_synth && bass.auto_mode && !bass.notes.is_empty());
    assert_eq!(e.history().next_undo(), Some("Generate bass"));
    e.undo();
    assert!(pattern(&e).tracks.iter().all(|t| t.name != "BASS"));

    assert_eq!(e.randomize_track(0, 0, &mut rng), Ok(true));
    assert_eq!(e.history().next_undo(), Some("Random notes on KICK"));
    assert!(!pattern(&e).tracks[0].notes.is_empty());
    // A locked track takes no new notes, whatever asks.
    let notes = e.library().patterns[0].tracks[0].notes.clone();
    e.update_track(0, 0, &[("composeLock", Value::Bool(true))], None, UndoStep::Own);
    let locked = Err("KICK is locked: unlock it (composeLock) for new notes".to_owned());
    assert_eq!(e.randomize_track(0, 0, &mut rng), locked);
    assert_eq!(e.regenerate_track(0, 0, &scales, &styles, &mut rng), locked);
    assert_eq!(e.library().patterns[0].tracks[0].notes, notes);
}

#[test]
fn the_parts_written_once_leave_auto_mode_as_it_is() {
    let mut e = editor();
    let (scales, styles) = (Scales::default(), styles());
    let mut rng = ordrumbox_core::Rng::new(5);
    // DRUMS: new lines, one undo step, no track in auto mode.
    assert_eq!(e.write_drums(0, &scales, &styles, Some("funk"), &mut rng), Ok(true));
    assert_eq!(e.history().next_undo(), Some("Generate drums"));
    assert!(pattern(&e).tracks.iter().all(|t| !t.auto_mode));
    // BASS: a synth BASS track with a line, out of auto mode; again: a new line on it.
    assert_eq!(e.write_melodic(0, MelodicKind::Bass, &scales, &styles, &mut rng), Ok(true));
    let bass = pattern(&e).tracks.len() - 1;
    let first = pattern(&e).tracks[bass].clone();
    assert!(first.name == "BASS" && !first.auto_mode && !first.notes.is_empty());
    assert_eq!(e.write_melodic(0, MelodicKind::Bass, &scales, &styles, &mut rng), Ok(true));
    assert_eq!(pattern(&e).tracks.len(), bass + 1, "the same track");
    assert_eq!(e.history().next_undo(), Some("Generate bass"));
}

#[test]
fn a_patterns_settings_wait_for_the_next_generation() {
    let mut e = editor();
    let (scales, styles) = (Scales::default(), styles());
    let mut rng = ordrumbox_core::Rng::new(5);
    let p = e.generate_pattern(&scales, &styles, Some("funk"), &mut rng);
    let lines = e.library().patterns[p].tracks.clone();
    // Key, scale, style and macros are written, one undo step each; no note moves.
    assert!(e.set_pattern_key(p, 14));
    assert_eq!(e.history().next_undo(), Some("Set key → +2"));
    assert_eq!(crate::generate::pattern_key(&e.library().patterns[p]), 2.0);
    assert!(e.set_pattern_scale(p, "dorian"));
    assert_eq!(e.history().next_undo(), Some("Set scale → dorian"));
    assert_eq!(crate::generate::pattern_scale(&e.library().patterns[p]).as_deref(), Some("dorian"));
    assert!(e.set_pattern_style(p, Some("reggae")));
    assert_eq!(e.history().next_undo(), Some("Set style → reggae"));
    assert!(e.set_pattern_macro(p, ordrumbox_core::Macro::Energy, 100.0));
    assert_eq!(e.history().next_undo(), Some("Set energy → 100"));
    assert_eq!(e.library().patterns[p].tracks, lines);
    // ♫ then makes it in them.
    assert!(e.regenerate_pattern(p, &scales, &styles, None, &mut rng));
    let pattern = &e.library().patterns[p];
    assert_eq!(pattern.extra.get(crate::generate::STYLE_KEY).and_then(Value::as_str), Some("reggae"));
    assert_eq!(crate::generate::pattern_scale(pattern).as_deref(), Some("dorian"));
    assert_eq!(crate::generate::pattern_key(pattern), 2.0);
    // Random: no style kept, the next generation draws one.
    assert!(e.set_pattern_style(p, None));
    assert!(e.library().patterns[p].extra.get(crate::generate::STYLE_KEY).is_none());
    assert!(crate::generate::scale_names().contains(&"dorian"));
}

#[test]
fn midi_import_is_one_step() {
    let mut e = editor();
    // Format 0, 96 PPQN: a kick (channel 10, note 36) on beats 1 and 3.
    let mut track = vec![0x00, 0x99, 36, 100, 0x18, 0x89, 36, 0, 0x81, 0x28, 0x99, 36, 64, 0x18, 0x89, 36, 0];
    track.extend([0x00, 0xff, 0x2f, 0x00]);
    let file = ordrumbox_test_support::smf(0, 1, 96, &[&track]);
    let (index, message) = e.import_midi("groove.mid", &file, &[]).unwrap();
    assert_eq!((index, message.as_str()), (1, "MIDI imported: 1 track"));
    let pattern = &e.library().patterns[1];
    assert_eq!((pattern.id.as_str(), pattern.name.as_deref(), pattern.beat_count), ("groove", Some("groove"), 32));
    let kick = &pattern.tracks[0];
    assert_eq!(kick.name, "KICK");
    let notes: Vec<_> = kick.notes.iter().map(|n| (n.beat, n.step, n.velocity)).collect();
    assert_eq!(notes, [(0, 0, 0.79), (2, 0, 0.5)]);
    assert_eq!(e.history().next_undo(), Some("Import MIDI file"));
    e.undo();
    assert_eq!(e.library().patterns.len(), 1);
    assert_eq!(e.import_midi("x.mid", b"nothing", &[]), Err("no MIDI notes found in file".into()));
}

#[test]
fn a_batch_is_one_undo_step() {
    let mut e = editor();
    e.add_note(0, 0, 3, 0, 0.0);
    let before = e.library().clone();
    let added = e.batch("Remote edit", |e| {
        let t = e.add_track(0, "HH", 4).unwrap();
        e.add_note(0, t, 0, 1, 0.0);
        e.set_bpm(140.0, UndoStep::Own);
        e.add_song("verse").unwrap();
        e.batch("inner", |e| e.set_pattern_tags(0, &[" rock ".into(), " ".into()]));
        t
    });
    assert_eq!(added, 2);
    assert_eq!(e.history().undo_len(), 2);
    assert_eq!(e.history().next_undo(), Some("Remote edit"));
    assert_eq!(pattern(&e).tags, ["rock"]);
    assert_eq!(e.selected_song(), 0);
    let after = e.library().clone();
    e.undo();
    assert_eq!(e.library(), &before);
    e.redo();
    assert_eq!(e.library(), &after);
    // A batch that changes nothing records nothing.
    e.batch("nothing", |e| e.set_bpm(140.0, UndoStep::Own));
    assert_eq!(e.history().undo_len(), 2);
}

#[test]
fn song_settings() {
    let mut e = editor();
    assert!(e.set_song_settings(None, SongSettings { bpm: Some(90.0), ..SongSettings::default() }).is_err());
    e.add_song("verse").unwrap();
    let settings = SongSettings { description: Some("intro"), bpm: Some(500.0), loop_measures: Some(8.0) };
    e.set_song_settings(None, settings).unwrap();
    let song = &e.library().songs[0];
    assert_eq!((song.bpm, song.description.as_str(), song.loop_measures), (300.0, "intro", Some(8.0)));
    e.set_song_settings(Some(0), SongSettings { loop_measures: Some(0.0), ..SongSettings::default() }).unwrap();
    assert_eq!(e.library().songs[0].loop_measures, None);
    assert_eq!(e.library().songs[0].bpm, 300.0);
}

#[test]
fn a_song_set_to_what_it_is_makes_no_step() {
    let mut e = editor();
    e.add_song("verse").unwrap();
    assert!(e.set_song_bpm(0, 90.0, UndoStep::Own));
    let order = vec!["rock".to_owned()];
    assert!(e.set_song_row_order(None, order.clone()));
    let undo = e.history().undo_len();
    assert!(!e.set_song_bpm(0, 90.0, UndoStep::Own) && !e.set_song_row_order(None, order.clone()));
    assert_eq!(e.history().undo_len(), undo);
    let song = &e.library().songs[0];
    assert_eq!((song.bpm, &song.row_order), (90.0, &order));
}

#[test]
fn a_new_tempo_is_a_new_revision() {
    let mut e = editor();
    let revision = e.revision();
    assert!(!e.set_bpm(100.0, UndoStep::Own));
    assert_eq!(e.revision(), revision, "the tempo it has");
    assert!(e.set_bpm(90.0, UndoStep::Own));
    assert_eq!(e.revision(), revision + 1);
}

#[test]
fn a_track_renamed_keeps_the_key_of_its_own_followers_only() {
    let mut e = editor();
    e.add_track(0, "BASS", 4).unwrap();
    assert!(e.update_track(0, 1, &[("sidechainSource", Value::from("KICK"))], None, UndoStep::Own));
    assert_eq!(e.change_track_name(0, 0, "808 KICK"), Ok(true));
    let keys: Vec<_> = pattern(&e).tracks.iter().map(|t| t.sidechain_source.as_str()).collect();
    assert_eq!(keys, ["", "808 KICK", ""]);
}

#[test]
fn a_song_is_renamed_in_one_step() {
    let mut e = editor();
    assert!(e.rename_song(None, "chorus").is_err());
    e.add_song("verse").unwrap();
    e.add_song("bridge").unwrap();
    e.set_selected_song(0);
    assert_eq!(e.rename_song(None, "   "), Err("a song name cannot be empty".to_owned()));
    let taken = Err("the library has a song named \"BRIDGE\" already".to_owned());
    assert_eq!(e.rename_song(None, " BRIDGE "), taken);
    assert_eq!(e.rename_song(Some(0), " chorus "), Ok(true));
    assert_eq!(e.rename_song(None, "chorus"), Ok(false));
    let song = &e.library().songs[0];
    assert_eq!((song.name.as_str(), song.id.as_str()), ("chorus", "verse"));
    assert_eq!(e.history().next_undo(), Some("Rename song → \"chorus\""));
    e.undo();
    assert_eq!(e.library().songs[0].name, "verse");
}

#[test]
fn clips_are_placed_by_id_or_name_and_refused_with_a_reason() {
    let mut e = editor();
    let no_song = Err("no song to edit: create a song first".to_owned());
    assert_eq!(e.add_pattern_at_measure("rock", 0, None, None), no_song);
    e.add_song("verse").unwrap();

    let clip = e.add_pattern_at_measure("  ROCK ", 2, Some(0.75), None).unwrap();
    assert_eq!((clip.pattern_id.as_str(), clip.start_measure, clip.length_measures), ("rock", 2, 0.75));
    let clip = e.add_pattern_at_measure("rock", 0, Some(0.0), None).unwrap();
    assert_eq!(clip.length_measures, 1.0, "no length given: the pattern's, 4 beats");
    assert_eq!(e.history().next_undo(), Some("Add \"rock\" at measure 1"));
    let steps = e.history().undo_len();
    assert_eq!(
        e.add_pattern_at_measure(" no such pattern ", 0, None, None),
        Err("no pattern named \"no such pattern\" in the library".to_owned())
    );
    assert_eq!(e.add_pattern_at_measure("", 0, None, None), Err("no pattern named \"\" in the library".to_owned()));
    assert_eq!(e.remove_pattern_at_measure(998, None), Err("no clip at measure 999".to_owned()));
    assert_eq!(e.remove_pattern_clips("ghost", None), Ok(Vec::new()));
    assert_eq!(e.remove_pattern_clips("  ", None), Err("no pattern given to remove".to_owned()));
    assert_eq!(e.history().undo_len(), steps, "a refused edit is no step");

    // Repeated right after itself, on the next whole measure: 2 + 0.75 → measure 3, never on itself.
    let repeat = e.repeat_song_clip(0, None).unwrap();
    assert_eq!((repeat.start_measure, repeat.length_measures), (3, 0.75));
    assert_eq!(e.library().songs[0].loop_measures, Some(3.75));

    // Indices out of range and repeated count once; none left: no step.
    assert!(e.remove_song_clips(None, &[0, 2, 2, 999]));
    assert_eq!(e.history().next_undo(), Some("Delete 2 clips"));
    assert!(!e.remove_song_clips(None, &[]));
    assert!(!e.remove_song_clips(None, &[5]));
    assert_eq!(e.library().songs[0].clips.len(), 1);

    // A clip of a measure and a half: the copy starts at the end of its second measure.
    let long = e.add_pattern_at_measure("rock", 10, Some(1.5), None).unwrap();
    let index = e.library().songs[0].clips.iter().position(|c| *c == long).unwrap();
    assert_eq!(e.repeat_song_clip(index, None).map(|c| c.start_measure), Ok(12));
    assert_eq!(e.repeat_song_clip(99, None), Err("no clip number 100 in the song".to_owned()));
}

#[test]
fn songs_are_added_removed_and_selected_in_one_step() {
    let mut e = editor();
    assert_eq!(e.add_song("  New one "), Ok(0));
    assert_eq!(e.add_song(&e.new_song_name()), Ok(1));
    assert_eq!(e.add_song(&e.new_song_name()), Ok(2));
    assert!(e.add_song(" ").is_err() && e.add_song("new ONE").is_err());
    let songs: Vec<_> = e.library().songs.iter().map(|s| (s.id.as_str(), s.name.as_str())).collect();
    assert_eq!(songs, [("new-one", "New one"), ("untitled", "Untitled"), ("untitled-2", "Untitled 2")]);
    assert_eq!(e.selected_song(), 2, "a new song is selected");
    assert_eq!(e.set_selected_song(99), 2, "clamped to the list");

    assert!(!e.remove_song(Some(42)));
    e.set_selected_song(1);
    assert!(e.remove_song(Some(0)));
    assert_eq!(e.selected_song(), 0, "the song selected stays selected");
    e.set_selected_song(1);
    assert!(e.remove_song(None));
    assert_eq!((e.library().songs.len(), e.selected_song()), (1, 0));
    assert_eq!(e.history().next_undo(), Some("Delete song \"Untitled 2\""));

    // Undo selects the song it brings back, redo the one selected after the removal.
    e.undo();
    assert_eq!((e.library().songs.len(), e.selected_song()), (2, 1));
    e.undo();
    assert_eq!(e.selected_song(), 0);
    e.redo();
    assert_eq!(e.selected_song(), 0);
}

#[test]
fn a_moved_clip_takes_the_loop_along_in_one_step() {
    let mut e = editor();
    e.add_song("verse").unwrap();
    let clip = ordrumbox_core::SongClip {
        pattern_id: "a".into(),
        start_measure: 0,
        length_measures: 2.0,
        offset_measures: 0.0,
        energy: 0.0,
    };
    assert!(e.add_song_clips(None, &[ordrumbox_core::SongClip { length_measures: 0.0, ..clip.clone() }]).is_err());
    assert_eq!(e.add_song_clips(None, &[clip]), Ok(true));
    assert_eq!(e.move_song_clips(None, &[(0, 0)]), Ok(false));
    assert_eq!(e.move_song_clips(None, &[(1, 3)]), Ok(false));
    assert_eq!(e.move_song_clips(None, &[(0, 3)]), Ok(true));
    let song = &e.library().songs[0];
    assert_eq!((song.clips[0].start_measure, song.loop_measures), (3, Some(5.0)));
    e.undo();
    let song = &e.library().songs[0];
    assert_eq!((song.clips[0].start_measure, song.loop_measures), (0, Some(2.0)));
}

#[test]
fn synth_preset_edits_are_undone_and_a_knob_turned_is_one_step() {
    let mut e = Editor::new(Library::default());
    e.set_clock(Some(0.0));
    let set = |e: &mut Editor, gain: f64| {
        let preset = ordrumbox_core::json::parse(&format!(r#"{{"gain":{gain}}}"#)).unwrap();
        e.edit_synths("Edit \"a\"".into(), Some("synth:a".into()), |synths| {
            synths.insert("a", preset);
        })
    };
    assert!(!e.edit_synths("nothing".into(), None, |_| {}), "nothing changed");
    assert_eq!(e.library().synths, None);
    assert!(set(&mut e, 0.5));
    assert!(set(&mut e, 0.6));
    assert!(!set(&mut e, 0.6));
    assert_eq!(e.history().undo_len(), 1, "one step");
    e.undo();
    assert_eq!(e.library().synths, None);
    e.redo();
    assert_eq!(
        e.library().synths.as_ref().and_then(|s| s.get("a")).map(Value::to_json).as_deref(),
        Some(r#"{"gain":0.6}"#)
    );
    // A song loaded keeps the presets; a library with its own brings them.
    e.load_library(Library::default(), 0);
    assert!(e.library().synths.is_some());
    e.replace_library(Library { synths: Some(Object::new()), ..Library::default() }, 0, "import");
    assert_eq!(e.library().synths, Some(Object::new()));
    e.undo();
    assert!(e.library().synths.as_ref().is_some_and(|s| s.get("a").is_some()));
}

#[test]
fn a_track_name_is_its_own_in_its_pattern() {
    let mut e = editor();
    assert_eq!(e.change_track_name(0, 1, " kick "), Err("\"rock\" has a track named KICK already".into()));
    assert_eq!(e.change_track_name(0, 1, ""), Err("a track name cannot be empty".into()));
    assert_eq!(e.change_track_name(0, 1, "snare"), Ok(false), "its own name, normalized");
    assert_eq!(e.change_track_name(0, 1, "clap"), Ok(true));
    assert_eq!(pattern(&e).tracks[1].name, "CLAP");
    assert_eq!(e.add_track(0, " ", 4), Err("a track name cannot be empty".into()));
    assert_eq!(e.add_track(0, "kick", 4), Ok(2));
    assert_eq!(e.add_track(0, "KICK", 4), Ok(3));
    let names: Vec<_> = pattern(&e).tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["KICK", "CLAP", "KICK 2", "KICK 3"]);
}

#[test]
fn a_pattern_name_is_its_own_in_the_library() {
    let mut e = editor();
    assert_eq!(e.add_pattern(None), 1);
    assert_eq!(e.add_pattern(None), 2);
    assert!(e.remove_pattern(1).is_ok());
    assert_eq!(e.new_pattern_name(), "NewPat_3", "NewPat_2 is taken");
    assert_eq!(e.duplicate_pattern(0), Some(2));
    assert_eq!(e.duplicate_pattern(0), Some(3));
    let names: Vec<_> = e.library().patterns.iter().map(Pattern::display_name).collect();
    assert_eq!(names, ["rock", "NewPat_2", "rock copy", "rock copy 2"]);
    assert_eq!(e.rename_pattern(1, " ROCK "), Err("the library has a pattern named \"ROCK\" already".into()));
    assert_eq!(e.rename_pattern(1, "rock-copy"), Err("the library has a pattern named \"rock-copy\" already".into()));
    assert_eq!(e.add_pattern(Some("Rock")), 4);
    assert_eq!(e.library().patterns[4].display_name(), "Rock 2");
}
