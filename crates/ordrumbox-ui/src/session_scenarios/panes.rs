//! The editors beside the views: each view shows or folds its own, and finds
//! it again at the next start.

use std::path::Path;

use super::super::Session;
use super::session;
use crate::command::Command;
use crate::panel::ViewButton;
use crate::scale::Scale;
use ordrumbox_test_support::scratch_dir;

const LIBRARY: &str = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]}]}]}"#;
const SIZE: (i32, i32, Scale) = (1600, 1000, Scale::ONE);
/// The views that show the track editor until the user says otherwise.
const SHOWN_AT_FIRST: [ViewButton; 4] = [ViewButton::Grid, ViewButton::Orbit, ViewButton::PianoRoll, ViewButton::Kit];

/// The views, the kit editor closed again, where `is_shown` says yes.
fn views_where(s: &mut Session, is_shown: impl Fn(&Session) -> bool) -> Vec<ViewButton> {
    let mut views = Vec::new();
    for view in ViewButton::ALL {
        s.show_view(view);
        if is_shown(s) {
            views.push(view);
        }
        if view == ViewButton::Kit {
            s.show_view(view);
        }
    }
    s.show_view(ViewButton::Grid);
    views
}

fn with_track_editor(s: &mut Session) -> Vec<ViewButton> {
    views_where(s, Session::is_track_editor_shown)
}

fn with_note_editor(s: &mut Session) -> Vec<ViewButton> {
    views_where(s, Session::note_editor_shown)
}

/// A session that starts on the settings file `path`.
fn started(path: &Path) -> Session {
    let (mut s, _audio) = session(LIBRARY);
    s.open_settings(Some(path.to_owned()));
    s.load_resume();
    s
}

#[test]
fn the_mixer_and_the_synth_editor_have_the_whole_width_until_asked() {
    let (mut s, _audio) = session(LIBRARY);
    assert_eq!(with_track_editor(&mut s), SHOWN_AT_FIRST);
    let grid_width = s.body(SIZE).main_w;
    for view in [ViewButton::Mixer, ViewButton::Synth] {
        s.show_view(view);
        assert!(s.body(SIZE).main_w == SIZE.0 && grid_width < SIZE.0, "{view:?}");
        assert!(s.edited_track().is_some(), "{view:?}: it names the track, which the commands act on");
    }
}

#[test]
fn each_view_keeps_its_editors_and_the_next_start_finds_them() {
    let dir = scratch_dir("panes-kept");
    let path = dir.join("settings.json");
    std::fs::write(&path, "{}").unwrap();
    let mut s = started(&path);
    s.show_view(ViewButton::Mixer);
    s.run(Command::TrackEditor);
    s.show_view(ViewButton::Orbit);
    s.run(Command::TrackEditor);
    s.run(Command::NoteEditor);
    let track_views = [ViewButton::Grid, ViewButton::PianoRoll, ViewButton::Mixer, ViewButton::Kit];
    let note_views = [ViewButton::Grid, ViewButton::PianoRoll];
    assert_eq!((with_track_editor(&mut s), with_note_editor(&mut s)), (track_views.into(), note_views.into()));
    s.save_resume();

    let mut again = started(&path);
    assert_eq!(again.status, Vec::<String>::new());
    assert_eq!((with_track_editor(&mut again), with_note_editor(&mut again)), (track_views.into(), note_views.into()));
}

#[test]
fn the_simple_view_folds_every_view_and_gives_each_its_own_back() {
    let (mut s, _audio) = session(LIBRARY);
    s.run(Command::SimpleView);
    assert!(s.menu_state().is_simple_view);
    assert_eq!((with_track_editor(&mut s), with_note_editor(&mut s)), (vec![], vec![]));
    s.run(Command::SimpleView);
    assert!(!s.menu_state().is_simple_view);
    assert_eq!(with_track_editor(&mut s), SHOWN_AT_FIRST);
    assert_eq!(with_note_editor(&mut s), SHOWN_AT_FIRST[..3]);
}

#[test]
fn the_settings_of_an_earlier_release_are_read() {
    let dir = scratch_dir("panes-earlier");
    let path = dir.join("settings.json");
    let start = |resume: &str| {
        std::fs::write(&path, format!(r#"{{"resume":{resume}}}"#)).unwrap();
        let mut s = started(&path);
        assert_eq!(s.status, Vec::<String>::new());
        (with_track_editor(&mut s), with_note_editor(&mut s))
    };
    let (track, note) = start(r#"{"trackEditor":true,"songTrackEditor":false,"noteEditor":false}"#);
    assert_eq!((track, note), (SHOWN_AT_FIRST.into(), vec![]));
    let (track, note) = start(r#"{"trackEditor":false,"songTrackEditor":true,"noteEditor":true}"#);
    assert_eq!((track, note), (vec![ViewButton::Song], SHOWN_AT_FIRST[..3].into()));
}

#[test]
fn a_view_wrong_in_the_settings_is_told_and_the_others_are_used() {
    let dir = scratch_dir("panes-wrong");
    let path = dir.join("settings.json");
    let resume = r#"{"resume":{"trackEditor":{"tape":true,"mixer":3,"grid":false},"noteEditor":{"mixer":true}}}"#;
    std::fs::write(&path, resume).unwrap();
    let mut s = started(&path);
    assert_eq!(
        s.status,
        [concat!(
            r#"settings.json: resume: trackEditor: "tape" is not a view with a place for it, not used; "#,
            "trackEditor: mixer: 3 is not true or false, left as it was; ",
            r#"noteEditor: "mixer" is not a view with a place for it, not used"#
        )]
    );
    assert_eq!(with_track_editor(&mut s), SHOWN_AT_FIRST[1..]);
}
