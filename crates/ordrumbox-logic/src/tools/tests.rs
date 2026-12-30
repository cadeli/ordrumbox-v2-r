//! Tests of tools.

use super::*;
use ordrumbox_core::json;

/// What the tools work on, owned by the test.
struct Bench {
    editor: Editor,
    scales: Scales,
    styles: Styles,
    learned_styles: LearnedStyles,
    rng: Rng,
}

fn bench() -> Bench {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"rock","bpm":100,"tracks":[{"name":"KICK","notes":[{"beat":0},{"beat":2}]}]},
            {"name":"jazz"}]}"#,
    )
    .unwrap();
    Bench {
        editor: Editor::new(library),
        scales: Scales::default(),
        styles: Styles::default(),
        learned_styles: LearnedStyles::default(),
        rng: Rng::new(7),
    }
}

/// The tools on the bench, with the synth presets `synth_presets`.
fn tools<'a>(b: &'a mut Bench, synth_presets: &'a [&'a str]) -> Tools<'a> {
    Tools {
        editor: &mut b.editor,
        scales: &b.scales,
        styles: &b.styles,
        learned_styles: &mut b.learned_styles,
        rng: &mut b.rng,
        synth_presets,
    }
}

fn call(b: &mut Bench, name: &str, args: &str) -> Result<Value, String> {
    let result = tools(b, &["acid"]).call(name, &json::parse(args).unwrap());
    result.unwrap_or_else(|| panic!("{name} is not a library tool"))
}

fn get<'a>(value: &'a Value, path: &[&str]) -> &'a Value {
    path.iter().fold(value, |v, key| v.get(key).unwrap_or_else(|| panic!("no {key} in {v}")))
}

fn undo_len(b: &Bench) -> usize {
    b.editor.history().undo_len()
}

#[test]
fn legato_mono_and_note_length_go_through_the_tools() {
    let mut b = bench();
    // Legato and mono, of the track; the length of every note it has.
    let updated = call(
        &mut b,
        "updateTrack",
        r#"{"patternName":"rock","trackName":"KICK","updates":{"legato":true,"mono":true},"noteUpdates":{"lengthSteps":4}}"#,
    )
    .unwrap();
    assert_eq!(get(&updated, &["settings"]).to_json(), r#"{"legato":true,"mono":true}"#);
    assert_eq!(get(&updated, &["notesUpdated"]).as_f64(), Some(2.0));
    // A note added with its length.
    call(
        &mut b,
        "addNotesToPattern",
        r#"{"patternName":"rock","notes":[{"trackName":"SNARE","step":0,"lengthSteps":2.5}]}"#,
    )
    .unwrap();
    let loaded = call(&mut b, "loadPattern", r#"{"patternName":"rock"}"#).unwrap();
    let tracks = get(&loaded, &["tracks"]).as_array().unwrap();
    let kick = &tracks[0];
    assert_eq!(get(kick, &["legato"]).as_bool(), Some(true));
    assert_eq!(get(kick, &["mono"]).as_bool(), Some(true));
    let lengths: Vec<f64> =
        get(kick, &["notes"]).as_array().unwrap().iter().map(|n| get(n, &["lengthSteps"]).as_f64().unwrap()).collect();
    assert_eq!(lengths, [4.0, 4.0]);
    let snare = &tracks[1];
    let lengths: Vec<f64> =
        get(snare, &["notes"]).as_array().unwrap().iter().map(|n| get(n, &["lengthSteps"]).as_f64().unwrap()).collect();
    assert_eq!(lengths, [2.5]);
    // A length past the note editor's range is refused.
    let refused = call(
        &mut b,
        "addNotesToPattern",
        r#"{"patternName":"rock","notes":[{"trackName":"SNARE","step":4,"lengthSteps":2048}]}"#,
    );
    assert_eq!(refused.unwrap_err(), "notes[0].lengthSteps: 2048 is outside 0.25 to 1024");
}

#[test]
fn notes_are_added_in_one_undo_step() {
    let mut b = bench();
    let before = b.editor.library().clone();
    let answer = call(
        &mut b,
        "addNotesToPattern",
        r#"{"patternName":"ROCK","notes":[{"trackName":"kick","step":4,"velocity":0.5},
            {"trackName":"snare","step":20,"probability":0.5},{"trackName":"KICK","step":8}]}"#,
    )
    .unwrap();
    assert_eq!(answer.to_json(), r#"{"created":2,"updated":1,"tracksAdded":["SNARE"],"beatCount":8}"#);
    let pattern = &b.editor.library().patterns[0];
    assert_eq!(pattern.tracks[1].name, "SNARE");
    // KICK has no loop point; SNARE, added on 4 beats, looped over them
    // and loops over the 8 now.
    assert_eq!(pattern.tracks.iter().map(|t| t.loop_steps).collect::<Vec<_>>(), [None, Some(32)]);
    assert_eq!((pattern.tracks[0].notes[2].beat, pattern.tracks[0].notes[2].velocity), (1, 0.5));
    assert_eq!((pattern.tracks[1].notes[0].beat, pattern.tracks[1].notes[0].probability), (5, 0.5));
    assert_eq!(undo_len(&b), 1);
    assert_eq!(b.editor.history().next_undo(), Some("Add 3 notes to \"rock\""));
    b.editor.undo();
    assert_eq!(b.editor.library(), &before);
}

#[test]
fn wrong_arguments_change_nothing() {
    let mut b = bench();
    let refused = [
        ("addNotesToPattern", r#"{"patternName":"rock","notes":[{"trackName":"KICK","step":0,"velocity":2}]}"#),
        ("addNotesToPattern", r#"{"patternName":"rock","notes":[{"trackName":"KICK","step":0,"cycle":"x"}]}"#),
        ("addNotesToPattern", r#"{"patternName":"rock","notes":[{"trackName":"KICK","step":256}]}"#),
        ("addNotesToPattern", r#"{"patternName":"rock","notes":[{"trackName":"KICK","step":1.5}]}"#),
        ("addNotesToPattern", r#"{"patternName":"pop","notes":[]}"#),
        ("updateTrack", r#"{"patternName":"rock","trackName":"KICK","updates":{"loudness":1}}"#),
        ("updateTrack", r#"{"patternName":"rock","trackName":"KICK","updates":{"name":"X"}}"#),
        ("updateTrack", r#"{"patternName":"rock","trackName":"KICK","updates":{"mute":1}}"#),
        ("updateTrack", r#"{"patternName":"rock","trackName":"KICK","updates":{"synthPreset":"B1"}}"#),
        ("setPatternBeatCount", r#"{"patternName":"rock","beatCount":65}"#),
        ("createNewPattern", r#"{"patternName":" Jazz "}"#),
        ("createSong", r#"{"name":"song","clips":[{"patternName":"pop"}]}"#),
        ("addPatternToSong", r#"{"patternName":"rock"}"#),
        ("addNotesToPattern", r#"{"patternName":"rock","notes":[{"trackName":" ","step":0}]}"#),
        ("updateTrack", r#"{"patternName":"rock","trackName":" ","updates":{"mute":true}}"#),
        ("renameTrack", r#"{"patternName":"rock","trackName":"KICK","newName":" "}"#),
        ("renamePattern", r#"{"patternName":"jazz","newName":"ROCK"}"#),
    ];
    for (tool, args) in refused {
        assert!(call(&mut b, tool, args).is_err(), "{tool} {args}");
    }
    assert_eq!(undo_len(&b), 0);
    let error = call(&mut b, "addNotesToPattern", refused[0].1).unwrap_err();
    assert_eq!(error, "notes[0].velocity: 2 is outside 0 to 1");
}

#[test]
fn an_effect_type_chosen_by_a_tool_puts_the_effect_on_and_the_answer_says_so() {
    let mut b = bench();
    let settings = |b: &mut Bench, updates: &str| {
        let args = format!(r#"{{"patternName":"rock","trackName":"KICK","updates":{updates}}}"#);
        get(&call(b, "updateTrack", &args).unwrap(), &["settings"]).to_json()
    };
    assert_eq!(settings(&mut b, r#"{"delayType":"slap"}"#), r#"{"delayType":"slap","delayMix":0.5}"#);
    assert_eq!(settings(&mut b, r#"{"delayType":"tape"}"#), r#"{"delayType":"tape"}"#, "on already");
    let given = r#"{"reverbType":"hall","reverbMix":0.2}"#;
    assert_eq!(settings(&mut b, given), given);
    assert_eq!(undo_len(&b), 3, "each one undo step");
}

#[test]
fn a_track_is_updated_or_added() {
    let mut b = bench();
    let args = r#"{"patternName":"rock","trackName":"kick","updates":{"volume":3,"mute":true,"velocity":0.5},
        "noteUpdates":{"probability":0.25}}"#;
    let answer = call(&mut b, "updateTrack", args).unwrap();
    // `velocity`, the web version's key, is `volume`: the later one wins.
    assert_eq!(
        answer.to_json(),
        r#"{"action":"updated","trackName":"KICK","settings":{"volume":0.5,"mute":true},"notesUpdated":2}"#
    );
    assert!(b.editor.library().patterns[0].tracks[0].notes.iter().all(|n| n.probability == 0.25));
    let answer = call(&mut b, "updateTrack", r#"{"patternName":"rock","trackName":"chh","updates":{"pan":-4}}"#);
    assert_eq!(get(&answer.unwrap(), &["settings", "pan"]).as_f64(), Some(-1.0));
    assert_eq!(b.editor.library().patterns[0].tracks[1].name, "CHH");
    let preset = r#"{"patternName":"rock","trackName":"KICK","updates":{"useSynth":true,"synthPreset":"acid"}}"#;
    call(&mut b, "updateTrack", preset).unwrap();
    assert_eq!(undo_len(&b), 3);
}

#[test]
fn the_pattern_groove_is_set_by_name_and_amount() {
    let mut b = bench();
    let set = call(&mut b, "setPatternGroove", r#"{"patternName":"rock","groove":"Swing 16th"}"#).unwrap();
    assert_eq!(set.to_json(), r#"{"groove":"Swing 16th","grooveAmount":0.5}"#, "heard at once");
    let set = call(&mut b, "setPatternGroove", r#"{"patternName":"rock","amount":0.1}"#).unwrap();
    assert_eq!(set.to_json(), r#"{"groove":"Swing 16th","grooveAmount":0.1}"#);
    let loaded = call(&mut b, "loadPattern", r#"{"patternName":"rock"}"#).unwrap();
    assert_eq!(get(&loaded, &["grooveAmount"]).as_f64(), Some(0.1));
    let mut error = |args: &str| call(&mut b, "setPatternGroove", args).unwrap_err();
    assert!(
        error(r#"{"patternName":"rock","groove":"Wobble"}"#).starts_with("groove: \"Wobble\" is none of Straight,")
    );
    assert_eq!(error(r#"{"patternName":"rock","amount":2}"#), "amount: 2 is outside 0 to 1");
    assert_eq!(error(r#"{"patternName":"rock"}"#), "give a groove, an amount, or both");
}

#[test]
fn a_groove_and_its_amount_are_one_undo_step() {
    let mut b = bench();
    let before = undo_len(&b);
    call(&mut b, "setPatternGroove", r#"{"patternName":"rock","groove":"Swing 16th","amount":0.3}"#).unwrap();
    assert_eq!(undo_len(&b), before + 1);
    b.editor.undo();
    let loaded = call(&mut b, "loadPattern", r#"{"patternName":"rock"}"#).unwrap();
    assert_eq!(get(&loaded, &["groove"]).as_str(), Some("Straight"), "one undo takes both back");
}

#[test]
fn patterns_are_listed_and_set() {
    let mut b = bench();
    let created = call(&mut b, "createNewPattern", r#"{"patternName":"house"}"#).unwrap();
    assert_eq!(get(&created, &["index"]).as_f64(), Some(2.0));
    let bpm = call(&mut b, "setBpm", r#"{"bpm":128.4}"#).unwrap();
    assert_eq!(bpm.to_json(), r#"{"bpm":128,"note":"128.4 asked, 128 used (whole, 20 to 300)"}"#);
    call(&mut b, "setPatternTags", r#"{"patternName":"rock","tags":["dance"," "]}"#).unwrap();
    call(&mut b, "setPatternDescription", r#"{"patternName":"rock","description":"four on the floor"}"#).unwrap();
    let listed = call(&mut b, "listPatterns", "{}").unwrap();
    let rock = &get(&listed, &["patterns"]).as_array().unwrap()[0];
    assert_eq!(
        rock.to_json(),
        r#"{"index":0,"id":"rock","name":"rock","beatCount":4,"trackCount":1,"tags":["dance"]}"#
    );
    let loaded = call(&mut b, "loadPattern", r#"{"patternName":"rock"}"#).unwrap();
    assert_eq!(get(&loaded, &["description"]).as_str(), Some("four on the floor"));
    let track = &get(&loaded, &["tracks"]).as_array().unwrap()[0];
    assert_eq!(get(track, &["notes"]).to_json(), r#"[{"step":0},{"step":8,"beat":2}]"#);
    assert_eq!(get(track, &["volume"]).as_f64(), Some(1.0));
}

#[test]
fn patterns_are_renamed_and_copied() {
    let mut b = bench();
    assert!(call(&mut b, "renamePattern", r#"{"patternName":"rock","newName":"JAZZ"}"#).is_err());
    let renamed = call(&mut b, "renamePattern", r#"{"patternName":"rock","newName":" Rock "}"#).unwrap();
    assert_eq!((get(&renamed, &["id"]).as_str(), get(&renamed, &["name"]).as_str()), (Some("rock"), Some("Rock")));
    let copy = call(&mut b, "duplicatePattern", r#"{"patternName":"rock","newName":"rock 2"}"#).unwrap();
    assert_eq!((get(&copy, &["index"]).as_f64(), get(&copy, &["trackCount"]).as_f64()), (Some(2.0), Some(1.0)));
    assert_eq!(get(&copy, &["name"]).as_str(), Some("rock 2"));
    assert_eq!(undo_len(&b), 2);
}

#[test]
fn notes_and_tracks_are_deleted() {
    let mut b = bench();
    call(&mut b, "addNotesToPattern", r#"{"patternName":"rock","notes":[{"trackName":"SNARE","step":4}]}"#).unwrap();
    let args = r#"{"patternName":"rock","notes":[{"trackName":"kick","step":8},{"trackName":"KICK","step":8},
        {"trackName":"KICK","step":1}]}"#;
    assert_eq!(call(&mut b, "deleteNotes", args).unwrap().to_json(), r#"{"deleted":1}"#);
    assert_eq!(b.editor.library().patterns[0].tracks[0].notes.len(), 1);
    assert!(call(&mut b, "deleteNotes", args).is_err(), "nothing left at those steps");
    let unknown = r#"{"patternName":"rock","notes":[{"trackName":"CHH","step":0}]}"#;
    assert!(call(&mut b, "deleteNotes", unknown).is_err());
    let removed = call(&mut b, "removeTrack", r#"{"patternName":"rock","trackName":"kick"}"#).unwrap();
    assert_eq!(removed.to_json(), r#"{"removed":"KICK","tracks":["SNARE"]}"#);
    assert!(call(&mut b, "removeTrack", r#"{"patternName":"rock","trackName":"SNARE"}"#).is_err());
    assert_eq!(undo_len(&b), 3);
}

#[test]
fn a_sidechain_is_set_by_name_and_follows_a_rename() {
    let mut b = bench();
    call(&mut b, "addNotesToPattern", r#"{"patternName":"rock","notes":[{"trackName":"SNARE","step":4}]}"#).unwrap();
    let updates = r#"{"sidechainSource":"KICK","duckAmount":0.7,"duckReleaseMs":200}"#;
    let set =
        call(&mut b, "updateTrack", &format!(r#"{{"patternName":"rock","trackName":"SNARE","updates":{updates}}}"#));
    assert_eq!(get(&set.unwrap(), &["settings", "sidechainSource"]).as_str(), Some("KICK"));
    let out_of_range = r#"{"patternName":"rock","trackName":"SNARE","updates":{"duckAmount":3}}"#;
    assert_eq!(
        get(&call(&mut b, "updateTrack", out_of_range).unwrap(), &["settings", "duckAmount"]).as_f64(),
        Some(1.0)
    );
    call(&mut b, "renameTrack", r#"{"patternName":"rock","trackName":"kick","newName":"bd"}"#).unwrap();
    let tracks = &b.editor.library().patterns[0].tracks;
    assert_eq!(tracks.iter().find(|t| t.name == "SNARE").map(|t| t.sidechain_source.as_str()), Some("BD"));
    // One undo step puts the name and the key back.
    b.editor.undo();
    let tracks = &b.editor.library().patterns[0].tracks;
    assert_eq!(tracks.iter().find(|t| t.name == "SNARE").map(|t| t.sidechain_source.as_str()), Some("KICK"));
}

#[test]
fn tracks_are_copied_renamed_and_compacted() {
    let mut b = bench();
    let args = r#"{"patternName":"rock","trackName":"kick","toPatternName":"jazz"}"#;
    let copied = call(&mut b, "copyTrack", args).unwrap();
    assert_eq!(copied.to_json(), r#"{"patternName":"jazz","trackName":"KICK","noteCount":2}"#);
    assert!(call(&mut b, "copyTrack", args).is_err(), "jazz has a KICK now");
    let renamed = call(&mut b, "copyTrack", r#"{"patternName":"rock","trackName":"KICK","newName":"kick 2"}"#);
    assert_eq!(get(&renamed.unwrap(), &["trackName"]).as_str(), Some("KICK 2"));
    assert_eq!(b.editor.library().patterns[0].tracks.len(), 2);
    call(&mut b, "removeTrack", r#"{"patternName":"rock","trackName":"kick 2"}"#).unwrap();
    call(&mut b, "addNotesToPattern", r#"{"patternName":"rock","notes":[{"trackName":"SNARE","step":4}]}"#).unwrap();
    assert!(call(&mut b, "renameTrack", r#"{"patternName":"rock","trackName":"kick","newName":"snare"}"#).is_err());
    let renamed = call(&mut b, "renameTrack", r#"{"patternName":"rock","trackName":"kick","newName":"bd"}"#);
    assert_eq!(renamed.unwrap().to_json(), r#"{"trackName":"BD","tracks":["BD","SNARE"]}"#);
    // BD repeats its note of beat 0 on beat 2; SNARE's one note would
    // only move its loop point, so it is left alone.
    let compacted = call(&mut b, "compactPattern", r#"{"patternName":"rock"}"#).unwrap();
    assert_eq!(get(&compacted, &["tracksCompacted"]).as_f64(), Some(1.0));
    assert_eq!(undo_len(&b), 6);
}

#[test]
fn songs_are_made_and_edited() {
    let mut b = bench();
    let args = r#"{"name":"Song","bpm":500,"clips":[{"patternName":"rock"},{"patternName":"jazz","startMeasure":1,"measureCount":2}]}"#;
    let made = call(&mut b, "createSong", args).unwrap();
    assert_eq!(get(&made, &["bpm"]).as_f64(), Some(300.0));
    assert_eq!(get(&made, &["note"]).as_str(), Some("bpm 500 asked, 300 used (20 to 300)"));
    assert_eq!(get(&made, &["lengthMeasures"]).as_f64(), Some(3.0));
    assert_eq!(undo_len(&b), 1);
    let added = call(&mut b, "addPatternToSong", r#"{"patternName":"ROCK","startMeasure":3,"song":"song"}"#);
    assert_eq!(
        get(&added.unwrap(), &["clip"]).to_json(),
        r#"{"patternId":"rock","patternName":"rock","startMeasure":3,"measureCount":1}"#
    );
    let removed = call(&mut b, "removePatternFromSong", r#"{"patternName":"rock","song":0}"#).unwrap();
    assert_eq!(get(&removed, &["removed"]).as_f64(), Some(2.0));
    assert!(call(&mut b, "removePatternFromSong", r#"{"startMeasure":9}"#).is_err());
    let listed = call(&mut b, "listSongs", "{}").unwrap();
    let clips = get(&get(&listed, &["songs"]).as_array().unwrap()[0], &["clips"]).to_json();
    assert_eq!(clips, r#"[{"patternId":"jazz","patternName":"jazz","startMeasure":1,"measureCount":2}]"#);
    let updated = call(&mut b, "updateSong", r#"{"bpm":90,"loopMeasures":2}"#).unwrap();
    assert_eq!(get(&updated, &["bpm"]).as_f64(), Some(90.0));
    assert_eq!(b.editor.library().songs[0].loop_measures, Some(2.0));
    assert!(call(&mut b, "updateSong", "{}").is_err());
}

#[test]
fn clips_are_moved_and_repeated() {
    let mut b = bench();
    let args =
        r#"{"name":"Song","clips":[{"patternName":"rock","measureCount":2},{"patternName":"jazz","startMeasure":0}]}"#;
    call(&mut b, "createSong", args).unwrap();
    assert!(call(&mut b, "moveClip", r#"{"startMeasure":0,"toMeasure":4}"#).is_err(), "two clips start there");
    let moved = call(&mut b, "moveClip", r#"{"startMeasure":0,"toMeasure":4,"patternName":"jazz"}"#).unwrap();
    let clips = get(&moved, &["clips"]).as_array().unwrap();
    assert!(
        clips
            .iter()
            .any(|c| c.to_json() == r#"{"patternId":"jazz","patternName":"jazz","startMeasure":4,"measureCount":1}"#)
    );
    assert_eq!(call(&mut b, "moveClip", r#"{"startMeasure":2,"toMeasure":4}"#), Err("no clip at measure 2".to_owned()));
    let repeated = call(&mut b, "repeatClip", r#"{"startMeasure":0}"#).unwrap();
    assert_eq!(
        get(&repeated, &["clip"]).to_json(),
        r#"{"patternId":"rock","patternName":"rock","startMeasure":2,"measureCount":2}"#
    );
    assert_eq!(call(&mut b, "repeatClip", r#"{"startMeasure":1}"#), Err("no clip at measure 1".to_owned()));
    call(&mut b, "createSong", r#"{"name":"Other"}"#).unwrap();
    let taken = call(&mut b, "createSong", r#"{"name":" OTHER "}"#).unwrap_err();
    assert_eq!(taken, "name: the library has a song named \"OTHER\" already", "as renameSong refuses it");
    assert!(call(&mut b, "renameSong", r#"{"song":"other","newName":"song"}"#).is_err());
    let renamed = call(&mut b, "renameSong", r#"{"song":0,"newName":"Verse"}"#).unwrap();
    assert_eq!((get(&renamed, &["name"]).as_str(), get(&renamed, &["id"]).as_str()), (Some("Verse"), Some("song")));
    assert_eq!(undo_len(&b), 5);
}

#[test]
fn patterns_are_generated() {
    let mut b = bench();
    assert!(call(&mut b, "generatePattern", r#"{"style":"no such style"}"#).is_err());
    let made = call(&mut b, "generatePattern", "{}").unwrap();
    assert_eq!(get(&made, &["index"]).as_f64(), Some(2.0));
    assert!(get(&made, &["trackCount"]).as_f64().is_some_and(|n| n > 0.0));
    assert_eq!(undo_len(&b), 1);
    let bass = r#"{"patternName":"rock","part":"bass"}"#;
    assert_eq!(get(&call(&mut b, "toggleGeneration", bass).unwrap(), &["auto"]), &Value::Bool(true));
    assert_eq!(get(&call(&mut b, "toggleGeneration", bass).unwrap(), &["auto"]), &Value::Bool(false));
    assert!(call(&mut b, "toggleGeneration", r#"{"patternName":"rock","part":"lead"}"#).is_err());
    let set = call(&mut b, "setPatternMacro", r#"{"patternName":"rock","macro":"energy","value":80}"#).unwrap();
    assert_eq!(set.to_json(), r#"{"macro":"energy","value":80}"#);
    assert!(call(&mut b, "setPatternMacro", r#"{"patternName":"rock","macro":"energy","value":120}"#).is_err());
    let random = call(&mut b, "randomizeTrack", r#"{"patternName":"rock","trackName":"KICK"}"#).unwrap();
    assert_eq!(get(&random, &["trackName"]).as_str(), Some("KICK"));
    call(&mut b, "updateTrack", r#"{"patternName":"rock","trackName":"KICK","updates":{"composeLock":true}}"#).unwrap();
    assert!(call(&mut b, "regenerateTrack", r#"{"patternName":"rock","trackName":"KICK"}"#).is_err(), "locked");
    let auto = call(&mut b, "togglePatternAuto", r#"{"patternName":"rock"}"#);
    assert!(get(&auto.unwrap(), &["auto"]).as_bool().is_some());
    call(&mut b, "createNewPattern", r#"{"patternName":"bare"}"#).unwrap();
    let refused = call(&mut b, "togglePatternAuto", r#"{"patternName":"bare"}"#);
    assert_eq!(refused, Err("the pattern has no unlocked track to put in auto mode".to_owned()));
    let perform = call(&mut b, "togglePatternPerform", r#"{"patternName":"rock"}"#).unwrap();
    assert_eq!(get(&perform, &["perform"]).as_bool(), Some(true));
    assert!(get(&call(&mut b, "listStyles", "{}").unwrap(), &["styles"]).as_array().is_some());
    assert!(get(&call(&mut b, "listScales", "{}").unwrap(), &["scales"]).as_array().is_some());
}

#[test]
fn other_tools_are_left_to_the_app() {
    let mut b = bench();
    let mut tools = tools(&mut b, &[]);
    for name in ["play", "selectPattern", "removePattern", "getSynthPreset", "setColorScheme"] {
        assert!(tools.call(name, &Value::Object(Object::new())).is_none(), "{name}");
    }
}

#[test]
fn a_required_argument_and_a_range_have_one_wording() {
    let args = json::parse(r#"{"step":2,"bpm":"fast"}"#).unwrap();
    assert_eq!(whole(&args, "step"), Ok(2));
    assert_eq!(whole(&args, "measure"), Err("measure is required".into()));
    assert_eq!(number(&args, "amount"), Err("amount is required".into()));
    assert!(number(&args, "bpm").unwrap_err().starts_with("bpm: not a number"));
    assert_eq!(within("loopCount", 3.0, (1.0, 64.0)), Ok(3.0));
    assert_eq!(within("loopCount", 0.0, (1.0, 64.0)), Err("loopCount: 0 is outside 1 to 64".into()));
    let mut b = bench();
    let refused = call(&mut b, "addNotesToPattern", r#"{"patternName":"rock","notes":[{"trackName":"KICK"}]}"#);
    assert_eq!(refused.unwrap_err(), "notes[0].step is required");
}

#[test]
fn the_steps_per_beat_of_a_track_keep_its_notes_and_its_loop_where_they_play() {
    let mut b = bench();
    let args = r#"{"patternName":"rock","trackName":"KICK","updates":{"stepsPerBeat":8,"volume":0.5}}"#;
    assert!(b.editor.update_track(0, 0, &[("loopLength", Value::from(12))], None, UndoStep::Own));
    let steps = undo_len(&b);
    let updated = call(&mut b, "updateTrack", args).unwrap();
    assert_eq!(get(&updated, &["settings", "stepsPerBeat"]).as_f64(), Some(8.0));
    let track = &b.editor.library().patterns[0].tracks[0];
    assert_eq!((track.steps_per_beat, track.loop_steps, track.volume), (8, Some(24), 0.5));
    assert_eq!(undo_len(&b), steps + 1);
}

#[test]
fn a_probability_is_held_to_0_to_1_and_a_length_or_a_group_of_0_is_none() {
    let mut b = bench();
    let mut update = |updates: &str| {
        let args = format!(r#"{{"patternName":"rock","trackName":"KICK","updates":{updates}}}"#);
        call(&mut b, "updateTrack", &args).unwrap();
        let track = &b.editor.library().patterns[0].tracks[0];
        (track.probability, track.loop_steps, track.choke_group)
    };
    assert_eq!(update(r#"{"probability":5,"loopLength":3,"chokeGroup":2}"#), (1.0, Some(3), Some(2)));
    assert_eq!(update(r#"{"probability":-1,"loopLength":0,"chokeGroup":0}"#), (0.0, None, None));
}

#[test]
fn a_copy_named_as_a_bass_keeps_the_settings_of_its_source() {
    let mut b = bench();
    let args = r#"{"patternName":"rock","trackName":"KICK","newName":"BASS"}"#;
    call(&mut b, "copyTrack", args).unwrap();
    let tracks = &b.editor.library().patterns[0].tracks;
    assert_eq!((tracks[1].name.as_str(), tracks[1].mono), ("BASS", tracks[0].mono));
    assert!(!tracks[1].mono);
}

#[test]
fn a_song_loops_over_no_negative_length() {
    let mut b = bench();
    call(&mut b, "createSong", r#"{"name":"s","clips":[{"patternName":"rock"}]}"#).unwrap();
    let refused = call(&mut b, "updateSong", r#"{"loopMeasures":-1}"#);
    assert_eq!(refused, Err("loopMeasures: below 0".into()));
    call(&mut b, "updateSong", r#"{"loopMeasures":0}"#).unwrap();
    assert_eq!(b.editor.library().songs[0].loop_measures, None, "0: the whole song");
}

#[test]
fn a_song_longer_than_a_file_may_hold_is_refused() {
    let mut b = bench();
    call(&mut b, "createSong", r#"{"name":"s","clips":[{"patternName":"rock"}]}"#).unwrap();
    let before = b.editor.library().clone();
    for (tool, args) in [
        ("addPatternToSong", r#"{"patternName":"rock","startMeasure":20000}"#),
        ("addPatternToSong", r#"{"patternName":"rock","measureCount":20000}"#),
        ("moveClip", r#"{"startMeasure":0,"toMeasure":10000}"#),
        ("updateSong", r#"{"loopMeasures":20000}"#),
    ] {
        let refused = call(&mut b, tool, args).unwrap_err();
        assert!(refused.contains("10000 measures"), "{tool}: {refused}");
        assert_eq!(b.editor.library(), &before, "{tool}");
    }
    call(&mut b, "moveClip", r#"{"startMeasure":0,"toMeasure":9999}"#).unwrap();
    let (reloaded, report) = Library::parse(&b.editor.library().to_file_text()).unwrap();
    assert!(report.issues.is_empty(), "{report:?}");
    assert_eq!(reloaded.songs[0].clips.len(), 1);
}
