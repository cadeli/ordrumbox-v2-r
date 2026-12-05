use ordrumbox_core::Library;

use super::super::session_song::tests::session;
use super::*;
use crate::kits::KitSet;

const SONG: &str = r#"{"songs":[{"name":"s","clips":[{"pattern":"a","measureCount":1},
    {"pattern":"b","startMeasure":1,"measureCount":1}]}],
    "patterns":[{"name":"a","tracks":[{"name":"KICK","autoAssign":false}]},
                {"name":"b","tracks":[{"name":"SNARE","autoAssign":false}]},
                {"name":"c","tracks":[{"name":"CHH","autoAssign":false}]}]}"#;

fn assigned(s: &Session) -> Vec<bool> {
    s.editor.library().patterns.iter().map(|p| p.tracks[0].auto_assign).collect()
}

#[test]
fn in_the_song_panel_the_assignment_is_of_the_song_s_patterns_in_one_step() {
    let mut s = Session::new(Library::parse(SONG).unwrap().0, KitSet::empty(), Vec::new());
    s.run(Command::AutoAssignAll);
    assert_eq!(assigned(&s), [true, false, false], "in the grid: the pattern shown");
    s.undo();
    s.toggle_song_view();
    s.run(Command::AutoAssignAll);
    assert_eq!(assigned(&s), [true, true, false]);
    s.undo();
    assert_eq!(assigned(&s), [false, false, false]);
}

#[test]
fn a_song_without_clips_changes_no_pattern() {
    let mut s = session();
    s.run(Command::SelectAll);
    s.run(Command::ClearStep);
    let revision = s.library_revision();
    s.run(Command::AutoAssignAll);
    assert_eq!(s.library_revision(), revision);
    assert_eq!(s.message, "the song has no clips: no pattern to change");
}
