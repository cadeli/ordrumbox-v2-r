//! The wave of an LFO over the lanes: the one under the grid and the piano
//! roll, and the song's automation.

use super::{BEAT_FRAMES, run, session};
use crate::canvas::Canvas;
use crate::command::Command;
use crate::editors::LANES;
use crate::panel::Rect;
use crate::play_mode::PlayMode;
use crate::session::{MainEditor, Session};
use crate::song_view::SongSpot;
use crate::test_support::SIZE;

/// The library of one track, KICK, with `lfo` (its key and its record).
fn one_track(lfo: &str) -> String {
    format!(r#"{{"patterns":[{{"name":"P","beatCount":4,"tracks":[{{"name":"KICK","notes":[{{}}]{lfo}}}]}}]}}"#)
}

/// The pixels of `area` of the window.
fn pixels(s: &mut Session, area: Rect) -> Vec<u32> {
    let (width, height, scale) = SIZE;
    let mut window = vec![0; (width * height) as usize];
    s.draw(&mut Canvas::new(&mut window, width as usize, height as usize), scale);
    let rows = window.chunks_exact(width as usize).take(area.bottom() as usize).skip(area.y as usize);
    rows.flat_map(|row| &row[area.x as usize..area.right() as usize]).copied().collect()
}

fn lane(s: &Session) -> Rect {
    s.grid_layout(SIZE).map_or_else(|| s.roll_layout(SIZE).lane, |layout| layout.lane_rect())
}

fn set_lane(s: &mut Session, key: &str) {
    let index = LANES.iter().position(|(lane, _)| *lane == key).expect("a lane");
    s.set_lane(&index.to_string());
}

#[test]
fn a_lane_shows_the_wave_of_the_lfo_that_moves_its_setting() {
    const WAVE: &str = r#"{"sync":"1/1","type":"sine","min":0,"max":1,"phase":0}"#;
    let lanes = [
        ("velocity", "volumeLfo"),
        ("probability", "probabilityLfo"),
        ("pan", "panLfo"),
        ("pitch", "transposeLfo"),
        ("delayLock", "delayMixLfo"),
    ];
    for (key, lfo) in lanes {
        let moved = one_track(&format!(r#","{lfo}":{WAVE}"#));
        for command in [None, Some(Command::PianoRoll)] {
            let waved = waved_lanes(&mut open(&one_track(""), command), &mut open(&moved, command));
            assert_eq!(waved, [key], "{lfo}, {command:?}");
        }
    }
}

/// The window on `library`, after `command`.
fn open(library: &str, command: Option<Command>) -> Session {
    let mut s = session(library).0;
    s.set_size(SIZE);
    if let Some(command) = command {
        s.run(command);
    }
    s
}

/// The settings whose lane is drawn otherwise in `a` and in `b`, at the same place.
fn waved_lanes(a: &mut Session, b: &mut Session) -> Vec<&'static str> {
    let mut waved = Vec::new();
    for &(key, _) in &LANES {
        set_lane(a, key);
        set_lane(b, key);
        assert_eq!(lane(a), lane(b), "the lane does not move");
        if pixels_of_lane(a) != pixels_of_lane(b) {
            waved.push(key);
        }
    }
    waved
}

#[test]
fn an_lfo_longer_than_the_pattern_shows_the_loop_playing() {
    let (mut s, mut audio) = session(&one_track(r#","volumeLfo":{"sync":"4/1","type":"saw","min":0,"max":1}"#));
    s.set_size(SIZE);
    let mut before = pixels_of_lane(&mut s);
    s.toggle_play();
    run(&mut s, &mut audio, BEAT_FRAMES);
    assert!(is_same_wave(&pixels_of_lane(&mut s), &before), "the first loop, as when stopped");
    for loop_index in 1..4 {
        run(&mut s, &mut audio, 4 * BEAT_FRAMES);
        let now = pixels_of_lane(&mut s);
        assert!(!is_same_wave(&now, &before), "loop {loop_index}: another part of the wave");
        before = now;
    }
}

/// Whether two pictures of the lane show the same wave: a playhead in one
/// or both changes far less than a wave does.
fn is_same_wave(a: &[u32], b: &[u32]) -> bool {
    a.iter().zip(b).filter(|(a, b)| a != b).count() < a.len() / 50
}

fn pixels_of_lane(s: &mut Session) -> Vec<u32> {
    let area = lane(s);
    pixels(s, area)
}

/// The song: KICK in measures 1 and 2, SNARE in 3, KICK in 4, and KICK's
/// volume lane, which sets measure 2.
fn song(lfo: &str, is_bypassed: bool) -> Session {
    let library = format!(
        r#"{{"songs":[{{"name":"s","bpm":120,"clips":[{{"pattern":"a","startMeasure":0,"measureCount":2}},
        {{"pattern":"b","startMeasure":2}},{{"pattern":"a","startMeasure":3}}],
        "automations":[{{"instrument":"KICK","target":"volume","bypassed":{is_bypassed},"points":[{{"step":16,"value":0.5}},{{"step":32,"value":null}}]}}]}}],
        "patterns":[{{"name":"a","tracks":[{{"name":"KICK"{lfo}}}]}},{{"name":"b","tracks":[{{"name":"SNARE"}}]}}]}}"#
    );
    let mut s = session(&library).0;
    s.set_size(SIZE);
    s.show_mode(PlayMode::Song);
    assert_eq!(s.main_editor(), MainEditor::Song);
    s
}

/// The measures of the song's lane drawn otherwise in `a` and in `b`.
fn measures_that_differ(a: &mut Session, b: &mut Session) -> Vec<u32> {
    let steps = |s: &Session, measure: u32| {
        let at = |x: i32, y: i32| match s.song_spot_at(SIZE, x, y) {
            Some(SongSpot::LaneStep { step, .. }) => Some(step / 16),
            _ => None,
        };
        let spots = (0..SIZE.0).step_by(4).flat_map(|x| (0..SIZE.1).step_by(4).map(move |y| (x, y)));
        spots.filter(|&(x, y)| at(x, y) == Some(measure)).collect::<Vec<_>>()
    };
    let whole = Rect::new(0, 0, SIZE.0, SIZE.1);
    let (first, second) = (pixels(a, whole), pixels(b, whole));
    let differs = |&(x, y): &(i32, i32)| {
        let at = (y * SIZE.0 + x) as usize;
        first[at] != second[at]
    };
    (0..4).filter(|&measure| steps(a, measure).iter().any(differs)).collect()
}

#[test]
fn a_song_lane_shows_the_wave_where_it_sets_nothing_and_the_instrument_plays() {
    for (rate, what) in [("1/1", "a wave"), ("1/16", "a fast wave")] {
        let lfo = format!(r#","volumeLfo":{{"sync":"{rate}","type":"sine","min":0.2,"max":0.9}}"#);
        assert_eq!(measures_that_differ(&mut song("", false), &mut song(&lfo, false)), [0, 3], "{what}");
        let (mut bare, mut moved) = (song("", true), song(&lfo, true));
        for s in [&mut bare, &mut moved] {
            s.zoom_to_fit();
        }
        assert_eq!(measures_that_differ(&mut bare, &mut moved), [0, 1, 3], "{what}: bypassed, the LFO plays");
    }
}
