//! Scenarios that go through the session: playback, its tempo and song
//! playback (the view decides what plays and at which tempo), and the life
//! of a pattern (built in the grid, saved, reloaded, exported to MIDI and WAV).
//!
//! The session gets a real [`Controller`]; its audio side is rendered here as
//! the audio callback would, with `update` before each callback as the UI does.

use crate::scale::Scale;
use std::path::Path;
use std::sync::Arc;

use ordrumbox_core::json;
use ordrumbox_core::{Library, Rng, Scales};
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::kit::{BankSample, Kit, KitSample};
use ordrumbox_engine::offline::{self, EXPORT_RATE, RenderSetup};
use ordrumbox_engine::{AudioSide, Controller, Mode, Position, SampleBank, SynthPresets};
use ordrumbox_logic::midi::{self, PPQN, smf};

use super::Session;
use super::session_playback::Playback;
use super::session_types::Workspace;
use crate::canvas::Canvas;
use crate::panel::ViewButton;
use crate::play_mode::PlayMode;
use crate::view::Spot;
use ordrumbox_system::kits::KitSet;
use ordrumbox_system::store;

/// The frames of a second.
const RATE: f32 = 8000.0;
/// Frames per audio callback.
const CALLBACK_FRAMES: usize = 256;
/// The frames of a loop of 4 beats at 120 bpm ([`pass_frames`]), and of a beat.
const LOOP_FRAMES: usize = 16_000;
const BEAT_FRAMES: usize = LOOP_FRAMES / 4;
/// A kick on every beat.
const KICKS: &str = r#"{"patterns":[{"name":"p","bpm":120,"tracks":[
    {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2},{"beat":3}]}]}]}"#;

fn bank(rate: u32) -> Arc<SampleBank> {
    let instrument = KitSample {
        key: Some("KICK".into()),
        display_name: "k".into(),
        path: "k".into(),
        decay_ms: Some(100.0),
        ..Default::default()
    };
    let buffer = SampleBuffer::mono(vec![0.5; 400], rate);
    Arc::new(SampleBank::from_samples(vec![BankSample { kit: "x".into(), sample: instrument, buffer: buffer.into() }]))
}

/// A session on `json` with sound.
pub(super) fn session(json: &str) -> (Session, AudioSide) {
    let (library, _) = Library::parse(json).unwrap();
    let mut session = Session::for_tests(library);
    let (controller, audio) =
        Controller::with_rng(RATE, bank(RATE as u32), Scales::default(), SynthPresets::default(), Rng::new(1));
    session.playback = Playback::without_output(controller);
    (session, audio)
}

/// At least `frames` of playback, a callback at a time, the UI's `update`
/// before each, and `before_each` before that, given the frames heard so
/// far; the left channel heard.
fn listen(
    session: &mut Session,
    audio: &mut AudioSide,
    frames: usize,
    mut before_each: impl FnMut(&mut Session, usize),
) -> Vec<f32> {
    let (mut left, mut right) = (vec![0.0; CALLBACK_FRAMES], vec![0.0; CALLBACK_FRAMES]);
    let mut heard = Vec::with_capacity(frames.next_multiple_of(CALLBACK_FRAMES));
    while heard.len() < frames {
        before_each(session, heard.len());
        session.update();
        audio.render(&mut left, &mut right);
        heard.extend_from_slice(&left);
    }
    heard
}

/// `frames` of playback; the energy heard.
fn run(session: &mut Session, audio: &mut AudioSide, frames: usize) -> f64 {
    listen(session, audio, frames, |_, _| {}).iter().map(|&s| f64::from(s).powi(2)).sum()
}

fn position(session: &Session) -> Option<Position> {
    session.playback.controller()?.position()
}

fn mode(session: &Session) -> Mode {
    session.playback.mode().unwrap()
}

/// Frames of `beats` beats at `bpm` (a pass: the pattern, or a song measure).
fn pass_frames(beats: f64, bpm: f64) -> u64 {
    (beats * 60.0 / bpm * f64::from(RATE)).round() as u64
}

fn assert_pass_frames(session: &Session, beats: f64, bpm: f64) {
    let frames = position(session).expect("playing").frames;
    let expected = pass_frames(beats, bpm);
    assert!(frames.abs_diff(expected) <= 1, "{frames} frames a pass, {expected} at {bpm} bpm");
}

#[test]
fn a_loop_of_the_scenarios_is_4_beats_at_120_bpm() {
    assert_eq!(pass_frames(4.0, 120.0), LOOP_FRAMES as u64);
}

const LIBRARY: &str = r#"{"songs":[{"name":"s","bpm":120,"clips":[{"pattern":"p","startMeasure":0,"measureCount":4}]}],
    "patterns":[{"name":"p","bpm":140,"tracks":[{"name":"KICK","notes":[{},{"beat":2}]}]}]}"#;

// ─── playback ───────────────────────────────────────────────────────────────

#[test]
fn space_plays_the_playhead_advances_and_space_stops() {
    let (mut s, mut audio) = session(LIBRARY);
    assert!(!s.is_playing());
    s.toggle_play();
    assert!(s.is_playing());
    assert!(run(&mut s, &mut audio, 1000) > 0.0);
    let first = position(&s).expect("playing");
    run(&mut s, &mut audio, 2000);
    let later = position(&s).expect("playing");
    assert!((later.pass, later.frame) > (first.pass, first.frame), "the playhead advances");
    s.toggle_play();
    assert!(!s.is_playing());
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert_eq!(position(&s), None);
}

#[test]
fn a_click_on_a_grid_cell_sounds_the_note() {
    let (mut s, mut audio) = session(LIBRARY);
    // An empty step: a note is added and heard, while stopped.
    s.click(Spot::Cell { track: 0, beat: 1, step: 0 });
    assert_eq!(s.pattern().unwrap().tracks[0].notes.len(), 3);
    assert!(run(&mut s, &mut audio, 512) > 0.0);
    assert!(!s.is_playing());
    // A note, Shift+clicked: selected and heard, kept.
    run(&mut s, &mut audio, 4000);
    s.select_step_note(0, 0, 0);
    assert_eq!(s.selection.selected, Some((0, 0)));
    assert_eq!(s.pattern().unwrap().tracks[0].notes.len(), 3);
    assert!(run(&mut s, &mut audio, 512) > 0.0);
    // The track name: heard too.
    run(&mut s, &mut audio, 4000);
    s.click(Spot::Name(0));
    assert!(run(&mut s, &mut audio, 512) > 0.0);
}

// ─── the tempo, song playback ───────────────────────────────────────────────

#[test]
fn the_tempo_and_what_plays_follow_the_mode_not_the_view() {
    let (mut s, mut audio) = session(LIBRARY);
    // The pattern mode plays the pattern at its own tempo.
    s.toggle_play();
    run(&mut s, &mut audio, 1000);
    assert_eq!(mode(&s), Mode::Pattern(0));
    assert_pass_frames(&s, 4.0, 140.0);

    // The tempo changed while playing (the header's tempo control).
    s.set_tempo(100.0);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert_pass_frames(&s, 4.0, 100.0);

    // Every view, the song panel too: the same mode, neither the tempo nor the loop restarts.
    let views = [Workspace::Synth, Workspace::PianoRoll, Workspace::Song, Workspace::Mixer, Workspace::Grid];
    for view in views {
        let before = position(&s).expect("playing");
        s.show_view(view.view_button());
        assert_eq!(s.workspace, view);
        run(&mut s, &mut audio, CALLBACK_FRAMES);
        let after = position(&s).expect("playing");
        assert_eq!(mode(&s), Mode::Pattern(0), "{view:?}");
        assert!((after.pass, after.frame) > (before.pass, before.frame), "{view:?}: the loop goes on");
        assert_pass_frames(&s, 4.0, 100.0);
    }

    // The song mode plays the song, from its start, at the song's tempo.
    s.show_mode(PlayMode::Song);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert_eq!((mode(&s), s.workspace), (Mode::Song(0), Workspace::Song));
    assert_eq!(position(&s).expect("playing").pass, 0);
    assert_pass_frames(&s, 4.0, 120.0);
    // ...and goes through it, measure after measure, whatever the view.
    s.show_view(ViewButton::Grid);
    assert!(run(&mut s, &mut audio, 20_000) > 0.0);
    assert_eq!((mode(&s), s.workspace), (Mode::Song(0), Workspace::Grid));
    assert_eq!(position(&s).expect("playing").pass, 1);

    // Back to the pattern mode: the pattern again, in the grid, at the song's tempo.
    s.show_mode(PlayMode::Pattern);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert_eq!((mode(&s), s.workspace), (Mode::Pattern(0), Workspace::Grid));
    assert_pass_frames(&s, 4.0, 120.0);
    assert_eq!(s.tempo(), 120.0);
    s.toggle_play();
}

/// A song of two clips, a then b, one measure each.
const SONG_OF_A_AND_B: &str = r#"{"songs":[{"name":"s","bpm":120,"clips":[
        {"pattern":"a","startMeasure":0,"measureCount":1},
        {"pattern":"b","startMeasure":1,"measureCount":1}]}],
    "patterns":[{"name":"a","tracks":[{"name":"KICK","notes":[{}]}]},
                {"name":"b","tracks":[{"name":"KICK","notes":[{"beat":1}]}]}]}"#;

#[test]
fn in_song_mode_the_grid_and_the_roll_show_the_pattern_playing() {
    let (mut s, mut audio) = session(SONG_OF_A_AND_B);
    let measure = pass_frames(4.0, 120.0) as usize;
    s.show_mode(PlayMode::Song);
    s.show_view(ViewButton::Grid);
    s.toggle_play();
    run(&mut s, &mut audio, measure / 2);
    assert_eq!((mode(&s), s.pattern_index), (Mode::Song(0), 0));
    assert!(s.played_fraction().is_some_and(|f| f > 0.4 && f < 0.6), "the playhead in a");
    run(&mut s, &mut audio, measure);
    assert_eq!(s.pattern_index, 1, "the grid follows the song into b");
    // The piano roll follows it too.
    s.show_view(ViewButton::PianoRoll);
    run(&mut s, &mut audio, measure);
    assert_eq!((s.workspace, s.pattern_index), (Workspace::PianoRoll, 0));
    // The song panel keeps the pattern chosen in it.
    s.show_view(ViewButton::Song);
    run(&mut s, &mut audio, measure);
    assert_eq!(s.pattern_index, 0);
    s.toggle_play();
}

#[test]
fn from_the_song_to_the_pattern_mode_the_pattern_playing_is_shown_and_played() {
    let (mut s, mut audio) = session(SONG_OF_A_AND_B);
    let measure = pass_frames(4.0, 120.0) as usize;
    s.switch_mode(PlayMode::Song);
    s.toggle_play();
    run(&mut s, &mut audio, measure + measure / 2);
    assert_eq!((mode(&s), s.pattern_index), (Mode::Song(0), 0), "the song panel keeps its pattern");
    s.switch_mode(PlayMode::Pattern);
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    assert_eq!((mode(&s), s.pattern_index, s.workspace), (Mode::Pattern(1), 1, Workspace::Grid));
    s.toggle_play();
    // Stopped, the pattern shown stays.
    s.switch_mode(PlayMode::Song);
    s.switch_mode(PlayMode::Pattern);
    assert_eq!(s.pattern_index, 1);
}

#[test]
fn a_pattern_chosen_while_playing_waits_for_the_loop_to_end_and_says_so() {
    let (mut s, mut audio) = session(
        r#"{"patterns":[{"name":"a","bpm":120,"tracks":[{"name":"KICK","notes":[{}]}]},
                        {"name":"b","bpm":120,"tracks":[{"name":"KICK","notes":[{"beat":1}]}]}]}"#,
    );
    let pass = pass_frames(4.0, 120.0) as usize;
    s.toggle_play();
    run(&mut s, &mut audio, pass / 4);
    assert_eq!(s.waiting(), None, "nothing waits");
    s.step_pattern(1);
    assert_eq!(s.pattern_index(), 1);
    assert_eq!(s.message, "pattern b - next, after a");
    run(&mut s, &mut audio, CALLBACK_FRAMES);
    let at = position(&s).expect("playing");
    assert_eq!((at.pass, s.playback.controller().and_then(|c| c.playing_pattern())), (0, Some(0)));
    let waiting = s.waiting().expect("b waits for a to end its loop");
    assert_eq!((waiting.pattern_heard, waiting.beats_left), (0, 3), "a is heard for three beats more");
    run(&mut s, &mut audio, pass);
    let at = position(&s).expect("playing");
    assert_eq!((at.pass, s.playback.controller().and_then(|c| c.playing_pattern())), (1, Some(1)));
    assert_eq!(s.waiting(), None);
    s.toggle_play();
}

#[test]
fn opening_the_song_view_lets_a_pattern_play_on_and_says_how_to_hear_the_song() {
    let (mut s, mut audio) = session(LIBRARY);
    // A pattern playing goes on: the view opens, and says how to hear the song.
    s.toggle_play();
    s.toggle_song_view();
    run(&mut s, &mut audio, 1000);
    assert_eq!((mode(&s), s.workspace), (Mode::Pattern(0), Workspace::Song));
    assert!(!s.is_song_mode() && s.message.contains("SONG"), "{}", s.message);
    // The SONG switch plays the song at once.
    s.switch_mode(PlayMode::Song);
    run(&mut s, &mut audio, 1000);
    assert_eq!(mode(&s), Mode::Song(0));
    s.toggle_play();
    // Stopped, the view leaves the mode as it is: back in the grid, Space plays the pattern.
    s.switch_mode(PlayMode::Pattern);
    s.toggle_song_view();
    assert!(s.is_song_view_open() && !s.is_song_mode());
    s.show_view(ViewButton::Grid);
    s.toggle_play();
    run(&mut s, &mut audio, 1000);
    assert_eq!(mode(&s), Mode::Pattern(0));
    assert_pass_frames(&s, 4.0, 120.0);
    s.toggle_play();
}

// ─── the life of a pattern ──────────────────────────────────────────────────

#[test]
fn a_new_pattern_has_a_track_for_each_instrument_of_the_kit() {
    let dir = ordrumbox_test_support::scratch_dir("new-pattern-kit");
    let (mut s, _audio) = demo_session(&dir.join("samples"));
    s.new_pattern();
    let names: Vec<&str> = s.pattern().unwrap().tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, KIT_KEYS);
    // Without a kit, the usual drum tracks.
    let (mut s, _audio) = session(r#"{"patterns":[]}"#);
    s.new_pattern();
    assert_eq!(s.pattern().unwrap().tracks.len(), 8);
}

#[test]
fn a_pattern_built_in_the_grid_is_saved_reloaded_and_exported() {
    let (mut s, _audio) = session(r#"{"patterns":[{"name":"demo","tracks":[{"name":"KICK","notes":[{}]}]}]}"#);

    // T1: a new pattern (its 8 tracks), 8 beats at 100 bpm, notes clicked in, SNARE soloed.
    s.new_pattern();
    assert_eq!(s.pattern_index, 1);
    s.set_length(8);
    s.set_tempo(100.0);
    let notes: [(usize, &[i32]); 3] = [(0, &[0, 2, 4, 6]), (1, &[1, 5]), (2, &[3])];
    for (track, beats) in notes {
        for &beat in beats {
            s.click(Spot::Cell { track, beat, step: 0 });
        }
    }
    s.click(Spot::Solo(1));
    let pattern = s.pattern().unwrap().clone();
    assert_eq!((pattern.beat_count, s.editor.library().bpm), (8, 100.0));
    let names: Vec<&str> = pattern.tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["KICK", "SNARE", "CHH", "OHH", "CYM", "HTOM", "LTOM", "CLAP"]);
    let counts: Vec<usize> = pattern.tracks.iter().map(|t| t.notes.len()).collect();
    assert_eq!(counts, [4, 2, 1, 0, 0, 0, 0, 0]);
    assert!(pattern.tracks[1].solo);

    // T2: saved and loaded again, nothing lost.
    let dir = ordrumbox_test_support::scratch_dir("lifecycle");
    let path = dir.join("library.json");
    store::save(&path, s.editor.library()).unwrap();
    let (reloaded, _) = store::load(&path).unwrap().expect("saved");
    // (`step_percent` is an editing aid, never saved: the files are compared.)
    assert_eq!(reloaded.to_file_text(), s.editor.library().to_file_text());
    assert_eq!(reloaded.patterns[1].tracks[1].notes.len(), 2);

    // T3: MIDI, only the soloed track, after the conductor track.
    let bytes = midi::export(&pattern, s.editor.library().bpm, 1, &[], &mut Rng::new(1), &Scales::default(), |_, _| {});
    let file = smf::parse(&bytes);
    assert_eq!((file.header.format, file.header.track_count, file.header.division), (1, 2, PPQN));
    let names: Vec<Option<&str>> = file.track_names.iter().map(Option::as_deref).collect();
    assert_eq!(names, [Some(pattern.display_name()), Some("SNARE")], "the tempo track has the pattern's name");
    let meta = |kind: u8| {
        file.tracks[0].iter().find_map(|e| match &e.kind {
            smf::EventKind::Meta { meta_type: Some(t), data } if *t == kind => Some(data.clone()),
            _ => None,
        })
    };
    assert_eq!(meta(0x58).unwrap()[..2], [4, 2], "4/4");
    assert_eq!(meta(0x51).unwrap(), [0x09, 0x27, 0xc0], "600000 µs a beat: 100 bpm");
    let ticks: Vec<i64> = file.note_ons().iter().map(|n| n.tick).collect();
    assert_eq!(ticks, [i64::from(PPQN), 5 * i64::from(PPQN)]);
    let (mut ons, mut offs) = (0, 0);
    for event in &file.tracks[1] {
        match event.kind {
            smf::EventKind::Note { status: 0x90, velocity, .. } if velocity > 0 => ons += 1,
            smf::EventKind::Note { status: 0x80, .. } | smf::EventKind::Note { status: 0x90, .. } => offs += 1,
            _ => {}
        }
    }
    assert_eq!((ons, offs), (2, 2), "every note-on has its note-off");

    // T4: WAV, one loop of the pattern at its tempo, with sound (the soloed track).
    let setup = RenderSetup {
        bank: bank(EXPORT_RATE),
        scales: Scales::default(),
        synths: SynthPresets::default(),
        kit: "x".into(),
        sample_rate: EXPORT_RATE,
        seed: 1,
        master: Default::default(),
        returns: Default::default(),
        is_binaural: false,
    };
    let (left, _) = offline::render_pattern(s.editor.library(), 1, 1, &setup, None).expect("renders");
    // floor(rate × 8 beats × 60 / 100 bpm).
    assert_eq!(left.len(), (f64::from(EXPORT_RATE) * 8.0 * 60.0 / 100.0).floor() as usize);
    assert!(left.iter().any(|s| s.abs() > 0.01));
}

// ─── Auto mode ──────────────────────────────────────────────────────────────

/// A kick in auto mode, its lines played as they are (no variation).
fn playing_in_auto_mode() -> (Session, AudioSide) {
    let (mut s, audio) = session(
        r#"{"patterns":[{"name":"p","bpm":120,"tracks":[
            {"name":"KICK","autoMode":true,"autoHitVariation":0,"autoNoteVariation":0}]}]}"#,
    );
    s.generators.rng = Rng::new(7);
    s.toggle_play();
    (s, audio)
}

#[test]
fn the_grid_shows_the_loop_being_heard_in_auto_mode() {
    const LOOP_COUNT: usize = 8;
    const STEP_FRAMES: usize = BEAT_FRAMES / 4;
    let (mut s, mut audio) = playing_in_auto_mode();
    let mut shown = Vec::new();
    let heard = listen(&mut s, &mut audio, LOOP_COUNT * LOOP_FRAMES, |s, at| {
        // In the middle of each loop.
        if at / LOOP_FRAMES == shown.len() && at % LOOP_FRAMES >= LOOP_FRAMES / 2 {
            shown.push(s.pattern().unwrap().tracks[0].notes.clone());
        }
    });
    assert!(shown.windows(2).any(|w| w[0] != w[1]), "the lines change");
    for (index, notes) in shown.iter().enumerate() {
        for note in notes {
            let at = index * LOOP_FRAMES + (note.beat * 4 + note.step) as usize * STEP_FRAMES;
            let sounds = heard[at..at + STEP_FRAMES / 4].iter().any(|s| s.abs() > 1e-3);
            assert!(sounds, "loop {index}: beat {} step {} is shown, not heard", note.beat, note.step);
        }
    }
}

#[test]
fn an_edit_in_auto_mode_goes_on_the_loop_being_heard_and_stays() {
    let (mut s, mut audio) =
        session(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK","autoMode":true},{"name":"SNARE"}]}]}"#);
    s.toggle_play();
    run(&mut s, &mut audio, 1000);
    let lines = s.pattern().unwrap().tracks[0].notes.clone();
    // On a track not in auto mode, before the next loop starts.
    s.click(Spot::Cell { track: 1, beat: 1, step: 0 });
    run(&mut s, &mut audio, 1000);
    assert_eq!(s.pattern().unwrap().tracks[0].notes, lines, "the lines of this loop stay");
    run(&mut s, &mut audio, 16_000);
    assert_eq!(position(&s).expect("playing").pass, 1);
    assert_eq!(s.pattern().unwrap().tracks[1].notes.len(), 1, "the edit survives the next loop");
}

// ─── A whole session ────────────────────────────────────────────────────────

const WINDOW: (i32, i32, Scale) = (1100, 680, Scale::ONE);

/// One frame of the window, as the UI thread draws it after each event.
fn draw(s: &mut Session) {
    let (width, height, scale) = WINDOW;
    let mut pixels = vec![0; (width * height) as usize];
    s.set_size(WINDOW);
    s.draw(&mut Canvas::new(&mut pixels, width as usize, height as usize), scale);
    assert!(pixels.iter().any(|&p| p != pixels[0]), "a blank window");
}

/// The keys of the demo the kits have a sample for.
const KIT_KEYS: [&str; 4] = ["KICK", "SNARE", "CHH", "OHH"];

/// The demo library, kits `a` and `b` (`b` at half level) saving their
/// audio under `samples_dir`, and sound.
fn demo_session(samples_dir: &Path) -> (Session, AudioSide) {
    let text = include_str!("../../ordrumbox-core/tests/fixtures/song.json");
    let library = Library::from_json(&json::parse(text).unwrap()).0;
    let mut samples = Vec::new();
    for (kit, level) in [("a", 0.5), ("b", 0.25)] {
        for key in KIT_KEYS {
            let instrument = KitSample {
                key: Some(key.into()),
                display_name: key.to_lowercase(),
                path: format!("{kit}/{key}.wav"),
                decay_ms: Some(100.0),
                ..Default::default()
            };
            let buffer = SampleBuffer::mono((0..400).map(|i| level * (i as f32 * 0.3).sin()).collect(), RATE as u32);
            samples.push(BankSample { kit: kit.into(), sample: instrument, buffer: buffer.into() });
        }
    }
    let bank = SampleBank::from_samples(samples);
    let kits = ["a", "b"]
        .map(|name| Kit {
            name: name.into(),
            samples: bank.samples().iter().filter(|s| s.kit == name).map(|s| s.sample.clone()).collect(),
            ..Kit::default()
        })
        .to_vec();
    let kits = KitSet::new(kits, &bank, None, None, Some(samples_dir.to_path_buf()));
    let mut session = Session::new(library, kits, Vec::new());
    session.generators.rng = Rng::new(1);
    let (controller, audio) =
        Controller::with_rng(RATE, Arc::new(bank), Scales::default(), SynthPresets::default(), Rng::new(1));
    session.playback = Playback::without_output(controller);
    // As after loading the assets: the bank, the exports, the kit in use.
    session.kits_changed("kits loaded".into());
    (session, audio)
}

#[path = "session_scenarios/automation.rs"]
mod automation;
#[path = "session_scenarios/cartridges.rs"]
mod cartridges;
#[path = "session_scenarios/edit_places.rs"]
mod edit_places;
#[path = "session_scenarios/files.rs"]
mod files;
#[path = "session_scenarios/jam.rs"]
mod jam;
#[path = "session_scenarios/keys_held.rs"]
mod keys_held;
#[path = "session_scenarios/lane_head.rs"]
mod lane_head;
#[path = "session_scenarios/lane_lfos.rs"]
mod lane_lfos;
#[path = "session_scenarios/lane_pairs.rs"]
mod lane_pairs;
#[path = "session_scenarios/library_order.rs"]
mod library_order;
#[path = "session_scenarios/mcp_files.rs"]
mod mcp_files;
#[path = "session_scenarios/menu_commands.rs"]
mod menu_commands;
#[path = "session_scenarios/midi_in.rs"]
mod midi_in;
#[path = "session_scenarios/pedals.rs"]
mod pedals;
#[path = "session_scenarios/perform.rs"]
mod perform;
#[path = "session_scenarios/perform_hold.rs"]
mod perform_hold;
#[path = "session_scenarios/playing_on.rs"]
mod playing_on;
#[path = "session_scenarios/reset_values.rs"]
mod reset_values;
#[path = "session_scenarios/right_clicks.rs"]
mod right_clicks;
#[path = "session_scenarios/small_window.rs"]
mod small_window;
#[path = "session_scenarios/song_arrange.rs"]
mod song_arrange;
#[path = "session_scenarios/song_track.rs"]
mod song_track;
#[path = "session_scenarios/song_view.rs"]
mod song_view;
#[path = "session_scenarios/targets.rs"]
mod targets;
#[path = "session_scenarios/toasts.rs"]
mod toasts;
#[path = "session_scenarios/track_lfos.rs"]
mod track_lfos;
#[path = "session_scenarios/track_names.rs"]
mod track_names;
#[path = "session_scenarios/transport.rs"]
mod transport;
#[path = "session_scenarios/user_folder.rs"]
mod user_folder;
#[path = "session_scenarios/view_draws.rs"]
mod view_draws;
#[path = "session_scenarios/view_keys.rs"]
mod view_keys;
#[path = "session_scenarios/volume_pan.rs"]
mod volume_pan;
#[path = "session_scenarios/whole_session.rs"]
mod whole_session;
