use super::generation_tab::{simple_head, simple_part_bottom, variant_options};
use super::layout::{Rows, track_editor_head};
use super::tabs::{fx_strip_bottom, sound_tab};
use super::*;
use crate::control::Style;
use crate::panel::{EditorTab, GenerationTab, Id, Item};
use crate::rect::Rect;
use crate::scale::Scale;
use ordrumbox_core::arp::ArpDirection;
use ordrumbox_core::drum_taxonomy::instrument_family;
use ordrumbox_core::json::Value;
use ordrumbox_core::note::{MAX_LENGTH_STEPS, MIN_EDIT_LENGTH_STEPS};
use ordrumbox_core::{DelayType, FilterType, RetriggerSpacing, ReverbType, SaturationType, Scales, json, num};
use ordrumbox_engine::kit::edit::SampleField;
use ordrumbox_logic::chord_wheel::wheel_chords;
use ordrumbox_logic::compose::{Settings, TrackCompose};

/// The track editor's area, at the window's left, and beside the grid.
const COLUMN: Rect = Rect::new(0, 0, 360, 600);
const BESIDE: Rect = Rect::new(700, 30, 360, 600);

/// The y under the Gen tab's Advanced settings or the FX tab's strips,
/// whichever is lower (from `top`, under the main tabs); with the Sound
/// tab's, where the note editor starts whatever the tab, so it never moves.
fn tallest_tab_bottom(top: i32, scale: Scale) -> i32 {
    let mut rows = Rows { x: 0, w: 0, y: top, scale, items: Vec::new() };
    // The Generate tab: the simple card (its head, laid out as it is drawn, then the part), then Advanced.
    rows.group("", |rows| {
        simple_head(rows, &Track::default(), &EditorState::default());
        rows.y = simple_part_bottom(rows.y, scale);
    });
    rows.group("", |rows| {
        rows.row(); // Advanced
        rows.tabs(&[]);
        let sub_tabs =
            [GENERATION_GROOVY.len(), GENERATION_ENGINE.len(), GENERATION_COMPOSE.len(), GENERATION_MANUAL.len()];
        for _ in 0..sub_tabs.into_iter().max().unwrap() {
            rows.row();
        }
    });
    let fx_bottom = FX_DEFS.iter().fold(top, |y, fx| fx_strip_bottom(y, fx, scale));
    rows.y.max(fx_bottom)
}

/// The track editor in `area` and the y under its tallest tab, the same whatever the tab shown.
fn editor_and_bottom(view: &TrackView, state: &EditorState, area: Rect) -> (Vec<Item>, i32) {
    // The Sound tab's height is the same whatever its track.
    let (_, mut sound) = track_editor_head(view, state, area, Scale::ONE);
    let top = sound.y;
    sound_tab(&mut sound, view);
    (track_editor(view, state, area, Scale::ONE), tallest_tab_bottom(top, Scale::ONE).max(sound.y))
}

/// The item of `id` among `items`, if there is one.
fn item(items: &[Item], id: Id) -> Option<&Item> {
    items.iter().find(|i| i.id == Some(id))
}

/// Whether `items` hold one of `id`.
fn has(items: &[Item], id: Id) -> bool {
    item(items, id).is_some()
}

/// Every view of the track editor: each tab, each generation tab, folded
/// and unfolded.
fn every_tab() -> impl Iterator<Item = EditorState> {
    EditorTab::ALL.into_iter().flat_map(|tab| {
        GenerationTab::ALL.into_iter().flat_map(move |generation_tab| {
            [false, true].map(|generation_advanced| EditorState {
                tab,
                generation_tab,
                generation_advanced,
                ..EditorState::default()
            })
        })
    })
}

fn scales() -> Scales {
    Scales::from_json(
        &json::parse(r#"{"major":{"scaleSteps":[0,2,4,5,7,9,11]},"minor":{"scaleSteps":[0,2,3,5,7,8,10]},"odd":{}}"#)
            .unwrap(),
    )
    .0
}

fn settings(hits: f64) -> Settings {
    Settings {
        hits_per_measure: hits,
        complexity: 5.0,
        // As the test track sets it.
        syncopation: 70.0,
        coupling: 0.0,
        variation: 5.0,
        style_weight: 100.0,
    }
}

fn view(track: &Track) -> TrackView<'_> {
    TrackView {
        shape: Shape::default(),
        track,
        tracks: Choice::select(vec!["KICK".into(), "BASS".into()], &track.name),
        sample: Some(SampleBar {
            info: "C4 - 210 ms - -0.3 dB".into(),
            envelope: vec![0.5; 8],
            overlay: Overlay::new(&Shape { duration_ms: 210.0, end_ms: 210.0, decay_ms: 100.0, ..Shape::default() }),
        }),
        decay: 0.0,
        instruments: Choice { values: vec!["KICK".into()], labels: Vec::new(), selected: 0 },
        sidechains: Choice { values: vec![String::new()], labels: vec!["none".into()], selected: 0 },
        samples: Choice::default(),
        synths: Choice { values: vec!["none".into()], labels: Vec::new(), selected: 0 },
        tick: None,
        lfo: Vec::new(),
        bpm: 120.0,
        pattern_groove_amount: 0.0,
        compose: Some(ComposeView {
            style: "house".into(),
            shown: TrackCompose { part: "KICK".into(), used: settings(6.0), base: settings(4.0), open_hits: 16 },
        }),
        front_panel: FrontPanelView::default(),
        chords: Some(ChordsView {
            key: "C minor".into(),
            chords: wheel_chords(0, &[0, 2, 3, 5, 7, 8, 10], 4),
            place: "beat 1.1".into(),
        }),
    }
}

/// A view of `note`, with `range` notes of arpeggio.
fn note_view(note: Option<Note>, range: usize) -> NoteView {
    let choice = |values: &[&str]| Choice {
        values: values.iter().map(|v| (*v).to_owned()).collect(),
        labels: Vec::new(),
        selected: 0,
    };
    NoteView {
        title: "BASS [beat 1 step 1]".into(),
        note,
        scales: choice(&["major", "minor"]),
        arp_direction: choice(&["up", "down"]),
        arp_range: range,
        arp_octaves: 1,
    }
}

/// Records the place of every control of `items` (the nth of an id
/// shown twice: the compose sliders); one that has had another place in an
/// earlier layout fails.
fn assert_put(places: &mut Vec<(Id, usize, Rect)>, items: &[Item], state: &str) {
    for (i, item) in items.iter().enumerate() {
        let Some(id) = item.id else { continue };
        let nth = items[..i].iter().filter(|other| other.id == Some(id)).count();
        match places.iter().find(|(seen, n, _)| *seen == id && *n == nth) {
            Some((_, _, rect)) => assert_eq!(*rect, item.rect, "{id:?} moved: {state}"),
            None => places.push((id, nth, item.rect)),
        }
    }
}

#[test]
fn arpeggios_round_trip() {
    let scales = scales();
    let mut note = Note::default();
    assert_eq!(
        arp_state(&note, &scales),
        ArpState { scale: "major".into(), direction: ArpDirection::Up, range: 0, octaves: 1 }
    );
    note.arp_direction = Some(ArpDirection::Down);
    note.arp = arp_value(&note, &scales, ArpChange { scale: Some("minor"), range: Some(4), ..ArpChange::default() });
    assert_eq!(note.arp.to_json(), r#"{"intervals":[0,2,3,5],"direction":"down"}"#);
    assert_eq!(
        arp_state(&note, &scales),
        ArpState { scale: "minor".into(), direction: ArpDirection::Down, range: 4, octaves: 1 }
    );
    assert_eq!(arp_value(&note, &scales, ArpChange { range: Some(0), ..ArpChange::default() }), Value::Null);
    note.arp = arp_value(&note, &scales, ArpChange { octaves: Some(3), ..ArpChange::default() });
    assert_eq!(note.arp.to_json(), r#"{"intervals":[0,2,3,5],"direction":"down","octaves":3}"#);
    assert_eq!(arp_state(&note, &scales).octaves, 3);
    // A scale or a direction picked later keeps the octaves.
    note.arp = arp_value(&note, &scales, ArpChange { scale: Some("major"), ..ArpChange::default() });
    assert_eq!(arp_state(&note, &scales).octaves, 3);
    // A list, as the tooltip reads it: its range and scale too.
    note.arp = json::parse("[0, 2, 3, 5]").unwrap();
    assert_eq!(
        arp_state(&note, &scales),
        ArpState { scale: "minor".into(), direction: ArpDirection::Up, range: 4, octaves: 1 }
    );
    assert!(note_tooltip(&note, 0.0).contains("arp:[0,2,3,5]"));
}

#[test]
fn a_track_tooltip_names_its_whole_sound_and_its_settings() {
    let track = Track {
        name: "KICK".into(),
        mute: true,
        transpose: 2.0,
        notes: vec![Note::default(), Note::default()],
        ..Track::default()
    };
    assert_eq!(
        track_tooltip(&track, "kits/real/a very long kick name.wav"),
        [
            "KICK  mute  auto sample",
            "kits/real/a very long kick name.wav",
            "vol:100 %  pan:center  transpose:2",
            "notes:2  beats:4  steps/beat:4",
        ]
    );
    assert_eq!(track_tooltip(&Track { auto_assign: false, ..Track::default() }, "").len(), 3);
}

/// A note's tooltip on tracks transposed by 0, -2 and 7 semitones.
#[test]
fn a_note_tooltip_says_its_pitch_on_the_track_transposed_and_its_settings() {
    let arp = |text: &str| json::parse(text).unwrap();
    let busy = Note {
        pitch: -13.0,
        probability: 0.25,
        cycle: 2,
        retrigger_count: 3,
        arp: arp(r#"{"intervals": [0, 4, 7], "mode": "up"}"#),
        retrigger_probability: 0.5,
        euclidean_pulses: 5,
        euclidean_rotation: 2,
        retrigger_spacing: RetriggerSpacing::Steps(5.0),
        pan: -0.333,
        ..Note::default()
    };
    let busy_text = "prob:25 %  every:2  retrig:3  arp:[0,4,7]  retrigProb:50 %  eucl:5@2  rate:12  pan:L 33";
    let rows: [(Note, [&str; 3]); 9] = [
        (Note::default(), ["C4  MIDI 60", "A#3  MIDI 58", "G4  MIDI 67"]),
        (
            Note { velocity: 0.5, pitch: 3.0, ..Note::default() },
            ["D#4  MIDI 63  vel:50 %", "C#4  MIDI 61  vel:50 %", "A#4  MIDI 70  vel:50 %"],
        ),
        (
            busy,
            [
                &format!("B2  MIDI 47  {busy_text}"),
                &format!("A2  MIDI 45  {busy_text}"),
                &format!("F#3  MIDI 54  {busy_text}"),
            ],
        ),
        (
            Note { arp: arp("[0, 7]"), ..Note::default() },
            ["C4  MIDI 60  arp:[0,7]", "A#3  MIDI 58  arp:[0,7]", "G4  MIDI 67  arp:[0,7]"],
        ),
        // One interval is no arpeggio.
        (Note { arp: arp(r#"{"intervals": [3]}"#), ..Note::default() }, ["C4  MIDI 60", "A#3  MIDI 58", "G4  MIDI 67"]),
        (
            Note { euclidean_pulses: 3, velocity: 1.0, ..Note::default() },
            ["C4  MIDI 60  vel:100 %  eucl:3", "A#3  MIDI 58  vel:100 %  eucl:3", "G4  MIDI 67  vel:100 %  eucl:3"],
        ),
        (Note { pitch: 30.0, ..Note::default() }, ["F#6  MIDI 90", "E6  MIDI 88", "C#7  MIDI 97"]),
        (
            Note { pitch: -60.0, velocity: 0.123_456, ..Note::default() },
            ["C-1  MIDI 0  vel:12 %", "A#-2  MIDI -2  vel:12 %", "G-1  MIDI 7  vel:12 %"],
        ),
        // A fractional pitch has no name.
        (Note { pitch: 0.5, ..Note::default() }, ["?4  MIDI 60.5", "?3  MIDI 58.5", "?4  MIDI 67.5"]),
    ];
    for (note, texts) in &rows {
        for (track_pitch, text) in [0.0, -2.0, 7.0].into_iter().zip(texts) {
            assert_eq!(note_tooltip(note, track_pitch), *text, "{note:?} on {track_pitch}");
        }
    }
}

#[test]
fn names_sort_punctuation_then_digits_then_letters_lower_case_first() {
    let mut names = vec!["b", "B", "a10", "a2", "_x", "A"];
    names.sort_by(|a, b| name_cmp(a, b));
    assert_eq!(names, ["_x", "A", "a10", "a2", "b", "B"]);
}

#[test]
fn the_rows_stay_put_without_a_sample() {
    let track = Track { name: "BASS".into(), ..Track::default() };
    // Every control, on every tab, keeps its place (a text with no sample may go: nothing moves for it).
    for tab in EditorTab::ALL {
        let rects = |sample: bool| {
            let mut view = view(&track);
            if !sample {
                view.sample = None;
            }
            let state = EditorState { tab, ..EditorState::default() };
            let (items, bottom) = editor_and_bottom(&view, &state, COLUMN);
            let controls: Vec<_> = items.into_iter().filter_map(|i| Some((i.id?, i.rect))).collect();
            (controls, bottom)
        };
        assert_eq!(rects(true), rects(false), "{tab:?}");
    }
}

#[test]
fn a_synth_track_greys_out_the_sample_controls_in_place() {
    let controls = |use_synth: bool| {
        let track = Track { name: "BASS".into(), use_synth, ..Track::default() };
        let state = EditorState { tab: EditorTab::Sound, ..EditorState::default() };
        let items = track_editor(&view(&track), &state, COLUMN, Scale::ONE);
        let ids = [
            Id::Decay,
            Id::SampleKnob(SampleField::Start),
            Id::SampleToggle(SampleField::Loop),
            Id::LoadSample,
            Id::Sample,
        ];
        ids.map(|id| {
            let item = item(&items, id).unwrap();
            (item.rect, matches!(item.kind, Kind::Disabled { .. }))
        })
    };
    let (sample, synth) = (controls(false), controls(true));
    assert_eq!(sample.map(|c| c.0), synth.map(|c| c.0));
    assert_eq!(sample.map(|c| c.1), [false; 5]);
    // The sample list stays: a pick there leaves the synth.
    assert_eq!(synth.map(|c| c.1), [true, true, true, true, false]);
}

#[test]
fn every_tab_builds() {
    let mut track = Track { name: "KICK".into(), ..Track::default() };
    for auto in [false, true] {
        track.auto_mode = auto;
        for state in every_tab() {
            let (items, bottom) = editor_and_bottom(&view(&track), &state, BESIDE);
            assert!(bottom > 30 && has(&items, Id::Decay));
        }
    }
    // Folded: the simple view only.
    let state = EditorState { tab: EditorTab::Generate, ..EditorState::default() };
    let items = track_editor(&view(&track), &state, COLUMN, Scale::ONE);
    assert!(has(&items, Id::Toggle("composeLock")));
    assert!(has(&items, Id::GenerationAdvanced));
    assert!(!has(&items, Id::Generation("autoPitchChance")));
    let state = EditorState { generation_advanced: true, ..state };
    let items = track_editor(&view(&track), &state, COLUMN, Scale::ONE);
    assert!(has(&items, Id::Generation("autoPitchChance")));
    assert!(!has(&items, Id::Generation("hitVariation")));
}

#[test]
fn the_engine_tab_shows_the_amounts_and_the_variants_a_track_can_use() {
    let ids = |track: &Track, tab: GenerationTab| {
        let state = EditorState {
            tab: EditorTab::Generate,
            generation_tab: tab,
            generation_advanced: true,
            ..EditorState::default()
        };
        let mut view = view(track);
        if instrument_family(&track.name).is_melodic() {
            view.compose = None;
        }
        track_editor(&view, &state, COLUMN, Scale::ONE)
    };
    let kick = Track { name: "KICK".into(), auto_mode: true, auto_hit_variation: Some(20.0), ..Track::default() };
    let groove = ids(&kick, GenerationTab::Groovy);
    let hits = item(&groove, Id::Generation("autoHitVariation")).unwrap();
    assert!(matches!(&hits.kind, Kind::Value { value, .. } if *value == 20.0));
    // A drum line: no variant, no density; the note amount unset shows the one used.
    let engine = ids(&kick, GenerationTab::Engine);
    assert!(!has(&engine, Id::TrackSelect("autoVariant")));
    assert!(!has(&engine, Id::Generation("autoDensity")));
    let notes = item(&engine, Id::Generation("autoNoteVariation")).unwrap();
    assert!(matches!(&notes.kind, Kind::Value { value, .. } if *value == kick.auto_note_amount()));
    // A bass line: its own variants, in the simple view.
    let bass = Track { name: "BASS".into(), auto_mode: true, ..Track::default() };
    assert!(has(&ids(&bass, GenerationTab::Engine), Id::TrackSelect("autoVariant")));
    assert!(has(&ids(&bass, GenerationTab::Engine), Id::Generation("autoDensity")));
    let variants = variant_options(&bass);
    assert!(variants.contains(&"groove".to_owned()) && !variants.contains(&"chordStab".to_owned()));
    assert!(variant_options(&Track { name: "PIANO".into(), ..Track::default() }).contains(&"chordStab".to_owned()));
}

#[test]
fn the_compose_tab_shows_the_style_values_until_set() {
    let mut track = Track { name: "KICK".into(), ..Track::default() };
    track.compose_syncopation = Some(70.0);
    let state = EditorState {
        tab: EditorTab::Generate,
        generation_tab: GenerationTab::Compose,
        generation_advanced: true,
        ..EditorState::default()
    };
    let items = track_editor(&view(&track), &state, COLUMN, Scale::ONE);
    let shown = |key: &'static str| {
        item(&items, Id::Compose(key)).and_then(|i| match &i.kind {
            Kind::Value { value, text, spec, .. } => Some((*value, text.clone(), spec.default)),
            _ => None,
        })
    };
    // The pattern's energy makes the 4 hits of the style 6.
    assert_eq!(shown("composeHitsPerMeasure"), Some((4.0, "4\u{2192}6*".to_owned(), None)));
    assert_eq!(shown("composeSyncopation"), Some((70.0, "70".to_owned(), None)));
    assert_eq!(shown("composeSeed"), Some((0.0, "new".to_owned(), Some(0.0))));
    assert!(has(&items, Id::Regenerate));
    // A melodic track has no Compose tab: the manual sliders show.
    let mut bass = view(&track);
    bass.compose = None;
    let items = track_editor(&bass, &state, COLUMN, Scale::ONE);
    assert!(has(&items, Id::Generation("hitVariation")));
}

#[test]
fn the_note_editor_shows_every_setting_on_one_screen() {
    let area = Rect::new(0, 0, note_strip_width(Scale::ONE), note_strip_height(Scale::ONE));
    let items = note_editor(&note_view(Some(Note::default()), 3), area, Scale::ONE);
    let kind = |id: Id| items.iter().find(|item| item.id == Some(id)).map(|item| &item.kind);
    for key in ["arpScale", "arpDirection"] {
        assert!(matches!(kind(Id::NoteSelect(key)), Some(Kind::Spin { .. })), "{key}");
    }
    let spins = ["cycle", "cycleOffset", "retriggerCount", "retriggerRate", "euclideanPulses", "euclideanRotation"];
    for key in spins.into_iter().chain(["arpRange", "arpOctaves"]) {
        assert!(matches!(kind(Id::NoteSpin(key)), Some(Kind::Spin { .. })), "{key}");
    }
    let Some(Kind::Spin { values, selected, .. }) = kind(Id::NoteSpin("arpRange")) else { panic!("arpRange") };
    assert_eq!(values[*selected], "3");
    for key in ["probability", "retriggerProbability", "retriggerFade", "shiftSteps"] {
        let fader = matches!(kind(Id::NoteFader(key)), Some(Kind::Value { spec, .. }) if spec.style == Style::Fader);
        assert!(fader, "{key}");
    }
    for key in ["velocity", "pitch", "pan", "lengthSteps"] {
        assert!(matches!(kind(Id::NoteKnob(key)), Some(Kind::Value { spec, .. }) if spec.style == Style::Knob));
    }
    // Every control inside the strip, none over another.
    let controls: Vec<Rect> = items.iter().filter(|item| item.id.is_some()).map(|item| item.rect).collect();
    for (i, r) in controls.iter().enumerate() {
        assert!(area.contains_rect(*r), "{r:?}");
        assert!(!controls[i + 1..].iter().any(|o| r.overlaps(*o)), "{r:?}");
    }
}

#[test]
fn the_note_editor_spans_the_model_s_ranges() {
    let knobs = NOTE_KNOBS.iter().map(|(prop, _)| prop);
    let rows = NOTE_GROUPS.iter().flat_map(|rows| rows.iter()).filter_map(NoteRow::prop);
    for prop in knobs.chain(rows).chain(LOCK_PROPS.iter()).filter(|p| Note::canonical_key(p.key).is_some()) {
        let range = Note::value_range(prop.key);
        assert!(range == Some((prop.min, prop.max)) || prop.key == "pitch", "{}: {range:?}", prop.key);
    }
}

#[test]
fn the_track_editor_spans_the_model_s_ranges() {
    let generation = GENERATION_MANUAL.iter().chain(&GENERATION_ENGINE).chain(&GENERATION_COMPOSE);
    let groovy = GENERATION_GROOVY.iter().filter_map(|row| match row {
        GenerationRow::Slider(prop) => Some(prop),
        GenerationRow::Toggle(..) => None,
    });
    let knobs = FX_KNOBS.iter().chain(KNOB_BAR.iter().map(|(prop, _)| prop)).chain(LFO_TARGETS.iter().map(|t| &t.prop));
    for prop in knobs.chain(generation).chain(groovy).chain([&GENERATION_DENSITY]).chain(&LOOP_PROPS) {
        let range = Track::value_range(prop.key);
        // The decay's is that of a sample's (`kit::edit`), not the track's.
        assert!(range == Some((prop.min, prop.max)) || prop.key == DECAY_KEY, "{}: {range:?}", prop.key);
    }
}

#[test]
fn the_length_knob_sets_what_the_model_plays_and_its_lane_keeps_its_scale() {
    let area = Rect::new(0, 0, note_strip_width(Scale::ONE), note_strip_height(Scale::ONE));
    let long = Note { length_steps: 64.0, ..Note::default() };
    let mut places = Vec::new();
    for note in [Note::default(), long] {
        let items = note_editor(&note_view(Some(note.clone()), 3), area, Scale::ONE);
        assert_put(&mut places, &items, &format!("length {}", note.length_steps));
        let knob = items.iter().find(|item| item.id == Some(Id::NoteKnob(LENGTH_KEY))).map(|item| &item.kind);
        let Some(Kind::Value { spec, value, text, .. }) = knob else { panic!("length knob") };
        assert_eq!((spec.min, spec.max), (MIN_EDIT_LENGTH_STEPS, MAX_LENGTH_STEPS));
        assert_eq!(*value, note.length_steps, "a long note is shown as it is, not cut");
        assert_eq!(*text, num::text(note.length_steps));
        assert!(spec.fraction(note.length_steps) < 1.0, "{} inside the arc", note.length_steps);
        // Logarithmic: one step is a sixth of the arc, not a thousandth.
        assert!((spec.fraction(1.0) - 1.0 / 6.0).abs() < 1e-9);
        assert_eq!(spec.typed(MAX_LENGTH_STEPS * 2.0), MAX_LENGTH_STEPS, "typed, held at the model's limit");
        assert_eq!(spec.typed(300.0), 300.0, "typed past the lane");
    }
    let lane = LANES.iter().position(|(key, _)| *key == LENGTH_KEY).and_then(lane_prop).unwrap();
    assert_eq!((lane.min, lane.max), (MIN_EDIT_LENGTH_STEPS, MAX_LENGTH_LANE_STEPS));
    let velocity = LANES.iter().position(|(key, _)| *key == "velocity").and_then(lane_prop).unwrap();
    assert!(std::ptr::eq(velocity, note_prop("velocity").unwrap()), "the other lanes are the editor's settings");
}

#[test]
fn the_fx_tab_shows_every_effect_and_moves_nothing_when_one_goes_on() {
    let area = BESIDE;
    let state = EditorState { tab: EditorTab::Fx, ..EditorState::default() };
    let off = Track { name: "KICK".into(), filter_type: FilterType::Allpass, ..Track::default() };
    let on = Track {
        name: "KICK".into(),
        reverb_mix: 0.5,
        reverb_type: ReverbType::Room,
        delay_mix: 0.5,
        delay_type: DelayType::Slap,
        saturation_drive: 0.5,
        saturation_type: SaturationType::Fold,
        saturation_tone: -0.25,
        saturation_split_hz: 1_000.0,
        saturation_output_db: -12.0,
        comp_mix: 1.0,
        duck_amount: 0.5,
        sidechain_source: "SNARE".into(),
        filter_type: FilterType::Lowpass,
        eq_mid_db: -3.0,
        ..Track::default()
    };
    let mut places = Vec::new();
    for (track, lit) in [(&off, false), (&on, true)] {
        let (items, bottom) = editor_and_bottom(&view(track), &state, area);
        assert_put(&mut places, &items, &format!("effects on {lit}"));
        for i in (0..).take(FX_DEFS.len()) {
            let power = items.iter().find(|item| item.id == Some(Id::FxPower(i))).map(|item| &item.kind);
            assert!(matches!(power, Some(Kind::Led { on }) if *on == lit), "effect {i} on {lit}");
        }
        // An effect's type on its cartridge's screen, lit with the effect.
        for key in ["reverbType", "delayType", "saturationType", "filterType"] {
            let screen = items.iter().find(|item| item.id == Some(Id::TrackSelect(key))).map(|item| &item.kind);
            assert!(matches!(screen, Some(Kind::Screen { lit: l, .. }) if *l == lit), "{key} lit {lit}");
            for step in [Step::Previous, Step::Next] {
                assert!(items.iter().any(|item| item.id == Some(Id::TrackSelectStep(key, step))), "{key} {step:?}");
            }
        }
        // The filter's slope: a two-state button, 12 dB lit.
        let slope = items.iter().find(|item| item.id == Some(Id::TrackSelect("filterSlope"))).map(|item| &item.kind);
        assert!(matches!(slope, Some(Kind::TwoState { selected: 0, .. })), "{slope:?}");
        // Every effect value is a knob of the knob bar's size, under the tab.
        let knobs = items.iter().filter(|item| matches!(item.id, Some(Id::Fx(_))));
        for item in knobs {
            assert_eq!(item.rect.h, knob_row_h(Scale::ONE), "{:?}", item.id);
            assert!(item.rect.bottom() <= bottom, "{:?}", item.id);
        }
    }
}

#[test]
fn the_lfo_tab_lists_the_lfos_that_are_on_and_holds_them_all() {
    let area = BESIDE;
    let lfo = json::parse(r#"{"type":"square","sync":"1/8","min":0.2,"max":0.8,"phase":0}"#).unwrap();
    let mut track = Track { name: "KICK".into(), pan: 0.5, ..Track::default() };
    let state = EditorState { tab: EditorTab::Lfo, ..EditorState::default() };
    let listed = |track: &Track| -> (Vec<u8>, Vec<Item>, i32) {
        let (items, bottom) = editor_and_bottom(&view(track), &state, area);
        let of = |item: &Item| if let Some(Id::LfoEdit(i)) = item.id { Some(i) } else { None };
        (items.iter().filter_map(of).collect(), items, bottom)
    };
    let (none, items, _) = listed(&track);
    assert!(none.is_empty() && has(&items, Id::LfoAdd));
    let says = |items: &[Item], wanted: &str| {
        items.iter().any(|item| matches!(&item.kind, Kind::Text { text, .. } if text == wanted))
    };
    assert!(says(&items, "No LFO on this track"));
    for target in &LFO_TARGETS {
        track.set_field(target.lfo_key, &lfo);
    }
    let (all, items, bottom) = listed(&track);
    assert_eq!(all, (0..11).collect::<Vec<u8>>());
    assert!(says(&items, "11 LFOs on this track"));
    // The volume's in its place, the pan's added to the track's own, up to its end.
    assert!(says(&items, "20 % – 80 %") && says(&items, "R 70 – R 100"));
    for item in items.iter().filter(|item| matches!(item.id, Some(Id::LfoEdit(_) | Id::LfoPower(_)))) {
        assert!(item.rect.bottom() <= bottom && item.rect.right() <= area.right(), "{:?}", item.id);
    }
}

#[test]
fn no_control_moves_whatever_the_tab_and_the_settings() {
    let area = BESIDE;
    let lfo = json::parse(r#"{"freq":1.5,"min":20,"max":19999.5}"#).unwrap();
    let mut places = Vec::new();
    let mut bottoms = Vec::new();
    for (name, compose, sample) in [("KICK", true, true), ("KICK", false, false), ("BASS", false, true)] {
        for (auto, slap, with_lfo) in (0..8).map(|bits: u8| (bits & 1 == 1, bits & 2 == 2, bits & 4 == 4)) {
            let track = Track {
                name: name.into(),
                auto_mode: auto,
                delay_type: if slap { DelayType::Slap } else { DelayType::Tape },
                filter_cutoff_lfo: with_lfo.then(|| lfo.as_object().cloned()).flatten(),
                ..Track::default()
            };
            let mut view = view(&track);
            if !compose {
                view.compose = None;
            }
            if !sample {
                view.sample = None;
            }
            let states = every_tab().flat_map(|state| {
                [None, Some("autoMode")].map(|selected_prop| EditorState { selected_prop, ..state.clone() })
            });
            for state in states {
                let (items, bottom) = editor_and_bottom(&view, &state, area);
                let shown = format!("{name} auto {auto} slap {slap} lfo {with_lfo} compose {compose} {state:?}");
                assert_put(&mut places, &items, &shown);
                // Nothing under the track editor's tab moves either (its
                // card runs down to the editor's bottom).
                let content = (items.iter())
                    .filter(|i| i.rect.y > area.y + 120 && !matches!(i.kind, Kind::Card))
                    .map(|i| i.rect.bottom());
                assert!(content.max().is_some_and(|y| y <= bottom), "{shown}");
                bottoms.push(bottom);
            }
        }
    }
    // The note editor starts at one y whatever the tab: under the tallest, and no lower.
    assert!(bottoms.windows(2).all(|w| w[0] == w[1]));
    let tallest = places.iter().map(|(_, _, r)| r.bottom()).max().unwrap();
    assert!(bottoms[0] - tallest < row_h(Scale::ONE) + 2, "{} under {tallest}", bottoms[0]);

    let mut places = Vec::new();
    for note in [Some(Note::default()), None] {
        for range in [0, 2] {
            let items = note_editor(&note_view(note.clone(), range), Rect::new(700, 400, 900, 90), Scale::ONE);
            assert_put(&mut places, &items, &format!("range {range}"));
        }
    }
}
