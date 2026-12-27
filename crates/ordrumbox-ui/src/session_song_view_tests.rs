//! The song panel agrees with itself: the Edit menu with its keys, the
//! pointer, the keys and the lanes with what is drawn.

use super::Session;
use super::session_scenarios;
use super::session_song::tests::{find_spot, session};
use crate::command::Command;
use crate::menu::Item;
use crate::play_mode::PlayMode;
use crate::song_view::SongSpot;
use crate::test_support::SIZE;
use crate::ui_input::PointerShape;

/// The Edit menu's line `label`: whether it can be chosen.
fn edit_line(s: &Session, label: &str) -> Option<bool> {
    let menus = s.menus();
    let edit = menus.iter().find(|menu| menu.title == "Edit")?;
    edit.items.iter().find_map(|item| match item {
        Item::Command { label: found, enabled, .. } if found == label => Some(*enabled),
        _ => None,
    })
}

#[test]
fn the_edit_menu_is_about_the_clips() {
    let mut s = session();
    assert_eq!(edit_line(&s, "Copy clips"), Some(false));
    assert_eq!(edit_line(&s, "Paste clips"), Some(false));
    assert_eq!(edit_line(&s, "Select all clips"), Some(true));
    s.run(Command::SelectAll);
    for label in ["Copy clips", "Cut clips", "Delete clips", "Deselect"] {
        assert_eq!(edit_line(&s, label), Some(true), "{label}");
    }
    s.run(Command::CopyStep);
    assert_eq!(edit_line(&s, "Paste clips"), Some(true));
    let patterns = s.editor.library().patterns.clone();
    s.run(Command::ClearStep);
    assert!(s.song().unwrap().clips.is_empty());
    assert_eq!(s.editor.library().patterns, patterns, "no hidden note removed");
}

#[test]
fn the_pointer_shows_what_a_drag_on_a_clip_does() {
    let mut s = session();
    s.set_size(SIZE);
    let body = find_spot(&s, |spot| spot == SongSpot::Clip(0));
    let end = find_spot(&s, |spot| spot == SongSpot::ClipEnd(0));
    assert_eq!(s.pointer_shape(SIZE, body.0, body.1), PointerShape::Move);
    assert_eq!(s.pointer_shape(SIZE, end.0, end.1), PointerShape::ResizeHorizontal);
}

#[test]
fn opening_the_song_while_a_pattern_plays_leaves_it_playing() {
    let (mut s, _audio) = session_scenarios::session(
        r#"{"bpm":100,"songs":[{"name":"s","bpm":150,"clips":[{"pattern":"a"}]}],"patterns":[{"name":"a"}]}"#,
    );
    s.toggle_play();
    s.toggle_song_view();
    assert!(s.is_song_view_open());
    assert!(!s.is_song_mode(), "the view does not choose the mode");
    assert!(s.is_playing() && !s.is_song_playing());
    assert!((s.tempo() - 100.0).abs() < 1e-9, "BPM stays the pattern's");
    // The mode switch plays the song at once, at the song's tempo.
    s.show_mode(PlayMode::Song);
    assert!(s.is_song_mode() && s.is_song_playing());
    assert!((s.tempo() - 150.0).abs() < 1e-9, "BPM is the song's");
    s.toggle_play();
    assert!(!s.is_playing());
}

#[test]
fn the_tempo_is_the_one_of_the_song_played_in_pattern_mode() {
    let (mut s, _audio) = session_scenarios::session(
        r#"{"bpm":100,"songs":[{"name":"s","bpm":150,"clips":[{"pattern":"a"}]}],"patterns":[{"name":"a"}]}"#,
    );
    assert_eq!(s.tempo(), 100.0);
    s.toggle_play_song();
    assert!(!s.is_song_mode() && s.is_song_playing());
    assert_eq!(s.tempo(), 150.0, "the one heard");
    s.set_tempo(151.0);
    assert_eq!((s.editor.library().songs[0].bpm, s.editor.library().bpm), (151.0, 100.0));
    s.toggle_play_song();
    assert_eq!(s.tempo(), 100.0, "stopped: the pattern Space plays");
}
