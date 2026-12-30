//! The head of the lane (the track's name, the list of settings) is laid out
//! alike under the grid and the piano roll.

use super::session;
use crate::command::Command;
use crate::panel::{self, Id, Kind};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::view::{Shown, min_window_size};

const LIBRARY: &str = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]}]}]}"#;

#[test]
fn the_list_is_at_the_foot_of_the_bars_in_the_grid_and_in_the_piano_roll() {
    let (width, height) = min_window_size(Scale::ONE, Shown::all());
    let size = (width, height, Scale::ONE);
    let (mut s, _) = session(LIBRARY);
    s.set_size(size);
    let list = |s: &super::Session| -> Rect {
        let items = s.panel_layout(width, height, Scale::ONE).items;
        let item = panel::find(&items, Id::LaneList).expect("the lane's list");
        assert!(matches!(item.kind, Kind::Select { .. }));
        item.rect
    };
    assert_eq!(list(&s).bottom(), s.grid_layout(size).unwrap().lane_rect().bottom());
    s.run(Command::PianoRoll);
    let lane = s.roll_layout(size).lane;
    assert_eq!(list(&s).bottom(), lane.bottom());
    assert!(list(&s).y - crate::note_lane::LANE_NAME_HEIGHT >= lane.y, "room for the name above it");
}
