//! Tests of the search of the menus.

use super::*;
use crate::edge::Edge;
use crate::menu::{MenuState, menus};
use crate::view::Shown;
use crate::view::min_window_size;

fn state() -> MenuState {
    MenuState { has_pattern: true, has_songs: true, can_render: true, kit_count: 2, ..MenuState::default() }
}

fn commands(query: &str) -> Vec<Command> {
    find(&menus(&state()), query).iter().map(|found| found.command).collect()
}

fn layout() -> SearchLayout {
    SearchLayout::new(1100, 800, Scale::ONE)
}

fn typed(search: &mut MenuSearch, menus: &[Menu], text: &str) {
    for c in text.chars() {
        assert_eq!(search.key(&OverlayKey::Letter(c), menus, &layout()), Outcome::Searching);
    }
}

#[test]
fn every_word_typed_must_be_there_in_any_order_and_case() {
    assert_eq!(commands("MIDI song"), [Command::ExportSongMidi]);
    assert_eq!(commands("quant"), [Command::Quantize]);
    assert!(commands("no such thing").is_empty());
    // The menu's name counts: every command of the Kit menu answers.
    assert!(commands("kit normal").contains(&Command::NormalizeKit));
}

#[test]
fn a_name_that_starts_with_the_text_comes_first() {
    let found = commands("export");
    assert_eq!(found.first(), Some(&Command::ExportSong));
    assert_eq!(commands("song").first(), Some(&Command::SongView));
    // "ew" is inside "new" and "view" only: found all the same.
    assert!(commands("ew pat").contains(&Command::NewPattern));
}

#[test]
fn a_command_that_can_run_comes_before_one_that_cannot() {
    let menus = menus(&MenuState { can_render: false, ..state() });
    let found = find(&menus, "export song");
    assert_eq!(found[0].runnable(), Some(Command::ExportSongMidi), "the WAV export is greyed out");
    assert!(found.iter().any(|line| line.command == Command::ExportSongWav));
}

#[test]
fn nothing_typed_lists_every_command_once_but_the_search() {
    let all = commands("");
    let unique: std::collections::HashSet<_> = all.iter().collect();
    assert_eq!(unique.len(), all.len());
    assert!(all.contains(&Command::SongView) && !all.contains(&Command::SearchMenus));
}

#[test]
fn enter_runs_the_command_chosen_and_not_one_that_cannot_run() {
    let menus = menus(&state());
    let mut search = MenuSearch::default();
    typed(&mut search, &menus, "export song");
    search.key(&OverlayKey::Move(1), &menus, &layout());
    let second = find(&menus, "export song")[1].command;
    assert_eq!(search.key(&OverlayKey::Enter, &menus, &layout()), Outcome::Run(second));
    let mut search = MenuSearch::default();
    typed(&mut search, &menus, "undo");
    assert_eq!(search.key(&OverlayKey::Enter, &menus, &layout()), Outcome::Searching, "nothing to undo");
    typed(&mut search, &menus, "zzz");
    assert_eq!(search.key(&OverlayKey::Enter, &menus, &layout()), Outcome::Searching, "nothing found");
    assert_eq!(search.key(&OverlayKey::Escape, &menus, &layout()), Outcome::Close);
}

#[test]
fn the_row_chosen_stays_in_sight_and_a_letter_goes_back_to_the_first() {
    let menus = menus(&state());
    let count = find(&menus, "").len();
    let mut search = MenuSearch::default();
    search.key(&OverlayKey::Edge(Edge::End), &menus, &layout());
    assert_eq!((search.row, search.first_row), (count - 1, count - layout().row_count));
    typed(&mut search, &menus, "a");
    assert_eq!((search.row, search.first_row), (0, 0));
}

#[test]
fn a_click_runs_the_command_under_it_and_closes_outside_the_panel() {
    let menus = menus(&state());
    let mut search = MenuSearch::default();
    typed(&mut search, &menus, "metronome");
    let row = layout().row(0);
    assert_eq!(search.click(&menus, &layout(), row.x + 5, row.y + 5), Outcome::Run(Command::Metronome));
    let empty = layout().row(5);
    assert_eq!(search.click(&menus, &layout(), empty.x + 5, empty.y + 5), Outcome::Searching);
    assert_eq!(search.click(&menus, &layout(), 1, 1), Outcome::Close);
}

#[test]
fn the_panel_fits_the_smallest_window_at_every_scale() {
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let (width, height) = min_window_size(scale, Shown::all());
        let layout = SearchLayout::new(width, height, scale);
        assert!(Rect::new(0, 0, width, height).contains_rect(layout.panel), "scale {scale}");
        assert!(layout.panel.contains_rect(layout.rows) && layout.row_count >= 8, "scale {scale}");
    }
}
