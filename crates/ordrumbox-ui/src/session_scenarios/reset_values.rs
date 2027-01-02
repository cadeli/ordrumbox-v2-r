//! What a control goes back to, and what an edit of another leaves as it was.

use ordrumbox_core::json::{self, Value};
use ordrumbox_core::{Library, Scales};
use ordrumbox_engine::SynthPresets;
use ordrumbox_engine::synth_model as model;
use ordrumbox_engine::synth_preset::tags::Facet;
use ordrumbox_logic::block::StepAt;

use super::super::Session;
use super::super::session_song::tests::type_entry;
use crate::panel::{self, EditorTab, GenerationTab, Id, Kind};
use crate::synth_control::field_id;
use crate::synth_fields::all_fields;
use crate::test_support::{SIZE, click};

fn session(library: &str) -> Session {
    let mut s = Session::for_tests(Library::parse(library).unwrap().0);
    s.set_size(SIZE);
    s.selection.cursor = Some(StepAt::FIRST);
    s
}

fn synths(text: &str) -> SynthPresets {
    SynthPresets::from_json(&json::parse(text).unwrap()).unwrap()
}

/// The middle of control `id`, which is shown.
fn place(s: &Session, id: Id) -> (i32, i32) {
    let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
    panel::find(&items, id).unwrap_or_else(|| panic!("{id:?} is not shown")).rect.center()
}

fn double_click(s: &mut Session, id: Id) {
    let (x, y) = place(s, id);
    s.chrome.widgets.last_click.forget();
    click(s, x, y);
    click(s, x, y);
}

#[test]
fn a_double_click_in_the_synth_editor_gives_the_value_of_a_preset_without_it() {
    let mut s = session("{}");
    s.set_asset_synths(synths(
        r#"{"A":{"masterVolume":0.3,"vco1":{"gain":0.5,"detune":40},"filter":{"freq":3000,"Q":6},
            "envelope":{"attack":0.3,"decay":0.5,"sustain":0.2,"release":0.9},
            "filterEnv":{"filterEnvelopeAmount":0.5,"attack":0.5,"decay":0.6,"sustain":0.7,"release":0.8}}}"#,
    ));
    s.toggle_synth();
    s.load_synth("A");
    let number = |s: &Session, path: &str| model::number(s.synth_editor.draft().unwrap().1, path);
    for (path, default) in [
        ("vco1.detune", 0.0),
        ("vco1.gain", 1.0),
        ("masterVolume", 0.8),
        ("filter.freq", 400.0),
        ("filter.Q", 1.0),
        // The filter envelope's own stages, as those of the envelope above.
        ("filterEnv.sustain", 0.0),
        ("filterEnv.decay", 0.5),
        ("envelope.sustain", 1.0),
        ("envelope.decay", 0.12),
    ] {
        let id = field_id(&all_fields(s.synth_editor.draft().unwrap().1), path).unwrap();
        double_click(&mut s, id);
        assert_eq!(number(&s, path), Some(default), "{path}");
    }
}

#[test]
fn a_double_click_on_the_loop_length_loops_the_whole_track() {
    let mut s = session(r#"{"patterns":[{"beatCount":8,"tracks":[{"name":"KICK","beatCount":8,"loopLength":5}]}]}"#);
    s.editors.tab = EditorTab::Loop;
    double_click(&mut s, Id::Loop("loopLength"));
    assert_eq!(s.track(0).unwrap().loop_steps, Some(32));
}

#[test]
fn an_arpeggio_keeps_its_direction_when_its_scale_its_range_or_its_octaves_change() {
    let library = r#"{"patterns":[{"tracks":[{"name":"BASS","notes":[
        {"beat":0,"arp":{"intervals":[0,3,7],"direction":"updown"}}]}]}]}"#;
    let edits: [fn(&mut Session); 3] = [
        |s| s.set_value(Id::NoteFader("arpRange"), 4.0),
        |s| s.set_value(Id::NoteFader("arpOctaves"), 2.0),
        |s| s.select(Id::NoteSelect("arpScale"), "major"),
    ];
    for edit in edits {
        let mut s = session(library);
        s.generators.scales =
            Scales::from_json(&json::parse(&ordrumbox_test_support::asset_text("scales.json")).unwrap()).0;
        let before = s.track(0).unwrap().notes[0].arp.clone();
        edit(&mut s);
        let arp = &s.track(0).unwrap().notes[0].arp;
        assert_ne!(*arp, before, "edited");
        assert_eq!(arp.get("direction").and_then(Value::as_str), Some("updown"));
    }
}

#[test]
fn the_generation_sub_tab_shown_is_lit_whatever_the_track() {
    let mut s = session(
        r#"{"patterns":[{"tracks":[{"name":"KICK","autoMode":true},{"name":"BASS","autoMode":true},{"name":"BASS2"}]}]}"#,
    );
    s.editors.tab = EditorTab::Generate;
    s.editors.generation_advanced = true;
    for chosen in GenerationTab::ALL {
        s.editors.generation_tab = chosen;
        for track in 0..3 {
            s.selection.cursor = Some(StepAt { track, ..StepAt::FIRST });
            let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
            let is_lit = |item: &&panel::Item| {
                matches!(item.id, Some(Id::GenerationTab(_))) && matches!(item.kind, Kind::Tab { active: true, .. })
            };
            assert_eq!(items.iter().filter(is_lit).count(), 1, "{chosen:?}, track {track}");
        }
    }
}

#[test]
fn a_tag_taken_off_a_factory_preset_stays_off() {
    let mut s = session("{}");
    let factory = r#"{"SUB":{"instrument":"BASS","style":"dub"}}"#;
    s.set_asset_synths(synths(factory));
    s.toggle_synth();
    s.load_synth("SUB");
    s.synth_tags_entry();
    type_entry(&mut s, "");
    assert_eq!(s.message, "tags set: listed under other");
    let groups = |s: &Session, facet| {
        s.synths.presets().groups(facet).iter().map(|(tag, _)| tag.map(str::to_owned)).collect::<Vec<_>>()
    };
    for facet in Facet::ALL {
        assert_eq!(groups(&s, facet), [None], "{facet:?}");
    }
    // Saved, and read again.
    let saved = s.editor.library().to_json();
    let mut again = Session::for_tests(Library::from_json(&saved).0);
    again.set_asset_synths(synths(factory));
    assert_eq!(groups(&again, Facet::Instrument), [None]);
    s.undo();
    assert_eq!(groups(&s, Facet::Style), [Some("dub".to_owned())]);
}

#[test]
fn an_mcp_client_s_settings_come_out_the_same_in_any_order() {
    let given = [
        [r#""bypassVco2":true"#, r#""vco2.wave":"square""#],
        [r#""lfo.freq":5"#, r#""matrix.source1":"lfo1","matrix.target1":"pitch","matrix.amount1":0.1"#],
        [r#""fm.algo":2"#, r#""fm.amount":0"#],
        [r#""filter2.freq":900"#, r#""bypassFilter2":true"#],
        [r#""lfo.freq":5"#, r#""lfo2.freq":6"#],
    ];
    for [a, b] in given {
        let made = [format!("{a},{b}"), format!("{b},{a}")].map(|settings| {
            let mut s = session("{}");
            let args = format!(r#"{{"preset":"new","settings":{{{settings}}}}}"#);
            s.mcp_call("createSynthPreset", &json::parse(&args).unwrap()).unwrap().get("settings").unwrap().clone()
        });
        assert_eq!(made[0], made[1], "{a} then {b}, and the other way");
        let made = made[0].as_object().unwrap();
        let settings = json::parse(&format!("{{{a},{b}}}")).unwrap();
        for (path, value) in settings.as_object().unwrap().iter() {
            assert_eq!(model::get(made, path), Some(value), "{path} as it was given");
        }
    }
}
