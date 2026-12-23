use ordrumbox_core::Library;

use super::super::session_song::tests::session;
use super::*;
use crate::session::session_types::PlayMode;
use crate::test_support::factory_synths;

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
    let mut s = Session::for_tests(Library::parse(SONG).unwrap().0);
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

/// Two patterns of the song with the same unknown instruments, and one out of it.
const BAND: &str = r#"{"songs":[{"name":"s","clips":[{"pattern":"a","measureCount":1},
    {"pattern":"b","startMeasure":1,"measureCount":1}]}],
    "patterns":[{"name":"a","tracks":[{"name":"ZORG"},{"name":"BLIP"}]},
                {"name":"b","tracks":[{"name":"BLIP"},{"name":"ZORG"}]},
                {"name":"c","tracks":[{"name":"ZORG"}]}]}"#;

#[test]
fn in_song_mode_an_instrument_gets_one_sound_in_the_whole_song() {
    let sound = |s: &Session, p: usize, t: usize| s.editor.library().patterns[p].tracks[t].synth_preset.clone();
    let mut s = Session::for_tests(Library::parse(BAND).unwrap().0);
    s.set_asset_synths(factory_synths());
    let before = s.editor.library().clone();
    s.set_play_mode(PlayMode::Song);
    for is_song_view in [false, true] {
        if is_song_view {
            s.toggle_song_view();
        }
        s.run(Command::ConvertToSynth);
        assert!(sound(&s, 0, 0).is_some() && sound(&s, 0, 1).is_some());
        assert_eq!(sound(&s, 0, 0), sound(&s, 1, 1), "ZORG, drawn once");
        assert_eq!(sound(&s, 0, 1), sound(&s, 1, 0), "BLIP, drawn once");
        assert_eq!(sound(&s, 2, 0), None, "not in the song");
        s.undo();
        assert_eq!(s.editor.library(), &before, "one undo step");
    }
}
