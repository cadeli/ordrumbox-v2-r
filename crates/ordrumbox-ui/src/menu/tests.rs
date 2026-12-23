//! Tests of menu.

use super::*;

use super::draw::{LIBRARY_CHARS, library_field, search_title};
use crate::canvas::char_width;

use crate::scale::Scale;

fn state() -> MenuState {
    MenuState { has_pattern: true, kit_count: 2, undo: Some("Add note".into()), ..MenuState::default() }
}

#[test]
fn the_library_keeps_its_place_right_of_the_titles() {
    let menus = menus(&state());
    let (search_x, search_w) = search_title(&menus, Scale::ONE);
    let titles_end = search_x + search_w;
    for width in [200, 400, 700, 1100, 2000] {
        let (x, field) = library_field(&menus, width, Scale::ONE);
        assert!(field >= 0 && x + field <= width, "{width}: {x} {field}");
        assert!(field == 0 || x > titles_end, "{width}: over the titles");
    }
    // Wide enough: the full field, whatever the name and the state.
    let (_, field) = library_field(&menus, 1100, Scale::ONE);
    assert_eq!(field, LIBRARY_CHARS * char_width(Scale::ONE));
}

#[test]
fn the_arrows_go_through_what_can_run_and_round_again() {
    let menus = menus(&state());
    for (m, menu) in menus.iter().enumerate() {
        let runnable: Vec<Command> = menu.items.iter().filter_map(Item::runnable).collect();
        let first = Open::with_first_item(&menus, m);
        let mut open = first;
        for command in &runnable {
            assert_eq!(open.command(&menus), Some(*command), "{}", menu.title);
            open = open.step(&menus, 1);
        }
        assert_eq!(open, first, "{}: round again", menu.title);
        // Up from the first, and End: the last; Home: the first.
        let last = first.step(&menus, -1);
        assert_eq!(last.command(&menus), runnable.last().copied(), "{}", menu.title);
        assert_eq!((first.step_to(&menus, Edge::End), last.step_to(&menus, Edge::Start)), (last, first));
    }
    // The titles go round too.
    assert_eq!(Open::with_first_item(&menus, 0).switch(&menus, -1).menu, menus.len() - 1);
}

#[test]
fn a_project_is_opened_once_one_is_saved() {
    let can_open = |has_saved_projects: bool| {
        let menus = menus(&MenuState { has_saved_projects, ..state() });
        menus.iter().flat_map(|m| &m.items).any(|item| item.runnable() == Some(Command::LoadProject))
    };
    assert!(!can_open(false) && can_open(true));
}

#[test]
fn a_letter_skips_what_cannot_run() {
    let menus = menus(&state());
    let edit = menus.iter().position(|m| m.title == "Edit").unwrap();
    let open = Open::with_first_item(&menus, edit);
    // Paste is greyed out: P goes to Preferences, in either case.
    assert_eq!(open.jump(&menus, 'p').command(&menus), Some(Command::Preferences));
    assert_eq!(open.jump(&menus, 'P').command(&menus), Some(Command::Preferences));
    // Redo is greyed out, and the only R: the highlight stays.
    assert_eq!(open.jump(&menus, 'r'), open);
}

#[test]
fn every_file_command_is_in_the_file_menu() {
    let all = MenuState {
        can_save_project: true,
        has_saved_projects: true,
        has_kit_sample: true,
        has_songs: true,
        ..state()
    };
    let menus = menus(&MenuState { has_starter: true, has_user_folder: true, ..all });
    use Command as C;
    let file_commands = [
        C::SaveProject,
        C::SaveProjectAs,
        C::LoadProject,
        C::ExportSong,
        C::ImportSong,
        C::ImportProject,
        C::ImportMidi,
        C::ExportMidi,
        C::ExportSongMidi,
        C::ExportLibrary,
        C::ImportLibrary,
        C::StarterLibrary,
        C::BackUpUserData,
        C::RestoreUserData,
        C::ChangeUserFolder,
        C::DefaultUserFolder,
        C::OpenUserFolder,
    ];
    for menu in &menus {
        for item in &menu.items {
            if let Item::Command { command, .. } = item
                && file_commands.contains(command)
            {
                assert_eq!(menu.title, "File", "{command:?}");
            }
        }
    }
    let file: Vec<Command> = menus[0].items.iter().filter_map(Item::runnable).collect();
    for command in file_commands {
        assert!(file.contains(&command), "{command:?}");
    }
}

#[test]
fn the_bar_ends_with_the_search_of_the_menus() {
    let menus = menus(&state());
    let (x, w) = search_title(&menus, Scale::ONE);
    let at = |x| spot_at(&menus, None, Scale::ONE, x, 5);
    assert_eq!(at(x - 1), Some(Spot::Title(menus.len() - 1)));
    assert_eq!((at(x), at(x + w - 1)), (Some(Spot::Search), Some(Spot::Search)));
    assert_eq!(at(x + w), Some(Spot::Bar));
}
