
use super::*;
use ordrumbox_engine::kit::edit::SampleField;

use ordrumbox_core::Library;
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::SampleBank;
use ordrumbox_engine::kit::{BankSample, Kit};
use ordrumbox_system::kits::KitSet;

use crate::test_support::{SIZE, click};

/// A session on kit `real`: a KICK and a sample of no known instrument,
/// its kit editor open.
fn session() -> Session {
    let mut s = session_of(&[("KICK", "real/kick.wav"), ("WEIRD", "real/x.wav")]);
    s.toggle_kit_editor();
    s
}

/// A session of a KICK track on kit `real`, of `samples` (instrument, path).
fn session_of(samples: &[(&str, &str)]) -> Session {
    session_with_tracks(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#, samples)
}

/// `session_of` with the tracks of `library` instead of a single KICK.
fn session_with_tracks(library: &str, samples: &[(&str, &str)]) -> Session {
    let (library, _) = Library::parse(library).unwrap();
    let sample = |key: &str, path: &str| KitSample { key: Some(key.into()), path: path.into(), ..Default::default() };
    let samples: Vec<_> = samples.iter().map(|&(key, path)| sample(key, path)).collect();
    let buffer = Arc::new(SampleBuffer::mono(vec![0.25, -0.5, 0.1], 44_100));
    let bank = SampleBank::from_samples(
        samples.iter().map(|s| BankSample { kit: "real".into(), sample: s.clone(), buffer: buffer.clone() }).collect(),
    );
    let kits = vec![Kit { name: "real".into(), samples, ..Kit::default() }];
    let mut s = Session::new(library, KitSet::new(kits, &bank, None, None, None), Vec::new());
    s.set_size(SIZE);
    s.kits_changed("kits loaded".into());
    s
}

/// The middle of the panel item `id`.
fn item_at(s: &Session, id: Id) -> (i32, i32) {
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    let item = layout.items.iter().find(|i| i.id == Some(id)).expect("the item");
    item.rect.center()
}

#[test]
fn the_playback_controls_set_the_samples_start_reverse_and_loop() {
    let mut s = session();
    s.set_value(Id::KitKnob(SampleField::Start), 20.0);
    s.set_value(Id::KitKnob(SampleField::Hold), 50.0);
    s.activate(Id::KitToggle(SampleField::Reverse));
    s.activate(Id::KitToggle(SampleField::Loop));
    let sample = s.kits.sample(0, 0).unwrap();
    assert_eq!((sample.start_ms, sample.hold_ms, sample.reverse, sample.looping), (20.0, 50.0, true, true));
    s.activate(Id::KitToggle(SampleField::Loop));
    assert!(!s.kits.sample(0, 0).unwrap().looping, "a second click turns it off");
    // The track editor's controls act on the same sample.
    s.set_value(Id::SampleKnob(SampleField::Attack), 30.0);
    assert_eq!(s.kits.sample(0, 0).unwrap().attack_ms, Some(30.0));
}

#[test]
fn the_controls_leave_the_envelope_room_at_every_scale() {
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let mut s = session();
        let (w, h) = view::min_window_size(scale, view::Shown::all());
        s.set_size((w, h, scale));
        let room = s.kit_layout((w, h, scale)).envelope_rect().h;
        assert!(room >= 8 * scale, "scale {scale}: {room} px left for the envelope");
    }
}

#[test]
fn opening_the_kit_editor_selects_the_current_track_sound() {
    let library = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"},{"name":"WEIRD"},
            {"name":"X","autoAssign":false,"samplePath":"real/x.wav"},
            {"name":"BASS","useSynth":true},
            {"name":"OTHER","autoAssign":false,"samplePath":"other/x.wav"}]}]}"#;
    let mut s = session_with_tracks(library, &[("KICK", "real/kick.wav"), ("WEIRD", "real/x.wav")]);
    let cursor = |track| ordrumbox_logic::block::StepAt { track, beat: 0, step: 0 };
    // The sound of the cursor's track, not the first row of the table.
    s.selection.cursor = Some(cursor(1));
    s.toggle_kit_editor();
    let shown = s.kit_view(0, &[]).unwrap();
    assert_eq!(s.kit_list(), Some((1, 2)));
    assert_eq!(shown.selected, 1);
    assert_eq!(shown.facts.iter().find(|(label, _)| *label == "File").unwrap().1, "x.wav");
    // A sample set by hand on the track selects the same row.
    s.toggle_kit_editor();
    s.selection.cursor = Some(cursor(2));
    s.toggle_kit_editor();
    assert_eq!(s.kit_list(), Some((1, 2)));
    // No sample of the kit (a synth, a sample of another kit): the first row.
    s.toggle_kit_editor();
    s.selection.cursor = Some(cursor(3));
    s.toggle_kit_editor();
    assert_eq!(s.kit_list(), Some((0, 2)));
    s.toggle_kit_editor();
    s.selection.cursor = Some(cursor(4));
    s.toggle_kit_editor();
    assert_eq!(s.kit_list(), Some((0, 2)));
}

#[test]
fn the_bar_and_the_wheel_scroll_a_long_table() {
    let paths: Vec<String> = (0..40).map(|i| format!("real/s{i}.wav")).collect();
    let samples: Vec<(&str, &str)> = paths.iter().map(|p| ("KICK", p.as_str())).collect();
    let mut s = session_of(&samples);
    s.toggle_kit_editor();
    let layout = s.kit_layout(SIZE);
    let shown = layout.shown();
    assert!(40 > shown);
    assert_eq!(s.kit_first(&layout), 0);
    // The wheel moves the table, not the selection, and stops at the ends.
    let bar = layout.scroll_bar();
    let (x, y) = (bar.x - 40, bar.y + 5);
    assert!(s.kit_wheel(SIZE, x, y, -3));
    assert_eq!((s.kit_first(&layout), s.kit_list()), (3, Some((0, 40))));
    assert!(s.kit_wheel(SIZE, x, y, -1000));
    assert_eq!(s.kit_first(&layout), 40 - shown);
    assert!(s.kit_wheel(SIZE, x, y, 1000));
    // Under an open list, the wheel is the list's.
    let labels: Vec<String> = (0..60).map(|i| format!("line {i}")).collect();
    let list = crate::panel::Dropdown::new(Id::Sample, crate::rect::Rect::new(x, y, 80, 12), labels.clone(), labels, 0);
    s.chrome.widgets.open_dropdown(list);
    assert!(!s.kit_wheel(SIZE, x, y, -3));
    assert!(s.wheel(SIZE, x + 4, y + 20, -3, false, false));
    s.chrome.widgets.dropdown_back();
    assert_eq!(s.kit_first(&layout), 0);
    // The bar held at its foot shows the last rows, at its head the first.
    assert!(s.kit_bar_press(SIZE, bar.x + 1, bar.bottom() - 1));
    assert_eq!(s.kit_first(&layout), 40 - shown);
    assert!(s.kit_bar_to(SIZE, bar.y));
    assert_eq!(s.kit_first(&layout), 0);
    // A click beside the bar is the table's, one on the bar is not.
    s.mouse_up();
    assert!(!s.kit_bar_press(SIZE, x, y));
}

#[test]
fn each_sample_meters_the_loudest_track_playing_it() {
    let library = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"},{"name":"KICK"},{"name":"SNARE"}]}]}"#;
    let mut s = session_with_tracks(library, &[("KICK", "real/kick.wav"), ("WEIRD", "real/x.wav")]);
    s.toggle_kit_editor();
    let view = s.kit_view(0, &[0.25, 0.75, 0.5]).unwrap();
    // The kit has no snare: the SNARE plays the kick too.
    assert_eq!(view.users, [vec!["KICK".to_owned(), "KICK".to_owned(), "SNARE".to_owned()], vec![]]);
    assert_eq!(view.levels, [0.75, 0.0], "the loudest of the three; x.wav played by none");
    // Silent while nothing plays.
    assert_eq!(s.kit_view(0, &[]).unwrap().levels, [0.0, 0.0]);
}

#[test]
fn the_table_names_the_files_and_the_folder() {
    let mut s = session();
    let view = s.kit_view(0, &[]).unwrap();
    assert_eq!(view.samples, ["kick.wav", "x.wav"]);
    assert_eq!(view.folder, "real");
    assert_eq!(view.facts.iter().find(|(label, _)| *label == "File").unwrap().1, "kick.wav");
    // The field's value is the name; its tooltip is the whole path.
    let (x, y) = item_at(&s, Id::KitSampleFile);
    assert!(s.control_hover(SIZE, x, y));
    let (id, _) = s.chrome.control_hover.expect("a tooltip");
    let [title, text] = s.control_tip(id).expect("its text");
    assert_eq!(title, "File");
    assert_eq!(text, "real/kick.wav");
    // A click on the value does nothing.
    let before = s.chrome.widgets.dropdown().is_some() || s.chrome.widgets.entry().is_some();
    click(&mut s, x, y);
    assert_eq!(s.chrome.widgets.dropdown().is_some() || s.chrome.widgets.entry().is_some(), before);
}

#[test]
fn an_instrument_is_picked_by_category_as_a_track_is_renamed() {
    let mut s = session();
    let (x, y) = item_at(&s, Id::KitSampleInstrument(1));
    assert!(click(&mut s, x, y));
    assert_eq!(s.chrome.widgets.dropdown().map(|d| d.id()), Some(Id::KitInstrumentMenu(1)));
    s.pick_labelled("Percussion >");
    s.pick_labelled("COWBELL");
    assert_eq!(s.kits.sample(0, 1).and_then(|i| i.key.as_deref()), Some("COWBELL"));
    assert_eq!(s.kits.sample(0, 0).and_then(|i| i.key.as_deref()), Some("KICK"), "only that sample");
}

#[test]
fn the_sound_tab_picks_the_instrument_by_category_among_the_sampled_ones() {
    let mut s = session_of(&[("KICK", "real/kick.wav"), ("COWBELL", "real/bell.wav"), ("SNARE", "real/sn.wav")]);
    s.selection.cursor = Some(ordrumbox_logic::block::StepAt::FIRST);
    s.editors.tab = crate::panel::EditorTab::Sound;
    let (x, y) = item_at(&s, Id::Instrument);
    assert!(click(&mut s, x, y));
    let menu = s.chrome.widgets.dropdown().expect("a menu");
    assert_eq!(menu.id(), Id::InstrumentMenu);
    assert_eq!(menu.title(), Some("Instrument: KICK"));
    assert!(!menu.labels().contains(&"Toms >".to_owned()), "no tom sampled: {:?}", menu.labels());
    s.pick_labelled("Percussion >");
    let labels = &s.chrome.widgets.dropdown().expect("the submenu").labels();
    assert_eq!(labels, &["COWBELL"], "only the sampled ones");
    s.pick_labelled("COWBELL");
    assert!(s.chrome.widgets.dropdown().is_none());
    assert_eq!(s.pattern().unwrap().tracks[0].sample_path.as_deref(), Some("real/bell.wav"));
}

#[test]
fn the_played_by_column_says_what_it_shows() {
    let mut s = session();
    let (x, y) = item_at(&s, Id::KitPlayedBy);
    assert!(s.control_hover(SIZE, x, y));
    let (id, _) = s.chrome.control_hover.expect("a tooltip");
    let [title, text] = s.control_tip(id).expect("its text");
    assert_eq!(title, "Played by track");
    assert!(text.contains("tracks") && text.contains("pattern"), "{text}");
    // A click on the title does nothing.
    let before = s.chrome.widgets.dropdown().is_some() || s.chrome.widgets.entry().is_some();
    click(&mut s, x, y);
    assert_eq!(s.chrome.widgets.dropdown().is_some() || s.chrome.widgets.entry().is_some(), before);
}

#[test]
fn each_row_guesses_its_instrument_from_its_file_name() {
    let mut s = session();
    s.kit_set_instrument(0, "SNARE");
    let (x, y) = item_at(&s, Id::KitAutoInstrument(0));
    assert!(s.control_hover(SIZE, x, y));
    assert_eq!(
        s.chrome.control_hover.and_then(|(id, _)| s.control_tip(id)).map(|[title, _]| title).as_deref(),
        Some("From name")
    );
    assert!(name_lit(&s, 0), "SNARE is not what kick.wav gives");
    click(&mut s, x, y);
    assert_eq!(s.kits.sample(0, 0).and_then(|k| k.key.as_deref()), Some("KICK"), "kick.wav");
    assert!(!name_lit(&s, 0), "KICK is");
    click(&mut s, x, y);
    assert_eq!(s.message, "already KICK");
    // x.wav names no instrument: the sample keeps its own.
    let (x, y) = item_at(&s, Id::KitAutoInstrument(1));
    click(&mut s, x, y);
    assert_eq!(s.kits.sample(0, 1).and_then(|k| k.key.as_deref()), Some("WEIRD"));
    assert!(s.message.contains("x.wav"), "{}", s.message);
    assert!(!name_lit(&s, 1), "no guess, never lit");
}

/// Whether the NAME button of sample `sample` (the instrument named from the file) is lit.
fn name_lit(s: &Session, sample: usize) -> bool {
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    let item = layout.items.iter().find(|i| i.id == Some(Id::KitAutoInstrument(sample))).expect("the button");
    matches!(item.kind, Kind::Button { on: true, .. })
}

#[test]
fn the_text_entries_open_at_the_mouse() {
    let mut s = session();
    let (x, y) = item_at(&s, Id::KitText(KitText::Description));
    assert!(click(&mut s, x, y));
    let entry = s.chrome.widgets.entry().expect("the entry");
    assert_eq!(entry.id(), Id::KitText(KitText::Description));
    let r = entry.rect(SIZE.0, SIZE.1, SIZE.2);
    assert_eq!((r.x + 12, r.y + 22), (x, y), "its field starts at the mouse");
    // Near the window's edge, it stays inside.
    s.chrome.widgets.pointer = (SIZE.0 - 2, SIZE.1 - 2);
    s.kit_text_entry(KitText::Title);
    let r = s.chrome.widgets.entry().unwrap().rect(SIZE.0, SIZE.1, SIZE.2);
    assert!(r.right() <= SIZE.0 && r.bottom() <= SIZE.1);
}
