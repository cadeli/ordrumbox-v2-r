//! The track selected stays the same instrument's while the song mode goes
//! from one pattern to the next.

use super::super::Session;
use super::super::session_types::Workspace;
use super::{run, session};
use crate::command::Command;
use crate::frame;
use crate::panel::{EditorTab, Id, Kind, find};
use crate::play_mode::PlayMode;
use crate::scale::Scale;
use crate::session::session_chrome::EditorPane;
use crate::test_support::SIZE;
use crate::ui_input::Button;
use ordrumbox_engine::AudioSide;

/// A window with room for the track editor.
const WIDE: (i32, i32, Scale) = (1280, 900, Scale::ONE);

/// A song of a measure of each pattern: BASS is on another row of `b`, and not in `c`.
const SONG: &str = r#"{"songs":[{"name":"s","bpm":120,"clips":[
        {"pattern":"a","startMeasure":0,"measureCount":1},{"pattern":"b","startMeasure":1,"measureCount":1},
        {"pattern":"c","startMeasure":2,"measureCount":1},{"pattern":"d","startMeasure":3,"measureCount":1}]}],
    "patterns":[{"name":"a","tracks":[{"name":"KICK"},{"name":"BASS"}]},
        {"name":"b","tracks":[{"name":"BASS"},{"name":"SNARE"},{"name":"KICK"}]},
        {"name":"c","tracks":[{"name":"KICK"},{"name":"SNARE"}]},
        {"name":"d","tracks":[{"name":"SNARE"},{"name":"KICK"},{"name":"BASS"}]}]}"#;

fn song_in(view: Workspace) -> (Session, AudioSide) {
    let (mut s, audio) = session(SONG);
    s.set_size(SIZE);
    s.show_mode(PlayMode::Song);
    s.show_view(view.view_button());
    (s, audio)
}

/// The name of the track selected, if one is.
fn selected(s: &Session) -> Option<&str> {
    s.focus_track().and_then(|t| s.track(t)).map(|track| track.name.as_str())
}

/// The song plays on until it shows pattern `p`.
fn play_into(s: &mut Session, audio: &mut AudioSide, p: usize) {
    for _ in 0..400 {
        if s.pattern_index == p {
            return;
        }
        run(s, audio, 256);
    }
    panic!("pattern {p} is not shown");
}

#[test]
fn the_song_playing_keeps_the_track_selected_and_finds_it_again_after_a_pattern_without_it() {
    for view in [Workspace::Grid, Workspace::Orbit, Workspace::PianoRoll] {
        let (mut s, mut audio) = song_in(view);
        s.select_track(1);
        s.toggle_play();
        play_into(&mut s, &mut audio, 1);
        assert_eq!(selected(&s), Some("BASS"), "{view:?}, on another row");
        play_into(&mut s, &mut audio, 2);
        assert_eq!(selected(&s), None, "{view:?}, the pattern has no BASS");
        play_into(&mut s, &mut audio, 3);
        assert_eq!(selected(&s), Some("BASS"), "{view:?}, found again");
    }
}

#[test]
fn a_track_chosen_or_let_go_meanwhile_is_not_taken_back() {
    let (mut s, _audio) = song_in(Workspace::Grid);
    s.select_track(1);
    s.show_pattern(2);
    s.select_track(1);
    s.show_pattern(3);
    assert_eq!(selected(&s), Some("SNARE"), "the track chosen in the pattern without BASS");

    s.select_track(2);
    s.show_pattern(2);
    s.deselect();
    s.show_pattern(3);
    assert_ne!(selected(&s), Some("BASS"), "let go with Escape");
}

#[test]
fn the_track_edited_without_a_selection_stays_the_one_edited() {
    let (mut s, _audio) = song_in(Workspace::PianoRoll);
    let edited = |s: &Session| s.editor_track().and_then(|t| s.track(t)).map(|track| track.name.clone());
    assert_eq!((selected(&s), edited(&s).as_deref()), (None, Some("KICK")));
    s.show_pattern(1);
    assert_eq!(edited(&s).as_deref(), Some("KICK"));
}

#[test]
fn in_pattern_mode_another_pattern_has_nothing_selected() {
    let (mut s, _audio) = song_in(Workspace::Grid);
    s.set_mode(PlayMode::Pattern);
    s.select_track(1);
    s.show_pattern(1);
    assert_eq!(selected(&s), None);
}

/// BASS selected, and the pattern without it shown, its track editor open.
fn without_bass(view: Workspace) -> Session {
    let (mut s, _audio) = song_in(view);
    s.set_size(WIDE);
    s.select_track(1);
    s.show_pattern(2);
    s
}

/// The ids of the track editor's controls, in a `WIDE` window.
fn track_editor_ids(s: &Session) -> Vec<Id> {
    let (width, height, scale) = WIDE;
    let left = width - s.track_editor_width(width, scale);
    let items = s.panel_layout(width, height, scale).items;
    let (top, bottom) = (frame::body_top(scale), s.body(WIDE).main_bottom);
    items
        .iter()
        .filter(|i| i.rect.x >= left && (top..bottom).contains(&i.rect.center().1))
        .filter_map(|i| i.id)
        .collect()
}

#[test]
fn the_track_editor_is_greyed_out_in_a_pattern_without_the_instrument() {
    let mut s = without_bass(Workspace::Grid);
    assert_eq!(s.track_editor_pane(), EditorPane::Track);
    for tab in EditorTab::ALL {
        s.editors.tab = tab;
        assert_eq!(track_editor_ids(&s), [Id::TrackList], "{tab:?}: only the list of tracks is left");
    }
    let items = s.panel_layout(WIDE.0, WIDE.1, WIDE.2).items;
    let Kind::Select { labels, selected, .. } = &find(&items, Id::TrackList).unwrap().kind else { panic!("a list") };
    assert!(labels[*selected].starts_with("BASS"), "{}", labels[*selected]);

    // A press all over it, and a command on the track edited, change nothing.
    let before = s.editor.library().clone();
    for y in (frame::body_top(WIDE.2) + 20..s.body(WIDE).main_bottom).step_by(9) {
        for x in (WIDE.0 - s.track_editor_width(WIDE.0, WIDE.2) + 2..WIDE.0).step_by(9) {
            assert!(s.mouse_down(WIDE, x, y, Button::Left, false), "taken at {x}, {y}");
            s.mouse_up();
        }
    }
    s.run(Command::Mute);
    assert_eq!(*s.editor.library(), before);
}

#[test]
fn the_note_editor_is_greyed_out_with_it() {
    for view in [Workspace::Grid, Workspace::Orbit, Workspace::PianoRoll] {
        let mut s = without_bass(view);
        s.chrome.panes.show(EditorPane::Note);
        let strip = s.body(WIDE).note;
        assert!(strip.h > 0, "{view:?}: the note editor is shown");
        let inside = |s: &Session| {
            let items = s.panel_layout(WIDE.0, WIDE.1, WIDE.2).items;
            let (ids, others): (Vec<_>, Vec<_>) =
                items.into_iter().filter(|i| strip.contains(i.rect.x, i.rect.y)).partition(|i| i.id.is_some());
            (ids.len(), others.into_iter().map(|i| i.rect).collect::<Vec<_>>())
        };
        let (count, greyed) = inside(&s);
        assert_eq!(count, 0, "{view:?}: no control answers");

        let before = s.editor.library().clone();
        for y in (strip.y..strip.bottom()).step_by(9) {
            for x in (strip.x..strip.right()).step_by(9) {
                s.mouse_down(WIDE, x, y, Button::Left, false);
                s.mouse_up();
                s.wheel(WIDE, x, y, 1, false, false);
            }
        }
        assert_eq!(*s.editor.library(), before, "{view:?}");
        assert!(s.selection.detached.is_none(), "{view:?}");

        s.select_track(0);
        let (count, cards) = inside(&s);
        assert!(count > 0, "{view:?}: a track chosen, it answers again");
        assert_eq!(cards[0], greyed[0], "{view:?}: its cards stay put");
    }
}

#[test]
fn the_greyed_out_track_editor_comes_back_with_a_track_or_the_pattern_mode() {
    let is_greyed = |s: &Session| track_editor_ids(s) == [Id::TrackList];
    let mut s = without_bass(Workspace::Grid);
    s.show_pattern(3);
    assert!(!is_greyed(&s), "BASS is found again");

    let mut s = without_bass(Workspace::Grid);
    s.select_track(0);
    assert!(!is_greyed(&s), "another track is chosen");

    let mut s = without_bass(Workspace::Grid);
    s.deselect();
    assert!(!is_greyed(&s), "Escape");

    let mut s = without_bass(Workspace::Grid);
    s.set_mode(PlayMode::Pattern);
    assert!(!is_greyed(&s), "the pattern mode");

    let mut s = without_bass(Workspace::Grid);
    s.select(Id::TrackList, "BASS");
    assert_eq!((s.pattern_index, selected(&s)), (0, Some("BASS")), "the list opens a pattern that has it");
}
