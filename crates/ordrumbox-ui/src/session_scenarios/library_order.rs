//! What plays, its loop and its play cursor when the patterns and songs of
//! the library change places or leave it, or when F picks another pattern.

use ordrumbox_core::json;
use ordrumbox_engine::Mode;

use super::{mode, run, session};

const PATTERNS: &str = r#"{"songs":[{"name":"s"},{"name":"t"},{"name":"u"}],
    "patterns":[{"name":"a","tracks":[{"name":"KICK","notes":[{}]}]},
                {"name":"b","tracks":[{"name":"KICK","notes":[{}]}]},
                {"name":"c","tracks":[{"name":"KICK","notes":[{}]}]}]}"#;

#[test]
fn a_moved_pattern_keeps_playing_with_its_loop() {
    let (mut s, mut audio) = session(PATTERNS);
    s.show_pattern(2);
    s.transport.pattern_loop = Some(("c".into(), 0, 192));
    s.transport.is_loop_on = true;
    s.toggle_play();
    run(&mut s, &mut audio, 1000);
    s.move_pattern(2, 0);
    run(&mut s, &mut audio, 1000);
    assert_eq!(s.pattern().and_then(|p| p.name.as_deref()), Some("c"));
    assert_eq!(mode(&s), Mode::Pattern(0), "the engine plays the pattern moved");
    assert_eq!(s.pattern_loop_region().map(|l| l.pattern()), Some(0), "the loop went with it");
    assert!(s.pattern_loop_marks().is_some());
}

#[test]
fn the_play_cursor_stays_on_its_pattern() {
    let (mut s, _audio) = session(PATTERNS);
    s.transport.pattern_cursor = Some(("a".into(), 192));
    assert_eq!(s.pattern_cursor(), 192);
    s.show_pattern(1);
    assert_eq!(s.pattern_cursor(), 0, "another pattern plays from its start");
    s.show_pattern(0);
    assert_eq!(s.pattern_cursor(), 192);
    s.move_pattern(0, 2);
    assert_eq!(s.pattern_cursor(), 192, "a move keeps it on its pattern");
    s.transport.pattern_cursor = Some(("a".into(), 384));
    assert_eq!(s.pattern_cursor(), 0, "past the end of its four beats: the start");
}

#[test]
fn f_plays_the_pattern_it_picks_and_edits_nothing() {
    let (mut s, mut audio) = session(PATTERNS);
    s.toggle_play();
    run(&mut s, &mut audio, 1000);
    let revision = s.library_revision();
    for _ in 0..8 {
        s.select_random_pattern();
        assert_eq!(mode(&s), Mode::Pattern(s.pattern_index), "the pattern shown is the one to play");
    }
    assert_eq!(s.library_revision(), revision);
    assert!(!s.saving.library_unsaved(revision));
}

#[test]
fn removing_a_song_before_the_one_playing_keeps_it_playing() {
    let (mut s, mut audio) = session(PATTERNS);
    s.editor.set_selected_song(2);
    s.toggle_play_song();
    run(&mut s, &mut audio, 1000);
    assert_eq!(mode(&s), Mode::Song(2));
    s.mcp_remove_song(&json::parse(r#"{"song":0}"#).unwrap()).unwrap();
    assert_eq!(s.editor.selected_song(), 1, "the song selected stays selected");
    assert_eq!(mode(&s), Mode::Song(1), "and stays the one playing");
    assert!(s.playing());
    s.mcp_remove_song(&json::parse(r#"{"song":1}"#).unwrap()).unwrap();
    assert!(!s.playing(), "the song playing removed stops");
}
