//! The buttons of the song panel's ARRANGE card, pressed as the panel
//! presses them: the view, the measures, the shake-ups and the export, and
//! what each says when there is nothing to do.

use super::super::Session;
use super::super::session_types::Workspace;
use super::{demo_session, session};
use crate::file_request::FileKind;
use crate::play_mode::PlayMode;
use crate::song_button::SongButton;
use ordrumbox_engine::AudioSide;
use ordrumbox_test_support::scratch_dir;

/// The demo library, its first song shown in the song panel (the song mode shows it).
fn demo_song(name: &str) -> (Session, AudioSide) {
    let (mut s, audio) = demo_session(&scratch_dir(name).join("samples"));
    s.show_mode(PlayMode::Song);
    assert_eq!(s.workspace, Workspace::Song);
    (s, audio)
}

/// A song without a clip, in the song panel.
fn empty_song() -> (Session, AudioSide) {
    let (mut s, audio) = session(
        r#"{"songs":[{"name":"s","bpm":120,"clips":[]}],"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#,
    );
    s.show_mode(PlayMode::Song);
    assert_eq!(s.workspace, Workspace::Song);
    (s, audio)
}

fn length(s: &Session) -> f64 {
    s.song().unwrap().length_measures()
}

#[test]
fn follow_lets_the_view_stay_and_follow_again() {
    let (mut s, _audio) = demo_song("arrange-follow");
    assert!(!s.song_panel.is_scroll_free(), "the view follows the playhead at first");
    s.song_button(SongButton::Follow);
    assert!(s.song_panel.is_scroll_free());
    assert_eq!(s.message, "the view stays while the song plays");
    s.song_button(SongButton::Follow);
    assert!(!s.song_panel.is_scroll_free());
    assert_eq!(s.message, "the view follows the playhead");
}

#[test]
fn zoom_in_and_out_widen_and_narrow_the_measures_of_the_song_view_only() {
    let (mut s, _audio) = demo_song("arrange-zoom");
    let start = s.song_panel.zoom().units();
    s.song_button(SongButton::ZoomIn);
    let wider = s.song_panel.zoom().units();
    assert!(wider > start, "{wider} > {start}");
    s.song_button(SongButton::ZoomOut);
    s.song_button(SongButton::ZoomOut);
    assert!(s.song_panel.zoom().units() < wider);
    // Outside the song view, the buttons leave the zoom alone.
    let kept = s.song_panel.zoom();
    s.toggle_song_view();
    s.song_button(SongButton::ZoomIn);
    assert_eq!(s.song_panel.zoom(), kept);
}

#[test]
fn rewind_takes_the_cursor_to_the_first_measure_and_resume_says_when_no_lane_is_held() {
    let (mut s, _audio) = demo_song("arrange-rewind");
    s.transport.song_cursor = 5;
    s.song_button(SongButton::Rewind);
    assert_eq!(s.transport.song_cursor, 0);
    s.song_button(SongButton::ResumeAutomation);
    assert_eq!(s.message, "no lane taken back");
}

#[test]
fn export_wav_asks_where_to_write_the_song() {
    let (mut s, _audio) = demo_song("arrange-export");
    s.use_native_dialogs();
    s.song_button(SongButton::ExportWav);
    let request = s.take_file_request().expect("a dialog");
    assert_eq!(request.title(), "Export song as WAV to folder");
    assert!(matches!(request.kind(), FileKind::Save(name) if name.ends_with(".wav")), "{:?}", request.kind());
}

#[test]
fn delete_measure_removes_the_measure_at_the_playhead_in_one_undo_step() {
    let (mut s, _audio) = demo_song("arrange-delete");
    let before = length(&s);
    s.song_button(SongButton::DeleteMeasure);
    assert!(s.message.starts_with("deleted "), "{}", s.message);
    assert_eq!(length(&s), before - 1.0);
    s.undo();
    assert_eq!(length(&s), before);
}

#[test]
fn a_break_and_a_bigger_finish_change_the_song_each_one_undo_step() {
    let (mut s, _audio) = demo_song("arrange-shake");
    let song = s.song().unwrap().clone();
    for (button, said) in [(SongButton::Break, "a break at "), (SongButton::Finish, "a bigger finish over ")] {
        s.song_button(button);
        assert!(s.message.starts_with(said), "{button:?}: {}", s.message);
        assert_ne!(s.song().unwrap(), &song, "{button:?}: the song changed");
        s.undo();
        assert_eq!(s.song().unwrap(), &song, "{button:?}: undone");
    }
}

#[test]
fn on_a_song_without_clips_each_button_says_why_it_does_nothing() {
    let (mut s, _audio) = empty_song();
    let said = |s: &mut Session, button: SongButton| {
        s.song_button(button);
        s.message.clone()
    };
    assert_eq!(said(&mut s, SongButton::DeleteMeasure), "nothing there to delete");
    assert_eq!(said(&mut s, SongButton::Finish), "no clip to build a finish from");
    assert_eq!(said(&mut s, SongButton::SwapParts), "the song needs two different parts to swap");
    assert!(!said(&mut s, SongButton::Break).is_empty());
    assert_eq!(s.song().unwrap().clips, [], "nothing was added");
    s.start_song_loop();
    assert_eq!(s.message, "no clip to loop");
    s.nudge_selected_clips(1);
    assert_eq!(s.message, "no clip selected");
}
