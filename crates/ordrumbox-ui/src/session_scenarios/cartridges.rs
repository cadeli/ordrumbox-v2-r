//! The track editor's cartridges: their LED, their screen and their arrows.

use super::super::Session;
use crate::panel::{Id, Step};
use ordrumbox_core::arp::ArpDirection;
use ordrumbox_core::json;
use ordrumbox_core::{DelayType, FilterType, Groove, Library};
use ordrumbox_engine::SynthPresets;
use ordrumbox_logic::UndoStep;

/// A pattern of one KICK track, three synth presets.
fn session() -> Session {
    let (library, _) = Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#).unwrap();
    let mut s = Session::for_tests(library);
    let presets = json::parse(r#"{"a":{},"b":{},"c":{}}"#).unwrap();
    s.set_asset_synths(SynthPresets::from_json(&presets).unwrap());
    s
}

/// What the track plays: its synth on, its preset.
fn plays(s: &Session) -> (bool, Option<String>) {
    let track = &s.pattern().unwrap().tracks[0];
    (track.use_synth, track.synth_preset.clone())
}

/// The preset the screen shows.
fn shown(s: &Session) -> String {
    let view = s.track_view(0).unwrap();
    view.synths.values[view.synths.selected].clone()
}

#[test]
fn the_arrows_choose_and_the_led_plays() {
    let mut s = session();
    assert_eq!(s.track_view(0).unwrap().synths.values, ["a", "b", "c"]);
    assert_eq!(shown(&s), "a");
    // Off: the arrows only choose the preset.
    s.activate(Id::SynthStep(Step::Previous));
    assert_eq!(plays(&s), (false, Some("c".into())));
    s.activate(Id::SynthStep(Step::Next));
    assert_eq!(plays(&s), (false, Some("a".into())));
    s.select(Id::Synth, "b");
    assert_eq!((plays(&s), shown(&s)), ((false, Some("b".into())), "b".into()));
    // The LED plays the preset shown, and takes the track off auto-assign.
    s.activate(Id::SynthOn);
    assert_eq!(plays(&s), (true, Some("b".into())));
    assert!(!s.pattern().unwrap().tracks[0].auto_assign);
    // On: a step plays the next preset at once.
    s.activate(Id::SynthStep(Step::Next));
    assert_eq!(plays(&s), (true, Some("c".into())));
    // Off again: the sample back, the preset kept for the LED.
    s.activate(Id::SynthOn);
    assert_eq!((plays(&s), shown(&s)), ((false, Some("c".into())), "c".into()));
    s.undo();
    assert_eq!(plays(&s), (true, Some("c".into())));
}

#[test]
fn without_presets_the_led_says_so() {
    let (library, _) = Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#).unwrap();
    let mut s = Session::for_tests(library);
    s.activate(Id::SynthOn);
    assert_eq!(plays(&s), (false, None));
    assert_eq!(s.message, "no synth presets loaded");
    s.activate(Id::SynthStep(Step::Next));
    assert_eq!(s.message, "no synth presets loaded");
}

#[test]
fn an_effect_s_arrows_step_through_its_types() {
    let mut s = session();
    let reverb = |s: &Session| {
        let track = &s.pattern().unwrap().tracks[0];
        (track.reverb_type.name(), track.reverb_mix)
    };
    // A new track's reverb has no type: its screen shows the one its LED
    // turns on; an arrow turns it on at the next type, as the filter's and an LFO's do.
    assert_eq!(reverb(&s), ("none", 0.0));
    s.activate(Id::TrackSelectStep("reverbType", Step::Next));
    assert_eq!(reverb(&s), ("hall", 0.5));
    s.activate(Id::TrackSelectStep("reverbType", Step::Previous));
    s.activate(Id::TrackSelectStep("reverbType", Step::Previous));
    assert_eq!(reverb(&s).0, "gated", "from the first type, the previous is the last");
    // Off, a type chosen turns it back on at its amount.
    s.activate(Id::FxPower(0));
    assert_eq!(reverb(&s), ("gated", 0.0));
    s.select(Id::TrackSelect("reverbType"), "plate");
    assert_eq!(reverb(&s), ("plate", 0.5));
}

#[test]
fn a_groove_is_picked_by_name_and_keeps_the_amount_set() {
    let mut s = session();
    let groove = |s: &Session| {
        let track = &s.pattern().unwrap().tracks[0];
        (track.groove.clone(), track.groove_amount)
    };
    assert_eq!(groove(&s).0, None, "a new track plays its pattern's groove");
    s.select(Id::TrackSelect("groove"), "Swing 16th");
    assert_eq!(groove(&s), (Groove::preset("Swing 16th"), 0.5), "an amount, so that the pick is heard");
    s.set_value(Id::Loop("grooveAmount"), 0.2);
    s.select(Id::TrackSelect("groove"), "Accent");
    assert_eq!(groove(&s), (Groove::preset("Accent"), 0.2), "the amount set is kept");
    s.select(Id::TrackSelect("groove"), "Custom");
    assert_eq!(groove(&s).0, Groove::preset("Accent"), "Custom shows a table of its own, it is not a pick");
    s.select(Id::TrackSelect("groove"), "Straight");
    assert_eq!(groove(&s), (Some(Groove::default()), 0.2), "straight of its own, whatever the pattern plays");
    s.select(Id::TrackSelect("groove"), "Pattern");
    assert_eq!(groove(&s).0, None, "back on the pattern's groove");
}

#[test]
fn the_header_sets_the_pattern_groove_which_a_track_plays_until_it_has_its_own() {
    use crate::panel::{EditorTab, Item, Kind};
    use crate::test_support::SIZE;
    let mut s = session();
    s.activate(Id::Tab(EditorTab::Loop));
    let items = |s: &Session| s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
    let value = |items: &[Item], id: Id| match crate::panel::find(items, id).map(|i| &i.kind) {
        Some(Kind::Value { value, .. }) => Some(*value),
        _ => None,
    };
    let selected = |items: &[Item], id: Id| match crate::panel::find(items, id).map(|i| &i.kind) {
        Some(Kind::Select { values, selected, .. }) => values.get(*selected).cloned(),
        _ => None,
    };
    let before = items(&s);
    assert_eq!(selected(&before, Id::PatternGroove).as_deref(), Some("Straight"));
    assert_eq!(selected(&before, Id::TrackSelect("groove")).as_deref(), Some("Pattern"));

    s.select(Id::PatternGroove, "Swing 8th");
    s.set_value(Id::PatternGrooveAmount, 0.3);
    let pattern = s.pattern().unwrap();
    assert_eq!((&pattern.groove, pattern.groove_amount), (&Groove::preset("Swing 8th").unwrap(), 0.3));
    let after = items(&s);
    assert_eq!(selected(&after, Id::PatternGroove).as_deref(), Some("Swing 8th"));
    assert_eq!(value(&after, Id::PatternGrooveAmount), Some(0.3));
    assert_eq!(value(&after, Id::Loop("grooveAmount")), Some(0.3), "the track shows the amount it plays");
    let rects = |items: &[Item]| items.iter().filter(|i| i.id.is_some()).map(|i| (i.id, i.rect)).collect::<Vec<_>>();
    assert_eq!(rects(&before), rects(&after), "nothing moves");

    // The track's amount moved: the pattern's groove becomes its own, the pattern's stays.
    s.set_value(Id::Loop("grooveAmount"), 0.1);
    let pattern = s.pattern().unwrap();
    assert_eq!(pattern.tracks[0].groove, Groove::preset("Swing 8th"));
    assert_eq!((pattern.groove_amount, pattern.tracks[0].groove_amount), (0.3, 0.1));
    assert_eq!(selected(&items(&s), Id::TrackSelect("groove")).as_deref(), Some("Swing 8th"));
}

#[test]
fn a_type_turns_on_an_effect_with_an_amount_but_no_type() {
    let mut s = session();
    let p = s.pattern_index;
    let updates = [("delayMix", json::Value::from(0.25)), ("delayType", json::Value::from("none"))];
    assert!(s.editor.update_track(p, 0, &updates, None, UndoStep::Own));
    let delay = |s: &Session| {
        let track = &s.pattern().unwrap().tracks[0];
        (track.delay_type, track.delay_mix)
    };
    assert_eq!(delay(&s), (DelayType::None, 0.25));
    s.activate(Id::TrackSelectStep("delayType", Step::Next));
    assert_eq!(delay(&s), (DelayType::PingPong, 0.25), "the screen showed tape; its amount is kept");
}

#[test]
fn an_effect_s_led_gives_it_a_type() {
    let mut s = session();
    let reverb = |s: &Session| {
        let track = &s.pattern().unwrap().tracks[0];
        (track.reverb_type.name(), track.reverb_mix)
    };
    s.activate(Id::FxPower(0));
    assert_eq!(reverb(&s), ("room", 0.5));
    s.activate(Id::FxPower(0));
    assert_eq!(reverb(&s), ("room", 0.0));
    // An amount without a type plays nothing: off, and on keeps the amount.
    s.select(Id::TrackSelect("reverbType"), "none");
    let p = s.pattern_index;
    assert!(s.editor.update_track(p, 0, &[("reverbMix", json::Value::from(0.25))], None, UndoStep::Own));
    s.activate(Id::FxPower(0));
    assert_eq!(reverb(&s), ("room", 0.25));
}

#[test]
fn an_lfo_s_arrows_step_through_its_waves() {
    let mut s = session();
    let lfo = |s: &Session| s.pattern().unwrap().tracks[0].filter_cutoff_lfo.clone();
    // Off: the screen shows sine, the wave its LED turns on; an arrow turns it on at the next.
    assert!(lfo(&s).is_none());
    s.activate(Id::LfoTypeStep(0, Step::Next));
    let wave = |s: &Session| lfo(s).and_then(|o| o.get("type").and_then(json::Value::as_str).map(str::to_owned));
    assert_eq!(wave(&s).as_deref(), Some("triangle"));
    s.activate(Id::LfoTypeStep(0, Step::Previous));
    s.activate(Id::LfoTypeStep(0, Step::Previous));
    assert_eq!(wave(&s).as_deref(), Some("random"), "from the first wave, the previous is the last");
    // Its LED turns it off.
    s.activate(Id::LfoPower(0));
    assert!(lfo(&s).is_none());
}

#[test]
fn the_filter_s_type_is_on_its_screen() {
    let mut s = session();
    let filter = |s: &Session| {
        let track = &s.pattern().unwrap().tracks[0];
        (track.filter_type, track.filter_cutoff)
    };
    let (bypass, cutoff) = filter(&s);
    assert_eq!(bypass, FilterType::Allpass);
    // Off, the screen shows lowpass; an arrow turns the filter on at the next
    // type, its cutoff up from 20 Hz as its LED would.
    s.activate(Id::TrackSelectStep("filterType", Step::Next));
    let (kind, on_cutoff) = filter(&s);
    assert_eq!(kind, FilterType::Highpass);
    assert!(on_cutoff > cutoff);
    s.activate(Id::TrackSelectStep("filterType", Step::Previous));
    s.activate(Id::TrackSelectStep("filterType", Step::Previous));
    assert_eq!(filter(&s).0, FilterType::Notch, "from the first type, the previous is the last");
    // The LED turns it off, then back on at the type it had.
    s.activate(Id::FxPower(5));
    assert_eq!(filter(&s).0, FilterType::Allpass);
    s.activate(Id::FxPower(5));
    assert_eq!(filter(&s).0, FilterType::Notch);
}

#[test]
fn an_arpeggio_s_spin_steps_through_its_directions() {
    let text = r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","notes":[{"beat":0,"step":0}]}]}]}"#;
    let (library, _) = Library::parse(text).unwrap();
    let mut s = Session::for_tests(library);
    let shown = |s: &Session| {
        let view = s.note_view(0);
        view.arp_direction.values[view.arp_direction.selected].clone()
    };
    let first = shown(&s);
    let step = |s: &mut Session, delta: i32| {
        let view = s.note_view(0);
        let choice = view.arp_direction;
        let count = choice.values.len() as i32;
        let at = usize::try_from((choice.selected as i32 + delta).rem_euclid(count)).unwrap();
        s.select(Id::NoteSelect("arpDirection"), &choice.values[at]);
    };
    step(&mut s, 1);
    let next = shown(&s);
    assert_ne!(next, first);
    assert_eq!(s.pattern().unwrap().tracks[0].notes[0].arp_direction.map(ArpDirection::name), Some(next.as_str()));
    step(&mut s, -1);
    assert_eq!(shown(&s), first);
    step(&mut s, -1);
    let directions = s.note_view(0).arp_direction.values;
    assert_eq!(shown(&s), directions[directions.len() - 1], "from the first, the previous is the last");
}

/// The session, two of its presets BASS ones, one a KICK.
fn tagged_session() -> Session {
    let mut s = session();
    let presets = r#"{"a":{},"sub":{"instrument":"BASS","filter":{"freq":300}},"c":{},"acid":{"instrument":"BASS"},
        "boom":{"instrument":"KICK"}}"#;
    s.set_asset_synths(SynthPresets::from_json(&json::parse(presets).unwrap()).unwrap());
    s
}

/// The front panel's title and the preset it edits.
fn front_panel(s: &Session) -> (String, Option<String>) {
    let view = s.track_view(0).unwrap().front_panel;
    (view.title, view.preset)
}

#[test]
fn the_front_panel_is_named_after_the_instrument_and_edits_the_preset_played() {
    let mut s = tagged_session();
    // A KICK sample track without a preset: named after it, its controls out.
    assert_eq!(front_panel(&s), ("KICK".into(), None));
    s.set_value(Id::FrontKnob("filter.freq"), 900.0);
    assert!(s.message.contains("no synth preset"), "{}", s.message);
    s.select(Id::Synth, "boom");
    s.activate(Id::SynthOn);
    assert_eq!(front_panel(&s), ("KICK".into(), Some("boom".into())));
    s.select(Id::Synth, "acid");
    assert_eq!(front_panel(&s), ("BASS".into(), Some("acid".into())));
    // A preset without an instrument: SYNTH.
    s.select(Id::Synth, "c");
    assert_eq!(front_panel(&s), ("SYNTH".into(), Some("c".into())));
    // The synth off: the controls out.
    s.activate(Id::SynthOn);
    assert_eq!(front_panel(&s), ("SYNTH".into(), None));
}

#[test]
fn the_front_panel_screen_sets_the_first_oscillator_s_wave() {
    let mut s = tagged_session();
    s.select(Id::Synth, "sub");
    s.activate(Id::SynthOn);
    let wave = |s: &Session| {
        let preset = s.synths.presets.get("sub").unwrap().as_object().unwrap().clone();
        ordrumbox_engine::synth_model::get(&preset, "vco1.wave").and_then(json::Value::to_text)
    };
    s.select(Id::FrontWave, "square");
    assert_eq!(wave(&s).as_deref(), Some("square"));
    s.undo();
    assert_ne!(wave(&s).as_deref(), Some("square"));
}

#[test]
fn a_front_panel_knob_edits_the_preset_in_one_undo_step() {
    let mut s = tagged_session();
    s.select(Id::Synth, "sub");
    s.activate(Id::SynthOn);
    let freq =
        |s: &Session| ordrumbox_engine::synth_model::number(&s.track_view(0).unwrap().front_panel.draft, "filter.freq");
    assert_eq!(freq(&s), Some(300.0));
    // A knob turned: the preset changes, the drag one step.
    s.set_value(Id::FrontKnob("filter.freq"), 500.0);
    s.set_value(Id::FrontKnob("filter.freq"), 800.0);
    assert_eq!(freq(&s), Some(800.0));
    let preset = s.synths.presets.get("sub").unwrap().as_object().unwrap().clone();
    assert_eq!(ordrumbox_engine::synth_model::number(&preset, "filter.freq"), Some(800.0));
    // The glide lives in a group the preset lacks: it is made.
    s.set_value(Id::FrontKnob("voice.glide"), 0.1);
    assert_eq!(
        ordrumbox_engine::synth_model::number(&s.track_view(0).unwrap().front_panel.draft, "voice.glide"),
        Some(0.1)
    );
    s.undo();
    s.undo();
    assert_eq!(freq(&s), Some(300.0));
}

#[test]
fn the_front_panel_octave_moves_every_oscillator() {
    let mut s = tagged_session();
    s.select(Id::Synth, "sub");
    s.activate(Id::SynthOn);
    let octaves = |s: &Session| {
        let draft = s.track_view(0).unwrap().front_panel.draft;
        ["vco1", "vco2", "vco3"].map(|vco| ordrumbox_engine::synth_model::number(&draft, &format!("{vco}.octave")))
    };
    assert_eq!(octaves(&s), [Some(0.0); 3]);
    s.set_value(Id::FrontKnob("vco1.octave"), -1.0);
    assert_eq!(octaves(&s), [Some(-1.0); 3]);
    // The filter envelope's decay: its stages are made, and it opens the filter.
    s.set_value(Id::FrontKnob("filterEnv.decay"), 0.15);
    let draft = s.track_view(0).unwrap().front_panel.draft;
    let number = |path| ordrumbox_engine::synth_model::number(&draft, path);
    assert_eq!(number("filterEnv.decay"), Some(0.15));
    assert!(number("filterEnv.attack").is_some() && number("filterEnv.filterEnvelopeAmount") > Some(0.0));
}

#[test]
fn a_synth_track_shows_the_preset_it_plays() {
    for preset in ["", r#","synthPreset":"gone""#] {
        let text = format!(r#"{{"patterns":[{{"name":"p","tracks":[{{"name":"KICK","useSynth":true{preset}}}]}}]}}"#);
        let (library, _) = Library::parse(&text).unwrap();
        let mut s = Session::for_tests(library);
        let presets = json::parse(r#"{"a":{},"b":{},"c":{}}"#).unwrap();
        s.set_asset_synths(SynthPresets::from_json(&presets).unwrap());
        let ordrumbox_engine::TrackSound::Synth { key, .. } = s.track_sound(0) else { panic!("{preset}: a synth") };
        assert_eq!(shown(&s), key, "{preset}: the screen shows what plays");
        assert_eq!(s.track_view(0).unwrap().synths.values, ["a", "b", "c"], "{preset}: no preset that is not");
    }
}
