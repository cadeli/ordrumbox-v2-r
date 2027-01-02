//! Tests of the MCP tools run on the session.

use super::*;
use crate::file_request::FileTarget;
use crate::session::session_confirm::Pending;
use crate::session::session_files::NOTHING_TO_RENDER;
use crate::session::session_overlay::Overlay;
use crate::session::session_playback::Playback;
use crate::view::NoticeButton;
use ordrumbox_core::json;
use ordrumbox_core::{Library, Rng, Scales};
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::kit::{BankSample, Kit, KitSample};
use ordrumbox_engine::{Controller, SampleBank};
use ordrumbox_engine::{SynthPresets, wav};
use ordrumbox_system::kits::KitSet;
use ordrumbox_test_support::scratch_dir;
use std::sync::Arc;

fn session() -> Session {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"rock","bpm":100,"tracks":[{"name":"KICK","notes":[{"beat":0},{"beat":2}]}]},
            {"name":"jazz"}]}"#,
    )
    .unwrap();
    Session::for_tests(library)
}

fn call(session: &mut Session, name: &str, args: &str) -> Result<Value, String> {
    session.mcp_call(name, &json::parse(args).unwrap())
}

fn get<'a>(value: &'a Value, path: &[&str]) -> &'a Value {
    path.iter().fold(value, |v, key| v.get(key).unwrap_or_else(|| panic!("no {key} in {v}")))
}

#[test]
fn library_tools_run_on_the_session() {
    let mut s = session();
    let before = s.editor.library().clone();
    let args = r#"{"patternName":"rock","notes":[{"trackName":"KICK","step":4,"velocity":2}]}"#;
    // The note editor's ranges are the session's.
    assert_eq!(call(&mut s, "addNotesToPattern", args), Err("notes[0].velocity: 2 is outside 0 to 1".into()));
    let args = r#"{"patternName":"rock","notes":[{"trackName":"snare","step":4},{"trackName":"KICK","step":8}]}"#;
    call(&mut s, "addNotesToPattern", args).unwrap();
    assert_eq!(s.message, "added 2 notes to \"rock\"");
    let undone = call(&mut s, "undo", "{}").unwrap();
    assert_eq!(get(&undone, &["message"]).as_str(), Some("undone: add 2 notes to \"rock\""));
    assert_eq!(s.editor.library(), &before);
    call(&mut s, "redo", "{}").unwrap();
    assert_eq!(s.editor.library().patterns[0].tracks.len(), 2);
    assert_eq!(call(&mut s, "setColorScheme", r#"{"scheme":2}"#), Err("Unknown tool: setColorScheme".into()));
}

#[test]
fn export_file_names_stay_in_their_folder() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"id":"/../../x","name":"a"}],"songs":[{"id":"..\\..\\y","name":"b","clips":[]}]}"#,
    )
    .unwrap();
    let s = Session::for_tests(library);
    assert_eq!(s.export_file_name_of(Export::PatternWav, 0).as_deref(), Some("ordrumbox-_______x.wav"));
    assert_eq!(s.export_file_name_of(Export::PatternMidi, 0).as_deref(), Some("ordrumbox-_______x.mid"));
    assert_eq!(s.export_file_name_of(Export::SongWav, 0).as_deref(), Some("ordrumbox-song-______y.wav"));
}

#[test]
fn patterns_are_shown_and_removed() {
    let mut s = session();
    call(&mut s, "createNewPattern", r#"{"patternName":"house"}"#).unwrap();
    let shown = call(&mut s, "selectPattern", r#"{"patternName":"house"}"#).unwrap();
    assert_eq!((s.pattern_index, get(&shown, &["name"]).as_str()), (2, Some("house")));
    call(&mut s, "selectPattern", r#"{"index":1}"#).unwrap();
    assert_eq!(s.pattern_index, 1);
    assert!(call(&mut s, "selectPattern", r#"{"index":3}"#).is_err());
    assert_eq!(get(&call(&mut s, "listPatterns", "{}").unwrap(), &["shown"]).as_f64(), Some(1.0));
    call(&mut s, "createSong", r#"{"name":"song","clips":[{"patternName":"jazz"},{"patternName":"rock"}]}"#).unwrap();
    call(&mut s, "selectPattern", r#"{"patternName":"house"}"#).unwrap();
    let removed = call(&mut s, "removePattern", r#"{"patternName":"jazz"}"#).unwrap();
    assert_eq!(removed.to_json(), r#"{"removed":"jazz","clipsRemoved":1}"#);
    // The pattern shown stays the same one.
    assert_eq!(s.pattern().and_then(|p| p.name.as_deref()), Some("house"));
    assert_eq!(s.editor.library().songs[0].clips.len(), 1);
    call(&mut s, "removePattern", r#"{"patternName":"rock"}"#).unwrap();
    assert!(call(&mut s, "removePattern", r#"{"patternName":"house"}"#).is_err(), "the last pattern stays");
}

#[test]
fn songs_are_selected_and_removed() {
    let mut s = session();
    call(&mut s, "createSong", r#"{"name":"A","clips":[{"patternName":"rock","measureCount":2}]}"#).unwrap();
    call(&mut s, "createSong", r#"{"name":"B"}"#).unwrap();
    assert_eq!(s.editor.selected_song(), 1);
    assert!(call(&mut s, "selectSong", "{}").is_err());
    let selected = call(&mut s, "selectSong", r#"{"song":"a"}"#).unwrap();
    assert_eq!((s.editor.selected_song(), get(&selected, &["name"]).as_str()), (0, Some("A")));
    let info = call(&mut s, "setProjectInfo", r#"{"name":" Live set ","description":"two parts"}"#).unwrap();
    assert_eq!(info.to_json(), r#"{"name":"Live set","description":"two parts"}"#);
    assert!(call(&mut s, "setProjectInfo", r#"{"name":""}"#).is_err());
    let removed = call(&mut s, "removeSong", r#"{"song":"B"}"#).unwrap();
    assert_eq!(removed.to_json(), r#"{"removed":"B","songs":1}"#);
}

#[test]
fn the_master_is_read_and_set() {
    let mut s = session();
    let master = call(&mut s, "setMaster", r#"{"settings":{"volume":0.5,"compBypass":true}}"#).unwrap();
    assert_eq!((get(&master, &["volume"]).as_f64(), get(&master, &["compBypass"])), (Some(0.5), &Value::Bool(true)));
    for refused in
        [r#"{"settings":{"volume":3}}"#, r#"{"settings":{"loudness":1}}"#, r#"{"settings":{"compBypass":1}}"#]
    {
        assert!(call(&mut s, "setMaster", refused).is_err(), "{refused}");
    }
    assert_eq!(call(&mut s, "getMaster", "{}").unwrap(), master);
    assert_eq!(s.editor.history().undo_len(), 1, "one step, the refused calls none");
}

#[test]
fn the_returns_are_read_and_set() {
    let mut s = session();
    let returns = call(&mut s, "setReturns", r#"{"settings":{"echoFeedback":0.8,"echoBeats":1.5}}"#).unwrap();
    assert_eq!(get(&returns, &["echoBeats"]).as_f64(), Some(1.5));
    assert!((get(&returns, &["echoFeedback"]).as_f64().unwrap() - 0.8).abs() < 1e-6);
    assert_eq!((s.output_panel.returns().echo_beats, s.output_panel.returns().reverb_level), (1.5, 1.0));
    for refused in
        [r#"{"settings":{"echoFeedback":1.5}}"#, r#"{"settings":{"dub":1}}"#, r#"{"settings":{"echoTone":"x"}}"#]
    {
        assert!(call(&mut s, "setReturns", refused).is_err(), "{refused}");
    }
    assert_eq!(call(&mut s, "getReturns", "{}").unwrap(), returns);
    assert_eq!(s.editor.history().undo_len(), 1, "one step, the refused calls none");
}

#[test]
fn lists_exports_and_imports() {
    let mut s = session();
    let exports = scratch_dir("mcp-exports");
    s.saving.exports_dir = Some(exports.to_path_buf());
    assert_eq!(call(&mut s, "listSynthPresets", "{}").unwrap().to_json(), r#"{"count":0,"presets":[]}"#);
    let preset = r#"{"patternName":"rock","trackName":"KICK","updates":{"useSynth":true,"synthPreset":"B1"}}"#;
    assert!(call(&mut s, "updateTrack", preset).is_err(), "no such preset");
    assert!(get(&call(&mut s, "listScales", "{}").unwrap(), &["scales"]).as_array().is_some());
    assert!(get(&call(&mut s, "listStyles", "{}").unwrap(), &["styles"]).as_array().is_some());
    assert_eq!(call(&mut s, "exportPatternWav", r#"{"patternName":"rock"}"#), Err(NOTHING_TO_RENDER.into()));
    for bad in ["0", "65", "1.5"] {
        let args = format!(r#"{{"patternName":"rock","loopCount":{bad}}}"#);
        for tool in ["exportPatternWav", "exportPatternMidi"] {
            assert!(call(&mut s, tool, &args).is_err_and(|e| e.starts_with("loopCount")), "{tool} {bad}");
        }
    }
    let dir = scratch_dir("mcp-midi");
    let path = dir.join("pattern.mid");
    s.write_midi(0, 1, &path).unwrap();
    let args = object([("filePath", Value::from(path.display().to_string()))]);
    let imported = s.mcp_call("importMidi", &args).unwrap();
    let patterns = get(&imported, &["patterns"]).as_array().unwrap();
    assert_eq!(get(&patterns[0], &["index"]).as_f64(), Some(2.0));
    assert_eq!(s.pattern_index, s.editor.library().patterns.len() - 1);
    assert!(call(&mut s, "importMidi", r#"{"filePath":"/no/such/file.mid"}"#).is_err());
}

#[test]
fn a_synth_preset_takes_unison_settings_even_copied_from_one_without() {
    let mut s = session();
    let plain = json::parse(r#"{"vco1":{"gain":0.6,"wave":"sawtooth"},"filter":{"freq":3500}}"#).unwrap();
    s.synths.set_played("PLAIN", plain);
    let args =
        r#"{"preset":"saws","from":"PLAIN","settings":{"unison.count":7,"unison.detune":30,"unison.spread":0.8}}"#;
    let made = call(&mut s, "createSynthPreset", args).unwrap();
    assert_eq!(get(&made, &["settings", "unison", "count"]).as_f64(), Some(7.0));
    assert_eq!(get(&made, &["settings", "unison", "detune"]).as_f64(), Some(30.0));
    assert_eq!(get(&made, &["settings", "unison", "spread"]).as_f64(), Some(0.8));
    for refused in [r#"{"unison.count":9}"#, r#"{"unison.count":0}"#, r#"{"unison.spread":1.5}"#] {
        let args = format!(r#"{{"preset":"saws","settings":{refused}}}"#);
        assert!(call(&mut s, "updateSynthPreset", &args).is_err(), "{refused}");
    }
}

#[test]
fn a_synth_preset_is_tagged_and_listed_with_its_tags() {
    let mut s = session();
    let args = r#"{"preset":"siren","settings":{"instrument":"synthEffect","style":" Dub "}}"#;
    let made = call(&mut s, "createSynthPreset", args).unwrap();
    assert_eq!(get(&made, &["settings", "instrument"]).as_str(), Some("SYNTHEFFECT"));
    assert_eq!(get(&made, &["settings", "style"]).as_str(), Some("dub"));
    let listed = call(&mut s, "listSynthPresets", "{}").unwrap().to_json();
    assert_eq!(listed, r#"{"count":1,"presets":[{"preset":"siren","instrument":"SYNTHEFFECT","style":"dub"}]}"#);
    for refused in [r#"{"instrument":"kazoo"}"#, r#"{"style":""}"#, r#"{"style":3}"#] {
        let args = format!(r#"{{"preset":"siren","settings":{refused}}}"#);
        assert!(call(&mut s, "updateSynthPreset", &args).is_err(), "{refused}");
    }
}

#[test]
fn every_setting_a_synth_preset_takes_is_in_the_schema_of_its_tools() {
    use ordrumbox_engine::synth_preset::{BYPASS_FLAGS, tags::Facet};
    let tools = crate::mcp_catalog::tools();
    for name in ["createSynthPreset", "updateSynthPreset"] {
        let tool = tools.as_array().unwrap().iter().find(|t| get(t, &["name"]).as_str() == Some(name)).unwrap();
        let properties = get(tool, &["inputSchema", "properties", "settings", "properties"]);
        let accepted = model::metas()
            .map(|meta| meta.path)
            .chain(model::CHOICE_PATHS.iter().copied())
            .chain(BYPASS_FLAGS.iter().map(|(_, flag)| *flag))
            .chain(model::SWITCHES)
            .chain(Facet::ALL.map(Facet::key));
        for key in accepted {
            assert!(properties.get(key).is_some(), "{name}: {key}");
        }
    }
}

#[test]
fn a_synth_preset_takes_matrix_lines() {
    let mut s = session();
    let args = r#"{"preset":"wobble","settings":{"matrix.source1":"lfo1","matrix.target1":"filter.freq",
        "matrix.amount1":-0.5,"matrix.source2":"velocity"}}"#;
    let made = call(&mut s, "createSynthPreset", args).unwrap();
    assert_eq!(get(&made, &["settings", "matrix", "source1"]).as_str(), Some("lfo1"));
    assert_eq!(get(&made, &["settings", "matrix", "amount1"]).as_f64(), Some(-0.5));
    // A source with nowhere to go is aimed at the filter, at half, as the editor does.
    assert_eq!(get(&made, &["settings", "matrix", "target2"]).as_str(), Some("filter.freq"));
    assert_eq!(get(&made, &["settings", "matrix", "amount2"]).as_f64(), Some(0.5));
    for refused in [
        r#"{"matrix.source1":"lfo3"}"#,
        r#"{"matrix.target1":"nowhere"}"#,
        r#"{"matrix.amount1":1.5}"#,
        r#"{"matrix.source12":"lfo1"}"#,
    ] {
        let args = format!(r#"{{"preset":"wobble","settings":{refused}}}"#);
        assert!(call(&mut s, "updateSynthPreset", &args).is_err(), "{refused}");
    }
}

#[test]
fn synth_presets_are_designed() {
    let mut s = session();
    let args = r#"{"preset":"acid","settings":{"vco1.wave":"sawtooth","filter.freq":800,"filter.slope":24,
        "lfo.freq":2,"bypassFilter":false}}"#;
    let made = call(&mut s, "createSynthPreset", args).unwrap();
    assert_eq!(get(&made, &["settings", "vco1", "wave"]).as_str(), Some("sawtooth"));
    assert_eq!(get(&made, &["settings", "filter", "slope"]).as_f64(), Some(24.0));
    // Setting an LFO aims it at the filter through the matrix, as the editor does.
    assert_eq!(get(&made, &["settings", "matrix", "source1"]).as_str(), Some("lfo1"));
    assert_eq!(get(&made, &["settings", "matrix", "target1"]).as_str(), Some("filter.freq"));
    assert!(call(&mut s, "createSynthPreset", r#"{"preset":"ACID"}"#).is_err(), "the key is taken");
    let refused = [
        r#"{"preset":"acid","settings":{"filter.freq":5}}"#,
        r#"{"preset":"acid","settings":{"vco1.octave":1.5}}"#,
        r#"{"preset":"acid","settings":{"vco1.wave":"saw"}}"#,
        r#"{"preset":"acid","settings":{"filter.slope":"24"}}"#,
        r#"{"preset":"acid","settings":{"vco9.gain":1}}"#,
        r#"{"preset":"acid","settings":{}}"#,
        r#"{"preset":"bass","settings":{"vco1.gain":1}}"#,
    ];
    for args in refused {
        assert!(call(&mut s, "updateSynthPreset", args).is_err(), "{args}");
    }
    let copy =
        call(&mut s, "createSynthPreset", r#"{"preset":"acid 2","from":"Acid","settings":{"vco2.wave":"square"}}"#)
            .unwrap();
    assert_eq!(get(&copy, &["settings", "filter", "freq"]).as_f64(), Some(800.0));
    assert_eq!(get(&copy, &["settings", "vco2", "gain"]).as_f64(), Some(0.5), "vco2 switched on");
    call(&mut s, "updateSynthPreset", r#"{"preset":"acid","settings":{"envelope.decay":0.2}}"#).unwrap();
    let read = call(&mut s, "getSynthPreset", r#"{"preset":"acid"}"#).unwrap();
    assert_eq!(get(&read, &["settings", "envelope", "decay"]).as_f64(), Some(0.2));
    // Each is an undo step.
    call(&mut s, "undo", "{}").unwrap();
    let read = call(&mut s, "getSynthPreset", r#"{"preset":"acid"}"#).unwrap();
    assert_ne!(get(&read, &["settings", "envelope", "decay"]).as_f64(), Some(0.2));
    call(&mut s, "undo", "{}").unwrap();
    assert_eq!(s.synths.presets().keys(), ["acid"], "the copy undone");
    call(&mut s, "redo", "{}").unwrap();
    let preset = r#"{"patternName":"rock","trackName":"KICK","updates":{"useSynth":true,"synthPreset":"acid"}}"#;
    call(&mut s, "updateTrack", preset).unwrap();
    let removed = call(&mut s, "removeSynthPreset", r#"{"preset":"acid"}"#).unwrap();
    assert_eq!(removed.to_json(), r#"{"removed":"acid","tracksUsing":["rock/KICK"]}"#);
    assert!(call(&mut s, "removeSynthPreset", r#"{"preset":"acid 2"}"#).is_err(), "the last preset stays");
    assert_eq!(s.synths.presets().keys(), ["acid 2"]);
}

#[test]
fn songs_kits_and_playback_without_files_or_sound() {
    let mut s = session();
    assert_eq!(call(&mut s, "getPlaybackState", "{}").unwrap().to_json(), r#"{"playing":false}"#);
    assert_eq!(call(&mut s, "auditionTrack", r#"{"patternName":"rock","trackName":"KICK"}"#), Err(NO_AUDIO.into()));
    // A session of the tests has no user data folder and no kit.
    for (tool, args, refusal) in [
        ("saveProject", "{}", "no user data folder"),
        ("listSavedProjects", "{}", "no user data folder"),
        ("openProject", "{}", "Give name or filePath"),
        ("openProject", r#"{"filePath":"/no/such/song.odbox"}"#, "/no/such/song.odbox: "),
        ("normalizeKit", "{}", "No kit loaded"),
        ("exportKitMapping", r#"{"kit":"808"}"#, "No kit named \"808\""),
        ("importKitFolder", r#"{"folderPath":"/no/such/folder"}"#, "/no/such/folder: "),
        ("assignSounds", r#"{"patternName":"rock","sounds":"random"}"#, "No sample in the kits"),
        ("assignSounds", r#"{"patternName":"rock","sounds":"synth"}"#, "No synth preset"),
    ] {
        let answer = call(&mut s, tool, args);
        assert!(answer.as_ref().is_err_and(|e| e.starts_with(refusal)), "{tool} {args}: {answer:?}");
    }
    let kit = call(&mut s, "assignSounds", r#"{"patternName":"rock","sounds":"kit"}"#).unwrap();
    assert_eq!(get(&kit, &["tracks"]).to_json(), r#"[{"trackName":"KICK","sound":"kit"}]"#);
    assert_eq!(s.editor.history().undo_len(), 0);
}

#[test]
fn a_song_file_is_loaded_by_path() {
    let mut s = session();
    let dir = scratch_dir("mcp-project");
    let path = dir.join("song.odbox");
    store::save_project(&path, &s.project_record("savedAt")).unwrap();
    call(&mut s, "removePattern", r#"{"patternName":"jazz"}"#).unwrap();
    let args = object([("filePath", Value::from(path.display().to_string()))]);
    let loaded = s.mcp_call("openProject", &args).unwrap();
    assert_eq!(get(&loaded, &["patterns"]).as_f64(), Some(2.0));
    assert_eq!(s.editor.library().patterns.len(), 2);
}

#[test]
fn every_tool_of_the_catalog_is_known() {
    let tools = crate::mcp_catalog::tools();
    let names: Vec<&str> = tools.as_array().unwrap().iter().filter_map(|tool| tool.get("name")?.as_str()).collect();
    assert!(!names.is_empty());
    for name in names {
        // Without arguments, on a session of its own: many refuse, none is unknown.
        if let Err(e) = call(&mut session(), name, "{}") {
            assert!(!e.starts_with("Unknown tool"), "{e}");
        }
    }
}

/// The sample rate of the tests' sounds (a u16 widens to both rates' types).
const RATE: u16 = 8000;

fn write_wav(path: &Path, level: f32) {
    let buffer = SampleBuffer::mono((0..400).map(|i| level * (i as f32 * 0.3).sin()).collect(), u32::from(RATE));
    std::fs::write(path, wav::encode_float(&buffer).unwrap()).unwrap();
}

/// The session of `session()` with kit `a` (a KICK at `k.wav`) and an
/// empty kit `b`, kept in `dir`.
fn session_with_kits(dir: &Path) -> Session {
    let sample =
        KitSample { key: Some("KICK".into()), display_name: "kick".into(), path: "k.wav".into(), ..Default::default() };
    let kits = vec![
        Kit { name: "a".into(), samples: vec![sample.clone()], ..Kit::default() },
        Kit { name: "b".into(), ..Kit::default() },
    ];
    let buffer = Arc::new(SampleBuffer::mono(vec![0.25, -0.5, 0.1], u32::from(RATE)));
    let bank = SampleBank::from_samples(vec![BankSample { kit: "a".into(), sample, buffer }]);
    let kits = KitSet::new(kits, &bank, None, Some(dir.join("kits.json")), Some(dir.join("samples")));
    let mut s = session();
    s.kits = kits;
    s.kits_changed("kits loaded".into());
    s
}

#[test]
fn a_kit_change_keeps_the_master_and_the_returns_of_the_renders() {
    let dir = scratch_dir("kit-returns");
    let mut s = session_with_kits(&dir);
    let returns = ordrumbox_dsp::ReturnSettings { echo_beats: 2.0, ..Default::default() };
    s.use_returns(returns);
    s.use_master(ordrumbox_dsp::MasterSettings { master: 0.5, ..Default::default() });
    s.kits_changed("kits changed".into());
    assert_eq!(s.render.as_ref().map(|r| r.returns.echo_beats), Some(2.0));
    assert_eq!(s.render.as_ref().map(|r| r.master.master), Some(0.5));
}

#[test]
fn a_kit_tool_whose_kits_are_not_saved_fails() {
    let dir = scratch_dir("kits-unsaved");
    let mut s = session_with_kits(&dir);
    // A folder where kits.json goes: the kits cannot be written.
    let kits_file = dir.join("kits.json");
    if kits_file.is_file() {
        std::fs::remove_file(&kits_file).unwrap();
    }
    std::fs::create_dir_all(&kits_file).unwrap();
    let error = call(&mut s, "normalizeKit", r#"{"kit":"a"}"#).unwrap_err();
    assert!(error.contains("kits.json"), "{error}");
    assert_eq!(s.message, error, "the window says it too");
}

#[test]
fn a_kit_tool_done_tells_the_samples_of_any_kit_not_loaded() {
    let dir = scratch_dir("kits-sample-missing");
    let mut s = session_with_kits(&dir);
    let mapping = dir.join("holes.json");
    std::fs::write(&mapping, r#"{"name":"holes","samples":[{"key":"SNARE","url":"gone.wav"}]}"#).unwrap();
    let args = object([("filePath", Value::from(mapping.display().to_string()))]);
    s.mcp_call("loadKitMapping", &args).unwrap();
    // Kit "a" is changed and saved, whatever kit "holes" lacks.
    let normalized = call(&mut s, "normalizeKit", r#"{"kit":"a"}"#).unwrap();
    let told = get(&normalized, &["message"]).as_str().unwrap();
    assert!(told.contains("1 sample not loaded, first: "), "{told}");
    assert_eq!(s.message, told, "the window says it too");
}

#[test]
fn kits_are_listed_chosen_and_changed() {
    let dir = scratch_dir("kits");
    let mut s = session_with_kits(&dir);
    let listed = call(&mut s, "listKitSamples", "{}").unwrap();
    assert_eq!(get(&listed, &["kit"]).as_str(), Some("a"));
    assert_eq!(get(&listed, &["kits"]).as_array().map(<[Value]>::len), Some(2));
    assert_eq!(call(&mut s, "selectKit", r#"{"kit":"B"}"#).unwrap().to_json(), r#"{"kit":"b"}"#);
    assert_eq!(s.kit_index, 1);
    assert!(call(&mut s, "selectKit", r#"{"kit":"909"}"#).is_err());

    let normalized = call(&mut s, "normalizeKit", r#"{"kit":"a"}"#).unwrap();
    assert_eq!(get(&normalized, &["normalized"]).as_f64(), Some(1.0));
    let analyzed = call(&mut s, "analyzeSamples", r#"{"samples":["k.wav","none.wav"]}"#).unwrap();
    let results = get(&analyzed, &["results"]).as_array().unwrap();
    assert!(get(&results[0], &["peakDb"]).as_f64().is_some());
    assert!(results[1].get("error").is_some());
    assert!(call(&mut s, "analyzeSamples", r#"{"samples":[1]}"#).is_err());

    let snare = dir.join("SnareDrum.wav");
    write_wav(&snare, 0.5);
    let args = object([("kit", Value::from("a")), ("filePath", Value::from(snare.display().to_string()))]);
    let added = s.mcp_call("addSampleToKit", &args).unwrap();
    assert_eq!(get(&added, &["key"]).as_str(), Some("SNARE"));
    assert_eq!(s.kits.kits()[0].samples.len(), 2);

    let mut args = object([
        ("kit", Value::from("a")),
        ("samplePath", Value::from("k.wav")),
        ("filePath", Value::from(snare.display().to_string())),
    ]);
    s.mcp_call("replaceKitSample", &args).unwrap();
    assert_eq!(s.kits.kits()[0].samples[0].display_name, "SnareDrum.wav");
    if let Some(fields) = args.as_object_mut() {
        fields.insert("samplePath", Value::from("none.wav"));
    }
    assert!(s.mcp_call("replaceKitSample", &args).is_err());

    let folder = dir.join("tr8");
    std::fs::create_dir_all(&folder).unwrap();
    write_wav(&folder.join("Kick.wav"), 0.5);
    let args = object([("folderPath", Value::from(folder.display().to_string()))]);
    let imported = s.mcp_call("importKitFolder", &args).unwrap();
    assert_eq!(get(&imported, &["kit"]).as_str(), Some("tr8"));
    assert_eq!(get(&imported, &["samples"]).as_array().map(<[Value]>::len), Some(1));

    let mapping = dir.join("mapping.json");
    s.kits.export_mapping(0, &mapping).unwrap();
    while s.kits.kit_mut(0).and_then(|k| k.remove_sample(0)).is_some() {}
    let args = object([("filePath", Value::from(mapping.display().to_string()))]);
    let loaded = s.mcp_call("loadKitMapping", &args).unwrap();
    assert_eq!((get(&loaded, &["kit"]).as_str(), s.kits.kits()[0].samples.len()), (Some("a"), 2));

    let random = call(&mut s, "assignSounds", r#"{"patternName":"rock","sounds":"random"}"#).unwrap();
    let sound = get(&random, &["tracks"]).as_array().map(|t| get(&t[0], &["sound"]).clone());
    assert!(sound.as_ref().and_then(Value::as_str).is_some_and(|path| path != "kit"), "{sound:?}");
}

#[test]
fn playback_is_started_followed_and_stopped() {
    let mut s = session();
    let sample = KitSample { key: Some("KICK".into()), path: "k".into(), decay_ms: Some(100.0), ..Default::default() };
    let buffer = SampleBuffer::mono(vec![0.5; 400], u32::from(RATE)).into();
    let bank = Arc::new(SampleBank::from_samples(vec![BankSample { kit: "x".into(), sample, buffer }]));
    let (controller, mut audio) =
        Controller::with_rng(f32::from(RATE), bank, Scales::default(), SynthPresets::default(), Rng::new(1));
    s.playback = Playback::without_output(controller);
    let mut render = |s: &mut Session| {
        let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
        for _ in 0..8 {
            s.update();
            audio.render(&mut l, &mut r);
        }
    };

    assert_eq!(call(&mut s, "play", "{}").unwrap().to_json(), r#"{"playing":"rock"}"#);
    render(&mut s);
    let state = call(&mut s, "getPlaybackState", "{}").unwrap();
    assert_eq!(get(&state, &["patternName"]).as_str(), Some("rock"));
    assert!(get(&state, &["beat"]).as_f64().is_some(), "{state}");
    // Another pattern selected waits for the loop to end: until then, the one heard is told.
    let shown = call(&mut s, "selectPattern", r#"{"patternName":"jazz"}"#).unwrap();
    assert_eq!((get(&shown, &["name"]).as_str(), get(&shown, &["after"]).as_str()), (Some("jazz"), Some("rock")));
    let state = call(&mut s, "getPlaybackState", "{}").unwrap();
    assert_eq!((get(&state, &["patternName"]).as_str(), get(&state, &["next"]).as_str()), (Some("rock"), Some("jazz")));
    for _ in 0..20 {
        render(&mut s);
    }
    let state = call(&mut s, "getPlaybackState", "{}").unwrap();
    assert_eq!((get(&state, &["patternName"]).as_str(), state.get("next")), (Some("jazz"), None), "{state}");
    let shown = call(&mut s, "selectPattern", "{}").unwrap();
    assert_eq!(shown.get("after"), None);
    call(&mut s, "selectPattern", r#"{"patternName":"rock"}"#).unwrap();
    let auditioned = call(&mut s, "auditionTrack", r#"{"patternName":"rock","trackName":"kick"}"#).unwrap();
    assert_eq!(auditioned.to_json(), r#"{"trackName":"KICK"}"#);

    assert_eq!(call(&mut s, "play", r#"{"song":true}"#), Err("No song to play: createSong".into()));
    assert!(s.is_playing(), "refused, it leaves the pattern playing");
    call(&mut s, "createSong", r#"{"name":"A","clips":[{"patternName":"rock"}]}"#).unwrap();
    assert_eq!(call(&mut s, "play", r#"{"song":true}"#).unwrap().to_json(), r#"{"playing":"A"}"#);
    render(&mut s);
    let state = call(&mut s, "getPlaybackState", "{}").unwrap();
    assert_eq!(get(&state, &["song"]).as_str(), Some("A"));
    assert!(get(&state, &["measure"]).as_f64().is_some(), "{state}");
    // A song removed while it plays stops it.
    call(&mut s, "removeSong", r#"{"song":"A"}"#).unwrap();
    assert_eq!(call(&mut s, "getPlaybackState", "{}").unwrap().to_json(), r#"{"playing":false}"#);

    call(&mut s, "play", "{}").unwrap();
    assert_eq!(call(&mut s, "stop", "{}").unwrap().to_json(), r#"{"playing":false}"#);
    assert_eq!(s.message, "stopped");
}

#[test]
fn songs_are_saved_listed_and_loaded_by_name() {
    let dir = scratch_dir("mcp-songs");
    let mut s = session();
    s.saving.projects_dir = Some(dir.to_path_buf());
    call(&mut s, "setProjectInfo", r#"{"name":"Live set"}"#).unwrap();
    let saved = call(&mut s, "saveProject", "{}").unwrap();
    assert!(get(&saved, &["filePath"]).as_str().is_some_and(|p| p.starts_with(&*dir.to_string_lossy())));
    let listed = call(&mut s, "listSavedProjects", "{}").unwrap();
    let names = get(&listed, &["projects"]).as_array().unwrap();
    assert_eq!(names.len(), 1);
    let name = names[0].as_str().unwrap().to_owned();

    // Its own file again: written over. In another session it may be another project: refused, unless told.
    call(&mut s, "saveProject", "{}").unwrap();
    let mut other = session();
    other.saving.projects_dir = Some(dir.to_path_buf());
    call(&mut other, "setProjectInfo", r#"{"name":"Live set"}"#).unwrap();
    assert!(call(&mut other, "saveProject", "{}").unwrap_err().contains("may be another project"));
    call(&mut other, "saveProject", r#"{"overwrite":true}"#).unwrap();

    call(&mut s, "removePattern", r#"{"patternName":"jazz"}"#).unwrap();
    let args = object([("name", Value::from(name.to_uppercase()))]);
    let loaded = s.mcp_call("openProject", &args).unwrap();
    assert_eq!(get(&loaded, &["patterns"]).as_f64(), Some(2.0));
    assert!(call(&mut s, "openProject", r#"{"name":"none"}"#).is_err());
    assert!(call(&mut s, "openProject", r#"{"name":"a","filePath":"b"}"#).is_err());
}

#[test]
fn arguments_and_states_that_refuse_a_call() {
    let mut s = session();
    let focus = NoticeButton::Keep;
    let confirms = [
        Overlay::Confirm { pending: Pending::StarterLibrary, focus },
        Overlay::FactoryReset { focus },
        Overlay::ConfirmOverwrite { export: Export::Library, target: FileTarget::Whole, path: "x".into(), focus },
    ];
    for confirm in confirms {
        s.chrome.overlay = Some(confirm);
        assert!(call(&mut s, "listPatterns", "{}").unwrap_err().contains("confirmation"), "{:?}", s.chrome.overlay);
    }
    s.chrome.overlay = None;

    // No pattern named: the one shown.
    assert_eq!(get(&call(&mut s, "selectPattern", "{}").unwrap(), &["name"]).as_str(), Some("rock"));
    assert!(call(&mut s, "setProjectInfo", "{}").is_err());
    assert!(call(&mut s, "createSynthPreset", r#"{"preset":" "}"#).is_err());
    assert!(call(&mut s, "createSynthPreset", r#"{"preset":"a","settings":3}"#).is_err());
    assert!(call(&mut s, "assignSounds", r#"{"patternName":"rock","sounds":"pads"}"#).is_err());

    // The preset the synth editor shows follows the tools.
    call(&mut s, "createSynthPreset", r#"{"preset":"a"}"#).unwrap();
    call(&mut s, "createSynthPreset", r#"{"preset":"b"}"#).unwrap();
    s.load_synth("a");
    call(&mut s, "updateSynthPreset", r#"{"preset":"a","settings":{"filter.freq":900}}"#).unwrap();
    call(&mut s, "removeSynthPreset", r#"{"preset":"a"}"#).unwrap();
    assert!(s.synth_editor.edits("b"));

    let synth = call(&mut s, "assignSounds", r#"{"patternName":"rock","sounds":"synth"}"#).unwrap();
    assert_eq!(get(&synth, &["tracks"]).to_json(), r#"[{"trackName":"KICK","sound":"synth:b"}]"#);
}
