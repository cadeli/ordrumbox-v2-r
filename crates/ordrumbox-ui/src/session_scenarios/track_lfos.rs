//! The LFOs of a track: the popup of a knob, the list of the LFO tab, and a
//! tremolo as it is heard.

use super::keys_held::event;
use super::{BEAT_FRAMES, listen, session};
use crate::command::Command;
use crate::panel::{self, EditorTab, Id, Item, Kind, LfoControl};
use crate::rect::Rect;
use crate::session::Session;
use crate::session::session_panel::PanelKey;
use crate::test_support::SIZE;
use crate::ui::Ui;
use crate::ui_input::{Button, Key, Modifiers};
use ordrumbox_core::json::{self, Value};
use ordrumbox_engine::SynthPresets;
use std::time::Instant;

/// The volume's LFO, by its place in `LFO_TARGETS`.
const VOLUME: u8 = 2;

/// A synth that holds its level.
const HELD: &str =
    r#"{"hold":{"vco1":{"wave":"square","gain":1},"env":{"attack":0,"decay":0,"sustain":1,"release":0}}}"#;

fn volume_lfo(s: &Session) -> String {
    s.track(s.editor_track().unwrap())
        .unwrap()
        .volume_lfo
        .clone()
        .map_or_else(String::new, |lfo| Value::Object(lfo).to_json())
}

/// The window at [`SIZE`], its session on `library`.
fn window(library: &str) -> Ui {
    let mut ui = Ui::new(session(library).0);
    ui.set_size(SIZE.0, SIZE.1, SIZE.2);
    ui.session.set_size(SIZE);
    ui
}

fn rect(s: &Session, id: Id) -> Rect {
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    layout.items.iter().rfind(|item| item.id == Some(id)).unwrap_or_else(|| panic!("{id:?} is not shown")).rect
}

fn press(s: &mut Session, id: Id, button: Button) {
    let (x, y) = rect(s, id).center();
    s.mouse_down(SIZE, x, y, button, false);
    s.mouse_up();
}

fn is_open(s: &Session) -> bool {
    s.chrome.widgets.lfo_popup.is_some()
}

/// The buttons lit in the popup.
fn lit(s: &Session) -> Vec<String> {
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    let label = |item: &panel::Item| match &item.kind {
        Kind::Button { label, on: true } => Some(label.clone()),
        _ => None,
    };
    layout.items[layout.over..].iter().filter_map(label).collect()
}

const KICK: &str = r#"{"patterns":[{"name":"p","tracks":[{"name":"HAT"},{"name":"KICK","volume":0.8,"pan":0.5}]}]}"#;

#[test]
fn a_right_click_on_a_knob_types_its_value_or_sets_its_lfo() {
    let mut s = session(KICK).0;
    s.set_size(SIZE);
    s.select_track(1);
    // A number at once, in place of the one shown: right click, 45, Enter.
    press(&mut s, Id::KnobBar("volume"), Button::Right);
    assert!(
        is_open(&s)
            && !rect(&s, Id::LfoPopup(LfoControl::Ground))
                .contains(rect(&s, Id::KnobBar("volume")).center().0, rect(&s, Id::KnobBar("volume")).center().1,),
        "beside its knob"
    );
    for c in "4x5".chars() {
        s.panel_text(c);
    }
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert_eq!((s.track(1).unwrap().volume, is_open(&s)), (0.45, false));
    // Its LFO: a click on a rate turns it on, and the popup stays.
    press(&mut s, Id::KnobBar("volume"), Button::Right);
    press(&mut s, Id::LfoRate(VOLUME, 7), Button::Left);
    assert_eq!(volume_lfo(&s), r#"{"type":"sine","sync":"1/8","min":0,"max":1,"phase":0}"#);
    press(&mut s, Id::LfoWave(VOLUME, 3), Button::Left);
    assert_eq!(lit(&s), ["sqr", "1/8"]);
    assert!(is_open(&s));
    // Its LED turns it off; two undos before are one step each.
    s.undo();
    s.undo();
    assert_eq!(volume_lfo(&s), "", "a step each");
    // A click outside closes it, and does nothing else.
    s.editors.tab = EditorTab::Sound;
    let before = s.editor.library().to_file_text();
    press(&mut s, Id::SynthOn, Button::Left);
    assert!(!is_open(&s));
    assert_eq!(s.editor.library().to_file_text(), before);
}

#[test]
fn the_popup_copies_a_value_and_gives_the_default() {
    let mut s = session(KICK).0;
    s.set_size(SIZE);
    s.select_track(1);
    press(&mut s, Id::KnobBar("volume"), Button::Right);
    press(&mut s, Id::LfoPopup(LfoControl::Copy), Button::Left);
    press(&mut s, Id::LfoPopup(LfoControl::Default), Button::Left);
    assert_eq!(s.track(1).unwrap().volume, ordrumbox_core::Track::default().volume);
    // Another knob: a right click goes from one popup to the other.
    press(&mut s, Id::KnobBar("pan"), Button::Right);
    press(&mut s, Id::LfoPopup(LfoControl::Paste), Button::Left);
    assert_eq!(s.track(1).unwrap().pan, 0.8);
    press(&mut s, Id::LfoPopup(LfoControl::Close), Button::Left);
    assert!(!is_open(&s));
}

#[test]
fn the_popup_opens_from_the_mixer_and_stays_while_it_plays() {
    let mut ui = window(KICK);
    ui.session.run(Command::Mixer);
    press(&mut ui.session, Id::MixerKnob(1, "echoSend"), Button::Right);
    assert_eq!(ui.session.editor_track(), Some(1), "the track of the strip is the one edited");
    ui.key(&event(Key::Space));
    assert!(ui.session.is_playing() && is_open(&ui.session));
    press(&mut ui.session, Id::Transport, Button::Left);
    assert!(!ui.session.is_playing() && is_open(&ui.session));
    // Undo takes back what the popup did, still open.
    press(&mut ui.session, Id::LfoRate(7, 0), Button::Left);
    assert!(ui.session.track(1).unwrap().echo_send_lfo.is_some());
    ui.set_modifiers(Modifiers { control: true, ..Modifiers::default() });
    ui.key(&event(Key::Letter('Z')));
    ui.set_modifiers(Modifiers::default());
    assert!(ui.session.track(1).unwrap().echo_send_lfo.is_none() && is_open(&ui.session));
    // Tab goes round the popup; Enter presses what it is on.
    ui.key(&event(Key::Tab));
    let focus = ui.session.chrome.widgets.focus;
    assert_eq!(focus, Some(Id::LfoPopup(LfoControl::Close)));
    ui.key(&event(Key::Enter));
    assert!(!is_open(&ui.session));
    // Another pattern shown: the popup of the one before is not there.
    press(&mut ui.session, Id::MixerKnob(1, "pan"), Button::Right);
    ui.session.select_track(0);
    ui.session.update_view(SIZE, Instant::now());
    assert!(!is_open(&ui.session));
}

#[test]
fn a_knob_shows_the_range_and_the_value_its_lfo_plays() {
    let (mut s, mut audio) = session(
        r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","pan":0.5,"panLfo":{"sync":"1/1","min":-1,"max":1}}]}]}"#,
    );
    s.run(Command::Mixer);
    s.run(Command::TrackEditor);
    s.set_size(SIZE);
    let items = |s: &Session| s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
    // Added to R 50: from L 50 to the right end, on both knobs of the pan.
    let swings: Vec<(f64, f64)> = (items(&s).iter())
        .filter_map(|item| if let Kind::Swing { from, to, .. } = item.kind { Some((from, to)) } else { None })
        .collect();
    assert_eq!(swings, [(0.25, 1.0); 2]);
    let shown = |s: &Session, id: Id| match &panel::find(&items(s), id).unwrap().kind {
        Kind::Value { text, lfo, .. } => (text.clone(), *lfo),
        other => panic!("{other:?}"),
    };
    // Stopped, it shows its own value, in the LFO's colour and tagged.
    assert_eq!(shown(&s, Id::MixerKnob(0, "pan")), ("R 50".into(), true));
    assert_eq!(tag_count(&items(&s)), 2);
    s.toggle_play();
    listen(&mut s, &mut audio, BEAT_FRAMES / 2, |_, _| {});
    for id in [Id::MixerKnob(0, "pan"), Id::KnobBar("pan")] {
        let (text, is_moved) = shown(&s, id);
        assert!(is_moved && text.starts_with('L'), "{id:?}: {text}");
    }
    // The wheel turns the setting itself, not where the LFO has it.
    let (x, y) = rect(&s, Id::KnobBar("pan")).center();
    s.wheel(SIZE, x, y, 1, false, false);
    assert_eq!(s.track(0).unwrap().pan, 0.51);
}

/// How many LFO tags `items` show.
fn tag_count(items: &[Item]) -> usize {
    items.iter().filter(|item| item.kind == Kind::LfoTag).count()
}

#[test]
fn the_grid_s_volume_is_tagged_inside_its_row_and_moves_nothing() {
    for track_count in [1, 32] {
        let tracks = vec![r#"{"name":"KICK"}"#; track_count].join(",");
        let (mut s, _audio) = session(&format!(r#"{{"patterns":[{{"name":"p","tracks":[{tracks}]}}]}}"#));
        s.set_size(SIZE);
        let items = |s: &Session| s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        let before = items(&s);
        assert_eq!(tag_count(&before), 0);
        s.activate(Id::LfoPower(VOLUME));
        let after = items(&s);
        let place = |items: &[Item]| panel::find(items, Id::TrackVolume(0)).unwrap().rect;
        assert_eq!(place(&before), place(&after));
        let slider = panel::find(&after, Id::TrackVolume(0)).unwrap();
        assert!(matches!(slider.kind, Kind::Value { lfo: true, .. }), "{track_count} tracks");
        // The knob's, and the slider's where its row has the room.
        let grid = s.grid_layout(SIZE).unwrap();
        assert_eq!(tag_count(&after), if track_count == 1 { 2 } else { 1 });
        assert!(grid.lfo_tag_rect(0).is_none_or(|tag| tag.y >= grid.name_rect(0).y));
    }
}

#[test]
fn an_lfo_is_added_from_the_list_and_edited_from_its_row() {
    let mut s = session(KICK).0;
    s.set_size(SIZE);
    s.select_track(1);
    s.editors.tab = EditorTab::Lfo;
    press(&mut s, Id::LfoAdd, Button::Left);
    s.panel_key(SIZE, PanelKey::Down, false, false);
    s.panel_key(SIZE, PanelKey::Down, false, false);
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert!(volume_lfo(&s).contains(r#""sync":"1/1""#) && is_open(&s));
    press(&mut s, Id::LfoPopup(LfoControl::Close), Button::Left);
    press(&mut s, Id::LfoEdit(VOLUME), Button::Left);
    assert!(is_open(&s));
    // Its LED in the list, then in the popup: on again.
    s.panel_key(SIZE, PanelKey::Escape, false, false);
    press(&mut s, Id::LfoPower(VOLUME), Button::Left);
    assert_eq!(volume_lfo(&s), "");
}

#[test]
fn a_synth_track_s_decay_and_a_slap_s_feedback_take_no_lfo() {
    let mut s =
        session(r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"hold","delayType":"slap"}]}]}"#).0;
    s.set_size(SIZE);
    for index in ["decay", "delayFeedback"].map(|key| crate::editors::lfo_index(key).unwrap()) {
        s.open_lfo_popup(index, 0, Rect::default());
        // Greyed out: nothing of the LFO but its LED takes a click.
        let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
        let popup = layout.items[layout.over..].to_vec();
        assert!(popup.iter().any(|item| matches!(item.kind, Kind::Disabled { .. })), "{index}");
        for item in popup.iter().filter(|item| matches!(item.kind, Kind::Disabled { .. })) {
            let (x, y) = item.rect.center();
            s.mouse_down(SIZE, x, y, Button::Left, false);
            s.mouse_up();
        }
        let track = s.track(0).unwrap();
        assert!(track.decay_lfo.is_none() && track.delay_feedback_lfo.is_none(), "{index}");
    }
}

#[test]
fn a_file_s_own_rate_stays_until_another_is_chosen() {
    let mut s = session(
        r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","volumeLfo":{"freq":0.3}},{"name":"HAT","volumeLfo":{"freq":8}}]}]}"#,
    ).0;
    s.set_size(SIZE);
    s.open_lfo_popup(VOLUME, 0, Rect::default());
    assert_eq!(lit(&s), ["sin"], "no rate of the list");
    s.activate(Id::LfoWave(VOLUME, 0));
    assert_eq!(volume_lfo(&s), r#"{"freq":0.3,"type":"sine"}"#, "the wave alone");
    s.activate(Id::LfoRate(VOLUME, 2));
    assert_eq!((lit(&s), volume_lfo(&s).as_str()), (vec!["sin".into(), "4".into()], r#"{"type":"sine","sync":"4/1"}"#));
    // A rate past 2 has always played at 2: a cycle in half a measure.
    s.open_lfo_popup(VOLUME, 1, Rect::default());
    assert_eq!(lit(&s), ["sin", "1/2"]);
}

#[test]
fn a_fast_volume_lfo_is_heard_as_a_tremolo() {
    // A sound held at one level, by the synth: its level goes down and up at every sixteenth.
    let depth = |rate: u8| {
        let (mut s, mut audio) = session(
            r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"hold","notes":[{"beat":0,"lengthSteps":16}]}]}]}"#,
        );
        s.set_asset_synths(SynthPresets::from_json(&json::parse(HELD).unwrap()).unwrap());
        s.activate(Id::LfoRate(VOLUME, rate));
        s.toggle_play();
        let heard = listen(&mut s, &mut audio, 2 * BEAT_FRAMES, |_, _| {});
        // The level of its second beat, 1/64 s at a time.
        let peak = |part: &[f32]| part.iter().fold(0.0, |high: f32, x| high.max(x.abs()));
        let levels: Vec<f32> = heard[BEAT_FRAMES..2 * BEAT_FRAMES].chunks(125).map(peak).collect();
        let high = peak(&levels);
        let swells = levels.windows(2).filter(|pair| pair[0] < high / 2.0 && pair[1] >= high / 2.0).count();
        (swells, levels.iter().copied().fold(high, f32::min) / high)
    };
    for (rate, swells) in [(6, 1), (7, 2), (8, 4)] {
        let (count, low) = depth(rate);
        assert_eq!(count, swells, "rate {rate}: swells in a beat");
        assert!(low < 0.25, "rate {rate}: down to {low}");
    }
}
