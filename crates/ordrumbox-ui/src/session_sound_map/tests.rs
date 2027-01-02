use std::sync::Arc;

use ordrumbox_core::{Library, Rng, Scales};
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::kit::{BankSample, Kit, KitSample};
use ordrumbox_engine::{Controller, SampleBank, SynthPresets};

use super::*;
use crate::session::session_playback::Playback;
use crate::test_support::{SIZE, click};
use crate::view;
use ordrumbox_system::kits::KitSet;

/// A KICK, a SNARE and a BASS on the synth, with `kit_count` kits of a kick
/// and a snare each, the map open.
fn session(kit_count: usize) -> Session {
    let json = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{"beat":0}]},{"name":"SNARE"},
        {"name":"BASS","useSynth":true}]}]}"#;
    // The first kit's sounds are above zero, the others' under it: told apart by ear.
    let buffer = |level: f32| Arc::new(SampleBuffer::mono(vec![level; 400], 44_100));
    let (first, other) = (buffer(0.5), buffer(-0.5));
    let sample = |k: usize, key: &str| KitSample {
        key: Some(key.into()),
        path: format!("kit{k}/{key}.wav"),
        ..KitSample::default()
    };
    let kits: Vec<Kit> = (0..kit_count)
        .map(|k| Kit {
            name: format!("kit{k}"),
            samples: vec![sample(k, "KICK"), sample(k, "SNARE")],
            ..Kit::default()
        })
        .collect();
    let bank = kits.iter().flat_map(|kit| {
        let buffer = if kit.name == "kit0" { &first } else { &other };
        let bank_sample =
            |s: &KitSample| BankSample { kit: kit.name.clone(), sample: s.clone(), buffer: buffer.clone() };
        kit.samples.iter().map(bank_sample).collect::<Vec<_>>()
    });
    let bank = SampleBank::from_samples(bank.collect());
    let kits = KitSet::new(kits, &bank, None, None, None);
    let mut s = Session::new(Library::parse(json).unwrap().0, kits, Vec::new());
    s.set_size(SIZE);
    s.kits_changed(String::new());
    s.show_sound_map();
    s
}

fn rect(s: &Session, control: MapControl) -> Rect {
    let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
    items.iter().find(|item| item.id == Some(Id::SoundMap(control))).expect("the control").rect
}

fn click_on(s: &mut Session, control: MapControl) {
    let (x, y) = rect(s, control).center();
    click(s, x, y);
}

fn paths(s: &Session) -> Vec<String> {
    s.sound_map().expect("the map").sounds.into_iter().map(|sound| sound.path).collect()
}

#[test]
fn a_sound_clicked_is_the_track_s_and_no_face_moves() {
    let mut s = session(4);
    let before = paths(&s);
    assert_eq!(before.len(), 4, "a kick per kit: {before:?}");
    assert_eq!(s.sound_map().and_then(|map| map.chosen), Some(0));
    click_on(&mut s, MapControl::Sound(2));
    assert_eq!(s.track(0).and_then(|track| track.sample_path.clone()), Some(before[2].clone()));
    assert_eq!((paths(&s), s.sound_map().and_then(|map| map.chosen)), (before, Some(2)));
    s.undo();
    assert_eq!(s.sound_map().and_then(|map| map.chosen), Some(0), "one step");
}

#[test]
fn each_track_has_its_own_sounds() {
    let mut s = session(4);
    click_on(&mut s, MapControl::NextTrack);
    assert_eq!(s.editor_track(), Some(1));
    assert!(paths(&s).iter().all(|path| path.ends_with("SNARE.wav")));
    s.sound_map_track(1);
    assert_eq!(s.sound_map().and_then(|map| map.chosen), None, "a synth is not on the map");
    assert!(paths(&s).is_empty());
    s.sound_map_track(1);
    assert_eq!(s.editor_track(), Some(0), "round the pattern");
}

#[test]
fn more_sounds_than_a_page_are_turned_through() {
    let mut s = session(PAGE + 3);
    let first = paths(&s);
    click_on(&mut s, MapControl::More);
    let second = paths(&s);
    assert_eq!((first.len(), second.len()), (PAGE, 3));
    assert!(second.iter().all(|path| !first.contains(path)));
    // One picked there: still that page. Another track and back: the page of the sound played.
    click_on(&mut s, MapControl::Sound(1));
    assert_eq!(paths(&s), second);
    s.sound_map_track(1);
    assert_eq!(s.sound_map().map(|map| map.page), Some(0));
    s.sound_map_track(-1);
    assert_eq!(paths(&s), second);
    click_on(&mut s, MapControl::More);
    assert_eq!(paths(&s), first, "round again");
}

#[test]
fn a_sound_is_heard_under_the_mouse_and_let_go_with_the_map() {
    let mut s = session(4);
    let (x, y) = rect(&s, MapControl::Sound(3)).center();
    assert!(s.control_hover(SIZE, x, y));
    assert_eq!(s.sound_map_path().as_deref(), Some("kit3/KICK.wav"), "the keyboard plays it");
    assert!(s.is_sound_map_jumping());
    assert!(!s.control_hover(SIZE, x + 1, y), "still on it");
    s.control_hover(SIZE, 0, 0);
    assert_eq!(s.sound_map_path().as_deref(), Some("kit0/KICK.wav"), "the track's");
    s.control_hover(SIZE, x, y);
    s.leave_kit_editor();
    assert!(s.kit_editor_open() && s.sound_map().is_none(), "the table again");
    assert_eq!(s.hovered_sample(), None);
    s.leave_kit_editor();
    assert!(!s.kit_editor_open());
}

#[test]
fn a_sound_under_the_mouse_plays_in_the_pattern_and_edits_nothing() {
    let mut s = session(2);
    let (scales, presets) = (Scales::default(), SynthPresets::default());
    let bank = Arc::new(s.shown_bank().expect("a bank").clone());
    let (controller, mut audio) = Controller::with_rng(44_100.0, bank, scales, presets, Rng::new(1));
    s.playback = Playback::without_output(controller);
    // The first sample heard of the second loop of 4 beats at 120 bpm: a
    // sound tried is in that loop at the latest.
    let mut attack = |s: &mut Session| {
        let (mut left, mut right) = (vec![0.0; 512], vec![0.0; 512]);
        let mut heard: Vec<f32> = Vec::new();
        while heard.len() < 3 * 88_200 {
            s.update();
            audio.render(&mut left, &mut right);
            heard.extend_from_slice(&left);
        }
        // Past the end of a sound the loop's start may cut in two.
        let quiet = 88_200 + heard[88_200..].windows(2000).position(|w| w.iter().all(|x| x.abs() < 1e-3)).unwrap();
        heard[quiet..].iter().copied().find(|x| x.abs() > 1e-2).unwrap_or(0.0)
    };
    let library = s.editor.library().clone();
    let (x, y) = rect(&s, MapControl::Sound(1)).center();
    s.toggle_play();
    assert!(attack(&mut s) > 0.0, "the track's own");
    s.control_hover(SIZE, x, y);
    assert!(attack(&mut s) < 0.0, "the one under the mouse");
    s.control_hover(SIZE, 0, 0);
    assert!(attack(&mut s) > 0.0, "the track's own again");
    assert_eq!(*s.editor.library(), library);
}

#[test]
fn the_table_under_the_map_takes_no_click() {
    let mut s = session(4);
    let layout = s.kit_layout(SIZE);
    assert!(!s.is_kit_table_shown());
    let row = layout.instrument_rect(0).center();
    assert!(!s.kit_wheel(SIZE, row.0, row.1, 1));
    assert!(!s.press_wave_handle(SIZE, layout.envelope_rect().x, layout.envelope_rect().center().1));
}

#[test]
fn the_map_fits_the_smallest_window_and_stays_put() {
    let mut s = session(PAGE + 1);
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let (w, h) = view::min_window_size(scale, view::Shown::all());
        let area = s.kit_layout((w, h, scale)).map_area();
        let rects = |s: &Session| {
            let items = s.sound_map_items(area, scale);
            items.into_iter().filter(|item| item.id.is_some()).map(|item| item.rect).collect::<Vec<_>>()
        };
        let placed = rects(&s);
        assert_eq!(placed.len(), PAGE + 3);
        for (i, one) in placed.iter().enumerate() {
            assert!(area.contains_rect(*one), "{scale}: {i} at {one:?} leaves {area:?}");
            assert!(i >= PAGE || one.w >= 60 * scale, "{scale}: a face of {} px in {area:?}", one.w);
            assert!(!placed[i + 1..].iter().any(|other| one.overlaps(*other)), "{scale}: {i} is covered");
        }
        s.sound_map_activate(MapControl::Sound(5));
        assert_eq!(rects(&s), placed, "{scale}");
    }
}

/// The sound under the mouse on a track another one's solo silences is heard once.
#[test]
fn a_sound_is_heard_while_another_track_is_soloed() {
    for (snare_solo, is_heard) in [(false, true), (true, false)] {
        let mut s = session(2);
        let bank = Arc::new(s.shown_bank().expect("a bank").clone());
        let (controller, mut audio) =
            Controller::with_rng(44_100.0, bank, Scales::default(), SynthPresets::default(), Rng::new(1));
        s.playback = Playback::without_output(controller);
        if snare_solo {
            let solo = [("solo", ordrumbox_core::json::Value::Bool(true))];
            s.update_track(1, &solo, "Solo", ordrumbox_logic::UndoStep::Own);
        }
        s.toggle_play();
        let (mut left, mut right) = (vec![0.0; 512], vec![0.0; 512]);
        for _ in 0..10 {
            s.update();
            audio.render(&mut left, &mut right);
        }
        assert_eq!(s.is_heard_in_pattern(0), is_heard);
        let (x, y) = rect(&s, MapControl::Sound(1)).center();
        s.control_hover(SIZE, x, y);
        let mut peak = 0.0_f32;
        for _ in 0..20 {
            s.update();
            audio.render(&mut left, &mut right);
            peak = left.iter().fold(peak, |peak, x| peak.max(x.abs()));
        }
        assert_eq!(peak > 1e-2, snare_solo, "heard at once, out of the pattern");
    }
}
