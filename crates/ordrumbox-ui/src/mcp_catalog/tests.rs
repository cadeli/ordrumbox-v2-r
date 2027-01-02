use super::*;
use ordrumbox_core::lfo::SYNC_RATES;
use ordrumbox_system::mcp::RENAMED_TOOLS;

#[test]
fn a_renamed_tool_answers_to_its_old_name() {
    let tools = tools();
    let tools = tools.as_array().unwrap();
    let named = |name: &str| tools.iter().any(|t| t.get("name").and_then(Value::as_str) == Some(name));
    for (old, new) in RENAMED_TOOLS {
        assert!(named(new) && !named(old), "{old} listed as {new} only");
    }
}

#[test]
fn the_tool_list_parses_with_the_settings() {
    let tools = tools();
    let tools = tools.as_array().unwrap();
    assert_eq!(tools.len(), 79);
    let groove = tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some("setPatternGroove")).unwrap();
    let names = groove.get("inputSchema").unwrap().get("properties").unwrap().get("groove").unwrap();
    assert_eq!(names.get("enum").and_then(Value::as_array).map(<[Value]>::len), Some(Groove::preset_names().count()));
    let update = tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some("updateTrack")).unwrap();
    let updates = &update.get("inputSchema").unwrap().get("properties").unwrap().get("updates").unwrap();
    let properties = updates.get("properties").unwrap();
    let volume = properties.get("volume").unwrap();
    assert_eq!(volume.to_json(), r#"{"type":"number","minimum":0,"maximum":1}"#);
    assert_eq!(properties.get("echoSend").unwrap().to_json(), r#"{"type":"number","minimum":0,"maximum":1}"#);
    let returns = tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some("setReturns")).unwrap();
    let settings = returns.get("inputSchema").unwrap().get("properties").unwrap().get("settings").unwrap();
    let beats = settings.get("properties").unwrap().get("echoBeats").unwrap();
    assert_eq!(beats.to_json(), r#"{"type":"number","minimum":0.25,"maximum":4}"#);
    assert_eq!(properties.get("mute").unwrap().to_json(), r#"{"type":"boolean"}"#);
    let lfo = properties.get("volumeLfo").unwrap();
    assert_eq!(lfo.get("type").unwrap().to_json(), r#"["object","null"]"#);
    let told = lfo.get("description").and_then(Value::as_str).unwrap();
    assert!(SYNC_RATES.iter().all(|(rate, _)| told.contains(rate)), "{told}");
    assert!(properties.get("delayType").unwrap().get("enum").is_some());
    assert!(properties.get("name").is_none());
    assert!(properties.get("velocity").is_none(), "web-version keys are not offered");
    let notes = update.get("inputSchema").unwrap().get("properties").unwrap().get("noteUpdates").unwrap();
    let cycle = notes.get("properties").unwrap().get("cycle").unwrap();
    assert_eq!(cycle.to_json(), r#"{"type":"number","minimum":1,"maximum":16}"#);
    assert!(notes.get("properties").unwrap().get("beat").is_none());
    // The length the knob sets is the one the tools take, what the model plays.
    let length = notes.get("properties").unwrap().get("lengthSteps").unwrap();
    let (min, max) = (ordrumbox_core::note::MIN_EDIT_LENGTH_STEPS, ordrumbox_core::note::MAX_LENGTH_STEPS);
    assert_eq!(length.to_json(), format!(r#"{{"type":"number","minimum":{min},"maximum":{max}}}"#));
}

#[test]
fn the_length_limits_are_the_program_s() {
    let tools = tools();
    let tools = tools.as_array().unwrap();
    let tool = |name: &str| tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some(name)).unwrap();
    let maximum = |name: &str, key: &str| {
        let properties = tool(name).get("inputSchema").unwrap().get("properties").unwrap();
        properties.get(key).unwrap().get("maximum").and_then(Value::as_f64).unwrap()
    };
    let max_beats = f64::from(ordrumbox_core::steps::MAX_BEAT_COUNT);
    assert_eq!(maximum("setPatternBeatCount", "beatCount"), max_beats);
    let grows = tool("addNotesToPattern").get("description").and_then(Value::as_str).unwrap();
    assert!(grows.contains(&format!("({max_beats} at most)")), "{grows}");
    let max_loops = f64::from(ordrumbox_core::steps::MAX_LOOP_COUNT);
    assert_eq!(maximum("exportPatternWav", "loopCount"), max_loops);
    assert_eq!(maximum("exportPatternMidi", "loopCount"), max_loops);
}

#[test]
fn the_tempo_limits_and_the_matrix_size_are_the_program_s() {
    use ordrumbox_core::song::{MAX_BPM, MIN_BPM};
    let tools = tools();
    let tools = tools.as_array().unwrap();
    let tool = |name: &str| tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some(name)).unwrap();
    let description = |name: &str| tool(name).get("description").and_then(Value::as_str).unwrap().to_owned();
    for name in ["setBpm", "createSong", "updateSong"] {
        let bpm = tool(name).get("inputSchema").unwrap().get("properties").unwrap().get("bpm").unwrap();
        let bound = |key: &str| bpm.get(key).and_then(Value::as_f64).unwrap();
        assert_eq!((bound("minimum"), bound("maximum")), (MIN_BPM, MAX_BPM), "{name}");
    }
    assert!(description("setBpm").contains(&format!("whole, {MIN_BPM} to {MAX_BPM}")));
    // The text spells the size out: a new size rewrites it.
    assert_eq!(ordrumbox_dsp::synth::patch::MATRIX_SIZE, 11);
    assert!(description("updateSynthPreset").contains("matrix is eleven lines"));
}

#[test]
fn generation_is_only_for_when_the_user_asks_for_it() {
    let tools = tools();
    let tools = tools.as_array().unwrap();
    let description = |tool: &Value| tool.get("description").and_then(Value::as_str).unwrap().to_owned();
    for tool in tools {
        let name = tool.get("name").and_then(Value::as_str).unwrap();
        let marked = description(tool).starts_with(GENERATION_RULE);
        assert_eq!(marked, GENERATION_TOOLS.contains(&name), "{name}");
    }
    let named = |name: &str| tools.iter().any(|t| t.get("name").and_then(Value::as_str) == Some(name));
    assert!(GENERATION_TOOLS.iter().all(|name| named(name)), "a generation tool is gone");
    assert!(GENERATION_TOOLS.iter().all(|name| INSTRUCTIONS.contains(name)));
    let update = tools.iter().find(|t| t.get("name").and_then(Value::as_str) == Some("updateTrack")).unwrap();
    let updates = update.get("inputSchema").unwrap().get("properties").unwrap().get("updates").unwrap();
    let auto_mode = updates.get("properties").unwrap().get("autoMode").unwrap();
    assert!(description(auto_mode).starts_with(GENERATION_RULE));
}
