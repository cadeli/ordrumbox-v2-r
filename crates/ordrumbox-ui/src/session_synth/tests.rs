
use super::*;
use crate::synth_fields;
use crate::synths::merged_synths;
use ordrumbox_core::Library;
use ordrumbox_core::json::Object;
use ordrumbox_engine::SynthPresets;
use ordrumbox_logic::block::StepAt;

use crate::test_support::{SIZE, click};

fn session() -> Session {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"b"}]}]}"#)
            .unwrap();
    let mut s = Session::for_tests(library);
    s.set_asset_synths(
        SynthPresets::from_json(&ordrumbox_core::json::parse(r#"{"b":{"vco1":{"gain":0.5}},"a":{}}"#).unwrap())
            .unwrap(),
    );
    s.set_size(SIZE);
    s
}

fn item(s: &Session, pick: impl Fn(&Item) -> bool) -> Item {
    let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
    layout.items.into_iter().find(|i| pick(i)).expect("an item")
}

/// The draft of the preset open in the synth editor.
fn draft(s: &Session) -> &Object {
    s.synth_editor.draft().expect("the synth editor is open").1
}

/// Where `field` is among the synth editor's fields.
fn field_index(s: &Session, field: &str) -> u16 {
    let fields = synth_fields::all_fields(draft(s));
    u16::try_from(fields.iter().position(|f| f == field).expect(field)).expect("few fields")
}

#[test]
fn opens_on_the_track_preset_and_edits_it() {
    let mut s = session();
    s.toggle_synth();
    assert_eq!(s.synth_editor.key(), Some("b"));
    // VCO2's wave, two clicks on its ▲: VCO2 switches on (gain 0.5), the preset follows.
    let wave = field_index(&s, "vco2.wave");
    let spin = item(&s, |i| i.id == Some(Id::SynthField(wave)));
    assert!(matches!(spin.kind, Kind::Spin { selected: 0, .. }), "{:?}", spin.kind);
    let up = crate::panel::spin_parts(spin.rect, Scale::ONE)[2];
    let (x, y) = up.center();
    click(&mut s, x, y);
    click(&mut s, x, y);
    let preset = s.synths.presets().get("b").unwrap();
    assert_eq!(model::get(preset.as_object().unwrap(), "vco2.wave"), Some(&Value::from("sawtooth")));
    assert_eq!(model::number(preset.as_object().unwrap(), "vco2.gain"), Some(0.5));
    assert!(s.saving.library.is_pending(), "saved with the library");
    // A knob: VCO1's gain, with the wheel.
    let fi = field_index(&s, "vco1.gain");
    let knob = item(&s, |i| i.id == Some(Id::SynthField(fi)));
    let (x, y) = knob.rect.center();
    s.wheel(SIZE, x, y, 2, false, false);
    assert_eq!(model::number(s.synths.presets().get("b").unwrap().as_object().unwrap(), "vco1.gain"), Some(0.52));
    // Its right-click menu says which knob it is.
    s.mouse_down(SIZE, x, y, crate::ui_input::Button::Right, false);
    let title = s.chrome.widgets.dropdown().and_then(|menu| menu.title().map(str::to_owned));
    assert_eq!(title, Some(s.synth_field_tip(fi).unwrap()[0].clone()));
    s.chrome.close_popups();
    // Revert: as it was.
    s.synth_button(SynthButton::Revert);
    assert_eq!(s.synths.presets().get("b").unwrap().to_json(), r#"{"vco1":{"gain":0.5}}"#);
    assert_eq!(model::number(draft(&s), "vco2.gain"), Some(0.0));
}

#[test]
fn a_preset_that_is_not_an_object_is_not_opened() {
    let mut s = session();
    s.set_asset_synths(
        SynthPresets::from_json(&ordrumbox_core::json::parse(r#"{"b":{"vco1":{"gain":0.5}},"x":5}"#).unwrap()).unwrap(),
    );
    s.load_synth("b");
    s.load_synth("x");
    assert_eq!(s.synth_editor.key(), Some("b"), "the preset open stays");
    assert_eq!(s.message, r#"synth preset "x" is not an object: not opened"#);
}

#[test]
fn a_value_that_is_not_a_number_changes_nothing() {
    let mut s = session();
    s.toggle_synth();
    let fi = field_index(&s, "vco1.gain");
    s.synth_value(fi, f64::NAN);
    assert_eq!(model::number(draft(&s), "vco1.gain"), Some(0.5));
}

#[test]
fn the_cards_stay_put_when_the_track_editor_is_toggled() {
    let mut s = session();
    s.toggle_synth();
    let rects = |s: &Session| {
        let (built, _) = s.synth_built(SIZE).expect("the editor");
        built.items.into_iter().map(|i| (i.id, i.rect)).collect::<Vec<_>>()
    };
    let before = rects(&s);
    let shown = s.is_track_editor_shown();
    s.toggle_track_editor();
    assert_ne!(s.is_track_editor_shown(), shown);
    assert_eq!(rects(&s), before);
}

#[test]
fn every_card_fits_the_smallest_window() {
    let mut s = session();
    s.toggle_synth();
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let (w, h) = crate::view::min_window_size(scale, crate::view::Shown::all());
        s.set_size((w, h, scale));
        let (built, layout) = s.synth_built((w, h, scale)).expect("the editor");
        let (bottom, right) = (layout.area.bottom(), layout.area.right());
        for group in model::groups(draft(&s)) {
            assert!(built.cards.iter().any(|c| c.group == group), "scale {scale}: {group} shown");
        }
        for card in &built.cards {
            let (end, side) = (card.rect.bottom(), card.rect.right());
            let at = format!("scale {scale}: {} ends at {end}, {side}", card.group);
            assert!(end <= bottom && side <= right, "{at}");
        }
        let last = built.items.iter().rfind(|i| matches!(i.id, Some(Id::SynthButton(_)))).expect("the buttons");
        assert!(last.rect.right() <= w, "the bar fits");
    }
}

#[test]
fn a_switch_absent_is_off() {
    let mut s = session();
    s.toggle_synth();
    let preset = |s: &Session| s.synths.presets().get("b").unwrap().as_object().unwrap().clone();
    let fi = field_index(&s, "lfo.retrigger");
    assert_eq!(model::get(&preset(&s), "lfo.retrigger"), None);
    s.synth_activate(Id::SynthField(fi));
    assert_eq!(model::get(&preset(&s), "lfo.retrigger"), Some(&Value::Bool(true)));
}

#[test]
fn the_sub_card_sets_the_octave_and_sends_the_sub_past_the_filter() {
    let mut s = session();
    s.toggle_synth();
    let octave = field_index(&s, "sub.octave");
    let spin = item(&s, |i| i.id == Some(Id::SynthField(octave)));
    let Kind::Spin { values, selected, .. } = &spin.kind else { panic!("{:?}", spin.kind) };
    assert_eq!(values[*selected], "-1", "the octave it plays while unset");
    let (x, y) = crate::panel::spin_parts(spin.rect, Scale::ONE)[2].center();
    click(&mut s, x, y);
    let direct = field_index(&s, "sub.direct");
    s.synth_activate(Id::SynthField(direct));
    let preset = s.synths.presets().get("b").unwrap().as_object().unwrap().clone();
    assert_eq!(model::get(&preset, "sub.octave"), Some(&Value::from(0.0)), "a number, as a preset holds it");
    assert_eq!(model::get(&preset, "sub.direct"), Some(&Value::Bool(true)));
}

#[test]
fn the_lfo_sync_is_a_spin_wide_enough_for_its_longest_option() {
    let mut s = session();
    s.toggle_synth();
    for lfo in ["lfo", "lfo2"] {
        let fi = field_index(&s, &format!("{lfo}.sync"));
        let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        let Kind::Spin { labels, selected: 0, .. } = &spin.kind else { panic!("{lfo}: {:?}", spin.kind) };
        assert_eq!(labels[0], "free");
        let screen = crate::panel::spin_parts(spin.rect, Scale::ONE)[1];
        assert!(crate::canvas::text_width("1/16T", Scale::ONE) <= screen.w - 2, "{lfo}: {screen:?}");
    }
    // Three clicks up: the fourth option, as the preset writes it.
    let fi = field_index(&s, "lfo2.sync");
    let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
    let (x, y) = crate::panel::spin_parts(spin.rect, Scale::ONE)[2].center();
    for _ in 0..3 {
        click(&mut s, x, y);
    }
    let preset = s.synths.presets().get("b").unwrap();
    assert_eq!(model::get(preset.as_object().unwrap(), "lfo2.sync"), Some(&Value::from("1/4")));
}

#[test]
fn an_lfo_wave_is_a_spin_that_draws_it() {
    let mut s = session();
    s.toggle_synth();
    let fi = field_index(&s, "lfo.wave");
    let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
    assert!(matches!(&spin.kind, Kind::Spin { selected: 0, curve, .. } if !curve.is_empty()), "{:?}", spin.kind);
    let up = crate::panel::spin_parts(spin.rect, Scale::ONE)[2];
    let (x, y) = up.center();
    click(&mut s, x, y);
    let preset = s.synths.presets().get("b").unwrap();
    assert_eq!(model::get(preset.as_object().unwrap(), "lfo.wave"), Some(&Value::from("triangle")));
}

#[test]
fn the_filter_slope_is_a_spin() {
    let mut s = session();
    s.toggle_synth();
    let fi = field_index(&s, "filter.slope");
    let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
    assert!(matches!(spin.kind, Kind::Spin { selected: 0, .. }), "{:?}", spin.kind);
    // Its ▲: 24 dB, written as a number; ▲ again goes no further.
    let up = crate::panel::spin_parts(spin.rect, Scale::ONE)[2];
    let (x, y) = up.center();
    click(&mut s, x, y);
    click(&mut s, x, y);
    let preset = s.synths.presets().get("b").unwrap();
    assert_eq!(model::number(preset.as_object().unwrap(), "filter.slope"), Some(24.0));
    let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
    assert!(matches!(spin.kind, Kind::Spin { selected: 1, .. }));
}

#[test]
fn a_sample_track_is_told_so_and_put_on_the_preset_shown() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"},{"name":"BASS","useSynth":true,"synthPreset":"b"}]}]}"#,
    )
    .unwrap();
    let mut s = session();
    s.editor = ordrumbox_logic::editor::Editor::new(library);
    s.selection.cursor = Some(StepAt::FIRST);
    s.toggle_synth();
    assert_eq!(s.synth_editor.key(), Some("a"), "the first preset");
    assert_eq!(s.message, "KICK plays a sample: \"a\" shown, USE ON KICK to play it");
    let text = |s: &Session| {
        let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
        layout.items.iter().find_map(|i| match &i.kind {
            Kind::Text { text, .. } if text.starts_with("KICK plays") => Some(text.clone()),
            _ => None,
        })
    };
    assert_eq!(text(&s).as_deref(), Some("KICK plays a sample"));
    let text_x = |s: &Session| {
        let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
        layout
            .items
            .iter()
            .find(|i| matches!(&i.kind, Kind::Text { text, .. } if text.starts_with("KICK plays")))
            .map(|i| i.rect.x)
    };
    let shown_x = text_x(&s);
    let button = item(&s, |i| i.id == Some(Id::SynthButton(SynthButton::Use)));
    let (x, y) = button.rect.center();
    click(&mut s, x, y);
    let track = s.track(0).unwrap();
    assert!(track.use_synth && track.synth_preset.as_deref() == Some("a"));
    assert_eq!(s.message, "KICK plays \"a\"");
    assert_eq!(text(&s).as_deref(), Some("KICK plays this preset"));
    let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
    assert!(!layout.items.iter().any(|i| i.id == Some(Id::SynthButton(SynthButton::Use))));
    // The button's place is kept, greyed out: the text stays under the mouse.
    assert!(layout.items.iter().any(|i| i.rect == button.rect && matches!(i.kind, Kind::Disabled { .. })));
    assert_eq!(text_x(&s), shown_x);
    // Another preset picked: the track still plays its own.
    s.synth_select(Id::SynthPreset, "b");
    assert_eq!(text(&s).as_deref(), Some("KICK plays synth \"a\""));
    // One undo step: back on its sample.
    s.undo();
    assert!(!s.track(0).unwrap().use_synth);
}

#[test]
fn preset_bar() {
    let mut s = session();
    s.toggle_synth();
    s.synth_button(SynthButton::New);
    assert_eq!(s.synth_editor.key(), Some("new_preset"));
    s.synth_button(SynthButton::Duplicate);
    assert_eq!(s.synth_keys(), ["a", "b", "new_preset", "new_preset_copy"]);
    // Deleted at once, as an undo step: no confirmation.
    s.synth_button(SynthButton::Delete);
    assert!(!s.overlay_open());
    assert_eq!(s.synth_keys(), ["a", "b", "new_preset"]);
    assert_eq!(s.synth_editor.key(), Some("new_preset"));
    s.undo();
    assert_eq!(s.synth_keys(), ["a", "b", "new_preset", "new_preset_copy"]);
    // A second copy beside the first, never over it.
    s.load_synth("new_preset");
    s.synth_button(SynthButton::Duplicate);
    assert_eq!(s.synth_keys(), ["a", "b", "new_preset", "new_preset_copy", "new_preset_copy_1"]);
    // The power button of the envelope.
    let groups = model::groups(draft(&s));
    let env = u8::try_from(groups.iter().position(|g| g == "envelope").unwrap()).unwrap();
    s.synth_activate(Id::SynthPower(env));
    assert!(model::bypassed(draft(&s), "envelope"));
    s.toggle_synth();
    assert!(s.synth_editor.key().is_none() && s.workspace == Workspace::Grid);
}

#[test]
fn preset_edits_are_undone_and_saved_with_the_library() {
    let mut s = session();
    s.toggle_synth();
    let gain = |s: &Session| model::number(s.synths.presets().get("b").unwrap().as_object().unwrap(), "vco1.gain");
    let revision = s.library_revision();
    let fi = field_index(&s, "vco1.gain");
    s.synth_value(fi, 0.3);
    assert_eq!(gain(&s), Some(0.3));
    assert_ne!(s.library_revision(), revision, "a library edit, saved with it");
    assert!(s.library_text().contains("\"synthPresets\""));
    // Undo: as the assets hold it, the editor showing it.
    s.undo();
    assert_eq!(gain(&s), Some(0.5));
    assert_eq!(model::number(draft(&s), "vco1.gain"), Some(0.5));
    assert_eq!(s.editor.library().synths, None, "nothing of its own");
    s.redo();
    assert_eq!(gain(&s), Some(0.3));

    // An asset's preset deleted stays deleted: saved as null.
    s.remove_synth("a");
    assert_eq!(s.synth_keys(), ["b"]);
    let (library, _) = Library::parse(&s.library_text()).unwrap();
    let own = library.synths.clone().unwrap();
    assert!(own.get("a").is_some_and(Value::is_null));
    assert_eq!(merged_synths(Some(&own), s.synths.assets()).keys(), ["b"]);
    s.undo();
    assert_eq!(s.synth_keys(), ["a", "b"]);
}
