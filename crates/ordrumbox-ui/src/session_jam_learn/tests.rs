use super::super::session_jam::{JAM, MIX};
use super::super::session_song::tests::session;
use super::*;
use crate::test_support::SIZE;

#[test]
fn every_control_of_jam_can_be_bound_to_a_controller() {
    let mut s = session();
    s.toggle_jam();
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
    for id in own {
        assert_eq!(control_of(id).is_none(), id == Id::Jam(JamControl::Learn), "{id:?}");
    }
}

#[test]
fn the_stage_s_switch_goes_to_jam_and_back() {
    let mut s = session();
    s.toggle_stage();
    s.select_stage_side(MIX);
    assert!(s.is_stage_open());
    s.select_stage_side(JAM);
    assert!(s.is_jam_open());
    s.select_stage_side(MIX);
    assert!(s.is_stage_open());
}
