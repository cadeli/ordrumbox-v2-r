//! Every view drawn, flat and in the cartoon look: each shows what is
//! edited in it, and nothing else than what changed changes the picture.

use super::super::Session;
use super::super::session_types::MainEditor;
use super::{WINDOW, demo_session, run};
use crate::canvas::Canvas;
use crate::command::Command;
use crate::frame;
use crate::overlay_key::OverlayKey;
use crate::panel::Id;
use crate::test_support::factory_synths;
use crate::theme;
use crate::view::Spot;
use ordrumbox_core::{Library, Switch};

const LIBRARY: &str = r#"{"patterns":[{"id":"b1","name":"beat","bpm":120,"tracks":[
        {"name":"KICK","notes":[{"beat":0},{"beat":2}]},{"name":"SNARE","notes":[{"beat":1}]},{"name":"CHH"}]}],
    "songs":[{"id":"s1","name":"song","clips":[{"pattern":"b1","startMeasure":0,"measureCount":4}],
        "automations":[{"instrument":"KICK","target":"volume","points":[{"step":0,"value":0.5},{"step":32,"value":0.9}]}]}]}"#;

/// The main editor's part of the window, drawn as the session is: without
/// the toasts, which a frame of the window notes first, and the footer's message.
fn picture(s: &mut Session) -> Vec<u32> {
    let (width, height, scale) = WINDOW;
    let mut pixels = vec![0; (width * height) as usize];
    s.set_size(WINDOW);
    s.draw(&mut Canvas::new(&mut pixels, width as usize, height as usize), scale);
    let body = s.body(WINDOW);
    let rows =
        pixels.chunks_exact(width as usize).take(body.main_bottom as usize).skip(frame::body_top(scale) as usize);
    rows.flat_map(|row| &row[..body.main_w as usize]).copied().collect()
}

/// A session on [`LIBRARY`] with sound, drawn in colour scheme `scheme`.
fn session(name: &str, scheme: usize) -> (Session, ordrumbox_engine::AudioSide) {
    // Nothing is written there: no kit is changed.
    let (mut s, audio) = demo_session(&std::env::temp_dir().join(name));
    let (library, report) = Library::parse(LIBRARY).unwrap();
    assert!(report.issues.is_empty() && !library.songs[0].automations.is_empty(), "{:?}", report.issues);
    s.put_library(library, "the test's library");
    s.set_asset_synths(factory_synths());
    s.chrome.color_scheme = scheme;
    (s, audio)
}

/// The numbers of a flat scheme and of the cartoon one.
fn schemes() -> [usize; 2] {
    let number =
        |look| (1..).filter(|&n| theme::set_scheme(n)).find(|_| theme::look() == look).expect("a scheme of each look");
    [number(theme::Look::Flat), number(theme::Look::Cartoon)]
}

/// A view: what opens it, which editor it then is, and an edit it shows.
struct Case {
    open: fn(&mut Session),
    editor: MainEditor,
    edit: fn(&mut Session),
}

const CASES: [Case; 12] = [
    Case { open: |_| {}, editor: MainEditor::Grid, edit: |s| s.switch_track(0, Switch::Mute) },
    Case { open: |s| s.run(Command::Orbit), editor: MainEditor::Orbit, edit: |s| s.switch_track(0, Switch::Mute) },
    Case { open: |s| s.run(Command::Stage), editor: MainEditor::Stage, edit: |s| s.stage_nudge((-1.0, 0.0)) },
    Case { open: |s| s.run(Command::Jam), editor: MainEditor::Stage, edit: |s| s.switch_track(0, Switch::Mute) },
    Case { open: |s| s.run(Command::Pedals), editor: MainEditor::Stage, edit: |s| s.activate(Id::FxPower(0)) },
    Case { open: |s| s.run(Command::Mixer), editor: MainEditor::Mixer, edit: |s| s.switch_track(0, Switch::Solo) },
    Case {
        open: |s| s.run(Command::PianoRoll),
        editor: MainEditor::PianoRoll,
        edit: |s| {
            s.roll_add(0, 4, 40);
        },
    },
    Case { open: |s| s.run(Command::SongView), editor: MainEditor::Song, edit: |s| s.select_clip(0) },
    Case { open: |s| s.run(Command::KitEditor), editor: MainEditor::Kit, edit: |s| s.kit_select(1) },
    Case { open: |s| s.run(Command::TryOtherSounds), editor: MainEditor::Kit, edit: |s| s.sound_map_track(1) },
    Case { open: |s| s.run(Command::SynthEditor), editor: MainEditor::Synth, edit: |s| s.load_synth("SNARE_SYNTH") },
    Case {
        open: |s| {
            s.run(Command::SynthEditor);
            s.toggle_breed();
        },
        editor: MainEditor::Synth,
        edit: |s| s.load_synth("SNARE_SYNTH"),
    },
];

#[test]
fn every_view_shows_what_is_edited_in_it_in_both_looks() {
    let mut pictures = Vec::new();
    for scheme in schemes() {
        for (i, Case { open, editor, edit }) in CASES.iter().enumerate() {
            let (mut s, _audio) = session("view-draws", scheme);
            s.click(Spot::Name(0));
            open(&mut s);
            assert_eq!(s.main_editor(), *editor, "view {i}");
            let before = picture(&mut s);
            assert!(before == picture(&mut s), "view {i}, scheme {scheme}: the same state, another picture");
            edit(&mut s);
            assert!(before != picture(&mut s), "view {i}, scheme {scheme}: the edit does not show");
            assert!(!pictures.contains(&before), "view {i}, scheme {scheme}: drawn as another view or look");
            pictures.push(before);
        }
    }
}

#[test]
fn the_views_follow_the_music() {
    for scheme in schemes() {
        for command in [Command::Orbit, Command::Stage, Command::PianoRoll, Command::SongView, Command::Mixer] {
            let (mut s, mut audio) = session("view-music", scheme);
            s.run(command);
            s.run(if command == Command::SongView { Command::PlaySong } else { Command::PlayPattern });
            run(&mut s, &mut audio, 1000);
            s.update_view(WINDOW, std::time::Instant::now());
            let first = picture(&mut s);
            run(&mut s, &mut audio, 5000);
            s.update_view(WINDOW, std::time::Instant::now());
            assert!(first != picture(&mut s), "{command:?}, scheme {scheme}: still while the music plays");
        }
    }
}

/// The speaker of the pedals, in a picture of the main editor.
fn speaker_picture(s: &mut Session) -> Vec<u32> {
    let speaker = s.pedal_layout(WINDOW).expect("the pedals are open").speaker;
    let (width, top) = (s.body(WINDOW).main_w, frame::body_top(WINDOW.2));
    let pixels = (0..).zip(picture(s));
    pixels.filter(|&(i, _)| speaker.contains(i % width, i / width + top)).map(|(_, pixel)| pixel).collect()
}

/// The pedals have no playhead: what moves is the speaker, with the level of the track edited.
#[test]
fn the_speaker_of_the_pedals_moves_with_its_track_alone() {
    for scheme in schemes() {
        // The kick is heard at once, the closed hi-hat has no note.
        for (track, is_heard) in [(0, true), (2, false)] {
            let (mut s, mut audio) = session("view-pedals", scheme);
            // A click would play the track.
            s.select_track(track);
            s.run(Command::Pedals);
            let still = speaker_picture(&mut s);
            s.run(Command::PlayPattern);
            // The first blocks, while the kick sounds: a sample lasts 400 frames.
            run(&mut s, &mut audio, 300);
            s.update_view(WINDOW, std::time::Instant::now());
            assert_eq!(still != speaker_picture(&mut s), is_heard, "track {track}, scheme {scheme}");
        }
    }
}

#[test]
fn the_menu_search_narrows_as_it_is_typed() {
    for scheme in schemes() {
        let (mut s, _audio) = session("view-search", scheme);
        s.run(Command::SearchMenus);
        assert!(s.overlay_open());
        let all = picture(&mut s);
        for letter in "metro".chars() {
            s.overlay_key(OverlayKey::Letter(letter));
        }
        assert!(all != picture(&mut s), "scheme {scheme}: the list does not follow the text");
        s.overlay_key(OverlayKey::Enter);
        assert!(!s.overlay_open());
        assert_eq!(s.message, "metronome on");
    }
}
