use super::super::session_song::tests::session;
use super::*;
use crate::panel::StageFace;
use crate::test_support::SIZE;

#[test]
fn every_control_of_jam_can_be_bound_to_a_controller() {
    let mut s = session();
    s.toggle_stage();
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    let ids: Vec<Id> = layout.items.iter().filter_map(|item| item.id).collect();
    let of_the_header = [
        Id::Transport,
        Id::Bpm,
        Id::Panic,
        Id::Master("volume"),
        Id::Command(Command::Record),
        Id::Command(Command::Metronome),
        Id::Command(Command::TapTempo),
        Id::Command(Command::PreviousPattern),
        Id::Command(Command::NextPattern),
    ];
    for id in of_the_header {
        assert!(ids.contains(&id) && control_of(id).is_some(), "{id:?}");
    }
    let strip_top = crate::frame::body_top(SIZE.2);
    let own = layout.items.iter().filter(|item| item.rect.y >= strip_top).filter_map(|item| item.id);
    let own: Vec<Id> = own.collect();
    assert!(own.len() >= 24, "{own:?}");
    // What the window shows, and how it is listened to, is no control of a set.
    let of_the_window =
        [JamControl::Learn, JamControl::Face(StageFace::Tracks), JamControl::Face(StageFace::Pedals)].map(Id::Jam);
    let of_the_window = [&of_the_window[..], &[Id::Command(Command::Binaural)]].concat();
    for id in own {
        assert_eq!(control_of(id).is_none(), of_the_window.contains(&id), "{id:?}");
    }
}
