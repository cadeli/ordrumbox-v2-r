//! The song view: what a press on it takes, and what it shows as the song plays.

use super::super::Session;
use super::{pass_frames, run, session};
use crate::scroll_thumb::Axis;
use crate::session::session_types::PlayMode;
use crate::song_view::{MeasureZoom, SongSpot};
use crate::test_support::SIZE;
use crate::ui_input::Button;
use ordrumbox_core::automation::{AutomationLane, AutomationTarget};
use ordrumbox_engine::AudioSide;

/// A song of `clips` on a pattern of three beats and one of four, in the song view.
fn song_session(clips: &str) -> (Session, AudioSide) {
    let (mut s, audio) = session(&format!(
        r#"{{"patterns":[{{"id":"a","name":"a","beatCount":3,"tracks":[{{"name":"KICK"}}]}},
            {{"id":"b","name":"b","tracks":[{{"name":"KICK"}}]}}],
            "songs":[{{"name":"s","bpm":120,"clips":[{clips}]}}]}}"#
    ));
    s.show_mode(PlayMode::Song);
    s.toggle_song_view();
    (s, audio)
}

fn spot_at(s: &Session, x: i32, y: i32) -> Option<SongSpot> {
    s.with_song_view(SIZE, |layout, view| layout.spot_at(view, x, y))
}

#[test]
fn the_end_of_a_clip_is_held_at_every_zoom() {
    let (mut s, _audio) = song_session(r#"{"pattern":"a","startMeasure":1,"measureCount":0.75}"#);
    let mut held_count = 0;
    for units in MeasureZoom::MIN..=MeasureZoom::MAX {
        s.song_panel.zoom = MeasureZoom::new(units);
        let rect = s.with_song_view(SIZE, |layout, view| layout.clip_rect(view, 0));
        // Too narrow, or run off the page: no end to hold.
        let Some(rect) = rect.filter(|r| r.w >= 40) else { continue };
        if s.with_song_view(SIZE, |layout, _| layout.visible_measures()) < 2 {
            continue;
        }
        assert_eq!(spot_at(&s, rect.right() - 1, rect.y + rect.h / 2), Some(SongSpot::ClipEnd(0)), "zoom {units}");
        held_count += 1;
    }
    assert!(held_count > 100, "{held_count}");
}

#[test]
fn the_cursor_crosses_the_last_measure_and_a_pause_stays_in_it() {
    let (mut s, mut audio) = song_session(r#"{"pattern":"b","startMeasure":0,"measureCount":2}"#);
    let measure = pass_frames(4.0, 120.0) as usize;
    s.toggle_play();
    run(&mut s, &mut audio, measure * 7 / 4);
    let cursor = s.song_cursor_measure();
    assert!((1.6..1.9).contains(&cursor), "{cursor}");
    assert_eq!(s.playhead_measure(), 1, "what is added goes to the measure played");
    s.toggle_play();
    assert_eq!((s.transport.song_cursor, s.song_cursor_measure()), (1, 1.0));
}

#[test]
fn the_strip_under_the_last_row_shown_holds_no_hidden_row() {
    let patterns: Vec<String> = (0..60).map(|i| format!(r#"{{"id":"p{i}","name":"p{i}"}}"#)).collect();
    let clips: Vec<String> = (0..60).map(|i| format!(r#"{{"pattern":"p{i}","startMeasure":0}}"#)).collect();
    let json =
        format!(r#"{{"patterns":[{}],"songs":[{{"name":"s","clips":[{}]}}]}}"#, patterns.join(","), clips.join(","));
    let (mut s, _audio) = session(&json);
    s.show_mode(PlayMode::Song);
    s.toggle_song_view();
    let layout = s.song_layout(SIZE);
    let bar = layout.scroll_bar(Axis::Horizontal);
    let end = layout.body_top() + layout.rows_height();
    assert!(end < bar.y, "a strip under the rows");
    for y in end..bar.y {
        for x in (layout.grid.x..layout.grid.right() - 20).step_by(3) {
            let spot = spot_at(&s, x, y);
            assert!(matches!(spot, None | Some(SongSpot::AddAutomation)), "{spot:?} at {x}, {y}");
        }
    }
}

#[test]
fn the_end_of_the_thumb_dragged_while_the_song_plays_keeps_the_measures_shown() {
    let (mut s, mut audio) = song_session(r#"{"pattern":"b","startMeasure":0,"measureCount":64}"#);
    s.transport.song_cursor = 40;
    s.toggle_play();
    run(&mut s, &mut audio, 2000);
    let layout = s.song_layout(SIZE);
    let first = |s: &Session| s.with_song_view(SIZE, |_, view| view.scroll.0);
    let before = first(&s);
    assert!(before > 0, "the view follows the song");
    let (start, len) = s.with_song_view(SIZE, |layout, view| layout.bar_thumb(view, Axis::Horizontal));
    let y = layout.scroll_bar(Axis::Horizontal).y + 2;
    assert!(s.song_click(SIZE, start + len - 1, y, Button::Left));
    s.mouse_move(SIZE, start + len / 2, y, false);
    assert_eq!(first(&s), before);
    s.mouse_up();
}

#[test]
fn a_lane_of_a_song_without_a_clip_is_still_taken() {
    let (mut s, _audio) = song_session("");
    let mut library = s.editor.library().clone();
    library.songs[0].automations.push(AutomationLane::new("KICK", AutomationTarget::Mute));
    s.put_library(library, "a lane, no clip");
    let layout = s.song_layout(SIZE);
    let spots: Vec<SongSpot> =
        (layout.body_top()..layout.grid.bottom()).filter_map(|y| spot_at(&s, layout.grid.x + 4, y)).collect();
    assert!(spots.contains(&SongSpot::LaneName(0)), "{spots:?}");
    assert!(!spots.contains(&SongSpot::AddAutomation), "the button is not drawn there");
}
