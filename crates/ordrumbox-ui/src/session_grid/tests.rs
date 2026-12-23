use super::super::session_panel::PanelKey;
use super::super::session_selection::NoteFocus;
use super::*;
use crate::command::Command;
use ordrumbox_core::Library;
use ordrumbox_core::instruments::catalog;

use crate::test_support::{SIZE, click};

fn session() -> Session {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]},{"name":"SNARE"}]}]}"#)
            .unwrap();
    let mut session = Session::for_tests(library);
    session.set_size(SIZE);
    session
}

#[test]
fn a_random_note_stays_within_the_track_s_range() {
    let text = r#"{"patterns":[{"tracks":[{"name":"SNARE","pitchRange":0},{"name":"HAT","pitchRange":2.5}]}]}"#;
    let (library, _) = Library::parse(text).unwrap();
    let mut s = Session::for_tests(library);
    for (t, range) in [(0, 0.0), (1, 2.0)] {
        for beat in 0..4 {
            s.add_random_note(t, beat, 0);
            let (_, n) = s.selection.selected.unwrap();
            let pitch = s.editor.library().patterns[0].tracks[t].notes[n].pitch;
            assert!(pitch.fract() == 0.0 && pitch.abs() <= range, "track {t}: {pitch}");
        }
    }
}

/// The menu open, its labels.
fn labels(s: &Session) -> Vec<String> {
    s.chrome.widgets.dropdown().map(|d| d.labels().to_vec()).unwrap_or_default()
}

/// The titles of the menus shown, the top one last.
fn menu_titles(s: &Session) -> Vec<String> {
    let mut titles = Vec::new();
    let mut menu = s.chrome.widgets.dropdown();
    while let Some(m) = menu {
        titles.insert(0, m.title().unwrap_or_default().to_owned());
        menu = m.parent();
    }
    titles
}

/// The first pixel of the window, row by row, where `is_wanted` holds.
fn first_pixel(is_wanted: impl Fn(i32, i32) -> bool) -> Option<(i32, i32)> {
    (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y))).find(|&(x, y)| is_wanted(x, y))
}

fn track_names(s: &Session) -> Vec<String> {
    s.pattern().unwrap().tracks.iter().map(|t| t.name.clone()).collect()
}

#[test]
fn the_add_track_menus_name_the_track_after_the_instrument() {
    let mut s = session();
    let before = s.pattern().unwrap().tracks.len();
    s.add_track_menu(30, 40);
    assert_eq!(labels(&s).len(), catalog().categories.len());
    s.pick_labelled("Hats & cymbals >");
    assert_eq!(labels(&s), ["CHH", "CHHK", "OHH", "CYM", "CRASH", "RIDE"]);
    assert_eq!(menu_titles(&s), ["Add track", "Hats & cymbals"], "the categories stay shown");
    s.pick_labelled("OHH");
    assert!(s.chrome.widgets.dropdown().is_none(), "every menu closes");
    assert_eq!(track_names(&s).len(), before + 1);
    assert_eq!(track_names(&s)[before], "OHH");
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(before));
}

#[test]
fn a_submenu_opens_beside_its_menu_and_goes_back_to_it() {
    let mut s = session();
    let (width, height, scale) = SIZE;
    s.add_track_menu(30, 40);
    s.pick_labelled("Toms >");
    let d = s.chrome.widgets.dropdown().unwrap();
    let (parent, child) = (d.parent().unwrap().rect(width, height, scale), d.rect(width, height, scale));
    assert_eq!(child.x, parent.right(), "on the right of the categories");
    // A click on another category of the menu above: its instruments instead.
    let hats = catalog().categories.iter().position(|(c, _)| c == "Hats & cymbals").unwrap();
    let y = parent.y + 2 * scale + (hats as i32 + 1) * crate::panel::dropdown::menu_row_height(scale) + scale.px();
    assert!(click(&mut s, parent.x + 4, y));
    assert_eq!(menu_titles(&s), ["Add track", "Hats & cymbals"]);
    // Left (or Escape) goes back a menu, Right opens the highlighted category again.
    s.panel_key(SIZE, PanelKey::Left, false, false);
    assert_eq!(menu_titles(&s), ["Add track"]);
    s.panel_key(SIZE, PanelKey::Right, false, false);
    assert_eq!(menu_titles(&s), ["Add track", "Hats & cymbals"]);
    s.panel_key(SIZE, PanelKey::Escape, false, false);
    s.panel_key(SIZE, PanelKey::Escape, false, false);
    assert!(s.chrome.widgets.dropdown().is_none());
    // Near the right edge, it opens on the left.
    s.add_track_menu(width, 40);
    s.pick_labelled("Toms >");
    let d = s.chrome.widgets.dropdown().unwrap();
    let (parent, child) = (d.parent().unwrap().rect(width, height, scale), d.rect(width, height, scale));
    assert_eq!(child.right(), parent.x);
}

#[test]
fn the_track_menu_pattern_menu_and_shortcut_add_tracks() {
    let mut s = session();
    let before = s.pattern().unwrap().tracks.len();
    s.track_menu(0, 10, 10);
    s.pick_labelled("Add track >");
    s.pick_labelled("Toms >");
    assert_eq!(menu_titles(&s), ["KICK", "Add track", "Toms"]);
    s.pick_labelled("LO_TOM");
    s.run(Command::ChooseTrack);
    s.pick_labelled("Bass & keys >");
    s.pick_labelled("PIANO");
    s.run(Command::AddTrack);
    assert!(s.chrome.widgets.dropdown().is_none(), "the shortcut asks nothing");
    assert_eq!(track_names(&s)[before..], ["LO_TOM", "PIANO", "KICK 2"], "a name taken gets a number");
}

#[test]
fn rename_track_offers_the_instruments_or_a_free_name() {
    let mut s = session();
    let before = s.pattern().unwrap().tracks.len();
    s.track_menu(1, 10, 10);
    s.pick_labelled("Rename track >");
    assert_eq!(labels(&s).last().map(String::as_str), Some("Free name..."));
    s.pick_labelled("Percussion >");
    s.pick_labelled("COWBELL");
    assert_eq!(track_names(&s)[1], "COWBELL");
    assert_eq!(track_names(&s).len(), before, "renamed, not added");
    s.track_menu(1, 10, 10);
    s.pick_labelled("Rename track >");
    s.pick_labelled("Free name...");
    assert!(s.chrome.widgets.dropdown().is_none());
    assert_eq!(s.chrome.widgets.entry().map(|e| (e.id(), e.text())), Some((Id::TrackName(1), "COWBELL")));
}

#[test]
fn the_track_menu_copies_duplicates_and_deletes() {
    let mut s = session();
    let count = s.pattern().unwrap().tracks.len();
    s.track_menu(0, 10, 10);
    assert!(!labels(&s).contains(&"Paste track".to_owned()), "nothing copied yet");
    s.pick_labelled("Duplicate track");
    assert_eq!(s.pattern().unwrap().tracks.len(), count + 1);
    assert!(s.message.starts_with("duplicated track as"), "{}", s.message);
    s.track_menu(0, 10, 10);
    s.pick_labelled("Copy track");
    s.track_menu(0, 10, 10);
    s.pick_labelled("Paste track");
    assert_eq!(s.pattern().unwrap().tracks.len(), count + 2);
    s.track_menu(1, 10, 10);
    s.pick_labelled("Delete track");
    assert_eq!(s.pattern().unwrap().tracks.len(), count + 1);
}

#[test]
fn the_track_menu_moves_up_and_down() {
    let mut s = session();
    s.track_menu(0, 10, 10);
    assert!(!labels(&s).contains(&"Move up".to_owned()), "the first track goes no higher");
    s.selection.cursor = Some(StepAt { track: 0, beat: 1, step: 0 });
    s.pick_labelled("Move down");
    assert_eq!(track_names(&s), ["SNARE", "KICK"]);
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(1), "the cursor follows the track");
    assert_eq!(s.message, "Move track KICK");
    s.track_menu(1, 10, 10);
    assert!(!labels(&s).contains(&"Move down".to_owned()), "the last track goes no lower");
    s.pick_labelled("Move up");
    assert_eq!(track_names(&s), ["KICK", "SNARE"]);
}

#[test]
fn a_click_adds_a_note_then_selects_it_and_delete_removes_it() {
    let mut s = session();
    let count = |s: &Session| s.pattern().unwrap().tracks[0].notes.iter().filter(|n| n.beat == 3).count();
    let cell = Spot::Cell { track: 0, beat: 3, step: 0 };
    s.click(cell);
    assert_eq!(count(&s), 1, "on");
    s.click(cell);
    assert_eq!(count(&s), 1, "a second click keeps it");
    assert!(s.selection.selected.is_some_and(|(t, _)| t == 0));
    // Of a step holding two notes, Delete removes the selected one, in one undo step.
    s.editor.add_note(0, 0, 3, 0, 7.0);
    s.delete_selection();
    assert_eq!(count(&s), 1);
    assert!(s.chrome.overlay.is_none(), "no confirmation");
    s.run(Command::Undo);
    assert_eq!(count(&s), 2);
    // Shift+click: selected for the note editor, nothing removed.
    s.select_step_note(0, 3, 0);
    assert!(s.selection.selected.is_some_and(|(t, _)| t == 0));
    assert_eq!(count(&s), 2);
    assert_eq!(s.selection.cursor, Some(StepAt { track: 0, beat: 3, step: 0 }));
}

#[test]
fn the_button_under_the_rows_adds_a_track() {
    let mut s = session();
    let before = s.pattern().unwrap().tracks.len();
    let rect = s.grid_layout(SIZE).expect("the grid is shown").add_track_rect();
    let last = s.grid_layout(SIZE).unwrap().row_top(before - 1);
    assert!(rect.y > last, "under the last row");
    let spot = s.grid_spot_at(SIZE, rect.x + rect.w / 2, rect.y + rect.h / 2);
    assert_eq!(spot, Some(Spot::AddTrack));
    s.click(Spot::AddTrack);
    assert_eq!(s.pattern().unwrap().tracks.len(), before, "it asks for the instrument first");
    s.pick_labelled("Kick & snare >");
    s.pick_labelled("SNARE");
    assert_eq!(s.pattern().unwrap().tracks.len(), before + 1);
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(before), "the cursor goes to the new track");
    let rect = s.grid_layout(SIZE).unwrap().add_track_rect();
    assert_eq!(s.grid_spot_at(SIZE, rect.x + 1, rect.y + 1), Some(Spot::AddTrack), "it moves down with the rows");
}

#[test]
fn a_double_click_on_a_track_name_opens_the_piano_roll_on_it() {
    let mut s = session();
    // Two presses on two names: no double-click.
    for t in [0, 1] {
        s.click(Spot::Name(t));
        s.press_track_name(t, 10, 10);
        s.track_release(SIZE);
    }
    assert!(!s.piano_roll_open());
    // The second press on the same name, soon after.
    s.click(Spot::Name(1));
    s.press_track_name(1, 10, 10);
    assert!(s.piano_roll_open());
    assert_eq!(s.editor_track(), Some(1));
    assert!(s.chrome.grid_hold.is_none(), "no drag starts");
}

#[test]
fn a_track_dragged_by_its_name_moves() {
    let mut s = session();
    let layout = s.grid_layout(SIZE).expect("the grid is shown");
    let pattern = s.pattern().unwrap().clone();
    let at = |t: usize| first_pixel(|x, y| layout.spot_at(&pattern, x, y) == Some(Spot::Name(t))).expect("a name");
    let ((x0, y0), (x1, y1)) = (at(0), at(1));
    s.click(Spot::Name(0));
    s.press_track_drag(0, x0, y0);
    assert!(!s.track_drag_move(x0, y0 + 1), "a small move is still a click");
    assert!(s.track_drag_move(x1, y1));
    assert_eq!(s.track_drop(SIZE), Some((0, 1)));
    assert!(s.track_release(SIZE));
    assert_eq!(track_names(&s), ["SNARE", "KICK"]);
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(1));
    s.press_track_drag(1, x1, y1);
    assert!(!s.track_release(SIZE), "a click moves nothing");
    s.undo();
    assert_eq!(s.pattern().unwrap().tracks[0].name, "KICK");
}

#[test]
fn the_step_menu_adds_copies_pastes_and_deletes() {
    let mut s = session();
    s.editor.clear_track(s.pattern_index, 0);
    s.step_menu(0, 1, 0, 10, 10);
    assert_eq!(labels(&s)[..2], ["Copy notes", "Add random note"]);
    assert_eq!(labels(&s).len(), 2 + Chord::ALL.len());
    s.pick_labelled("Add random note");
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(0));
    assert_eq!(
        s.selection.note_focus,
        Some(NoteFocus::Step { track: 0, beat: 1, step: 0 }),
        "the note editor follows the picked step"
    );
    assert!(s.selection.selected.is_some_and(|(t, _)| t == 0));
    let note = s.track(0).unwrap().notes[0].clone();
    assert_eq!((note.beat, note.step), (1, 0));
    let range = s.track(0).unwrap().pitch_range.max(1.0);
    assert!(note.pitch.abs() <= range, "{}", note.pitch);
    s.step_menu(0, 1, 0, 10, 10);
    s.pick_labelled("Copy notes");
    s.step_menu(0, 2, 0, 10, 10);
    s.pick_labelled("Paste notes");
    assert_eq!(s.track(0).unwrap().notes.len(), 2);
    s.step_menu(0, 1, 0, 10, 10);
    s.pick_labelled("Delete notes");
    assert_eq!(s.track(0).unwrap().notes.len(), 1);
    assert_eq!(s.message, format!("deleted 1 note on KICK at beat 2.1 ({}+Z: undo)", crate::menu::command_label()));
}

#[test]
fn the_track_menu_sets_the_steps_per_beat_and_the_loop_length() {
    let mut s = session();
    s.track_menu(0, 10, 10);
    s.pick_labelled("Steps per beat >");
    assert!(labels(&s).contains(&"4 (16ths) *".to_owned()), "the current one is marked: {:?}", labels(&s));
    s.pick_labelled("3 (triplets)");
    assert_eq!(s.track(0).unwrap().steps_per_beat, 3);
    s.track_menu(0, 10, 10);
    s.pick_labelled("Loop length >");
    assert_eq!(labels(&s)[0], "Whole track (12 steps) *");
    s.pick_labelled("2 beats (6 steps)");
    assert_eq!(s.track(0).unwrap().loop_steps, Some(6));
    s.undo();
    assert_eq!(s.track(0).unwrap().loop_steps, None, "one undo step");
    s.undo();
    assert_eq!(s.track(0).unwrap().steps_per_beat, 4);
}

#[test]
fn a_right_click_on_a_name_or_a_step_opens_its_menu() {
    let mut s = session();
    let layout = s.grid_layout(SIZE).expect("the grid is shown");
    let pattern = s.pattern().unwrap().clone();
    let name = first_pixel(|x, y| layout.spot_at(&pattern, x, y) == Some(Spot::Name(0)));
    let cell = first_pixel(|x, y| matches!(layout.spot_at(&pattern, x, y), Some(Spot::Cell { track: 0, .. })));
    let (x, y) = name.expect("a track name");
    assert!(s.grid_menu(SIZE, x, y));
    assert_eq!(
        s.chrome.widgets.dropdown().and_then(|d| d.title().map(str::to_owned)),
        Some(pattern.tracks[0].name.clone())
    );
    let (x, y) = cell.expect("a step");
    assert!(s.grid_menu(SIZE, x, y));
    assert!(labels(&s).contains(&"Add random note".to_owned()));
    assert!(!s.grid_menu(SIZE, 0, 0), "the menu bar is not the grid");
}

#[test]
fn every_click_on_a_track_row_selects_its_track() {
    let mut s = session();
    let rows = [Spot::Mute(1), Spot::Solo(1), Spot::Auto(1), Spot::Lock(1), Spot::Name(1), Spot::Row(1)];
    for spot in rows {
        s.click(Spot::Name(0));
        assert_eq!(s.editor_track(), Some(0));
        s.click(spot);
        assert_eq!(s.selection.cursor.map(|c| c.track), Some(1), "{spot:?}");
        assert_eq!(s.selection.note_focus, Some(NoteFocus::Track(1)), "{spot:?}");
        assert_eq!(s.editor_track(), Some(1), "{spot:?}");
    }
    // The volume slider of row 1 is a panel item: its press selects the row too.
    s.click(Spot::Name(0));
    let (x, y) = s.grid_layout(SIZE).unwrap().volume_rect(1).center();
    assert!(click(&mut s, x, y));
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(1));
    assert_eq!(s.editor_track(), Some(1));
    s.mouse_up();
}

#[test]
fn a_switch_or_the_volume_of_the_cursor_s_track_leaves_the_cursor() {
    let mut s = session();
    let at = StepAt { track: 1, beat: 2, step: 0 };
    s.click(Spot::Cell { track: at.track, beat: at.beat, step: at.step });
    let selected = s.selection.selected;
    for spot in [Spot::Mute(1), Spot::Mute(1), Spot::Solo(1), Spot::Solo(1), Spot::Name(1)] {
        s.click(spot);
        assert_eq!(s.selection.cursor, Some(at), "{spot:?}");
        assert_eq!(s.selection.selected, selected, "{spot:?}");
    }
    let (x, y) = s.grid_layout(SIZE).unwrap().volume_rect(1).center();
    assert!(click(&mut s, x, y));
    s.mouse_up();
    assert_eq!(s.selection.cursor, Some(at), "the volume slider");
}

#[test]
fn a_right_click_and_a_track_menu_action_select_its_track() {
    let mut s = session();
    let layout = s.grid_layout(SIZE).expect("the grid is shown");
    let pattern = s.pattern().unwrap().clone();
    let name = first_pixel(|x, y| layout.spot_at(&pattern, x, y) == Some(Spot::Name(1))).expect("SNARE's name");
    assert!(s.grid_menu(SIZE, name.0, name.1));
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(1));
    assert_eq!(s.selection.note_focus, Some(NoteFocus::Track(1)));
    assert_eq!(s.editor_track(), Some(1));
    // A right-click on a step of KICK selects that track, its step and its note.
    let cell = first_pixel(|x, y| layout.spot_at(&pattern, x, y) == Some(Spot::Cell { track: 0, beat: 0, step: 0 }))
        .expect("KICK's first step");
    assert!(s.grid_menu(SIZE, cell.0, cell.1));
    assert_eq!(s.selection.cursor, Some(StepAt { track: 0, beat: 0, step: 0 }));
    assert_eq!(s.selection.note_focus, Some(NoteFocus::Step { track: 0, beat: 0, step: 0 }));
    assert!(s.selection.selected.is_some_and(|(t, _)| t == 0), "the note under the pointer");
    assert_eq!(s.editor_track(), Some(0));
    // A right-click around the volume slider selects the track and opens its menu.
    s.click(Spot::Name(0));
    let grid_left = layout.cell_rect(0, 0, 0, &pattern.tracks[0]).unwrap().x;
    let beside = (grid_left - 2, layout.volume_rect(1).y + 2);
    assert_eq!(layout.spot_at(&pattern, beside.0, beside.1), Some(Spot::Row(1)));
    assert!(s.grid_menu(SIZE, beside.0, beside.1));
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(1));
    assert_eq!(s.selection.note_focus, Some(NoteFocus::Track(1)));
    assert_eq!(s.chrome.widgets.dropdown().and_then(|d| d.title().map(str::to_owned)), Some("SNARE".to_owned()));
    // An action of a track's menu selects the track before it runs.
    s.click(Spot::Name(0));
    s.track_menu(1, 10, 10);
    s.pick_labelled("Clear notes");
    assert_eq!(s.selection.cursor.map(|c| c.track), Some(1));
    assert_eq!(s.selection.note_focus, Some(NoteFocus::Track(1)));
    assert_eq!(s.editor_track(), Some(1));
}

#[test]
fn a_press_around_a_row_s_controls_reaches_the_row() {
    use crate::ui::Ui;
    use crate::ui_input::Button;

    let mut ui = Ui::new(session());
    let (w, h) = ui.needed_size();
    ui.set_size(w, h, Scale::ONE);
    let layout = ui.session.grid_layout((w, h, Scale::ONE)).unwrap();
    let grid_left = layout.cell_rect(0, 0, 0, ui.session.track(0).unwrap()).unwrap().x;
    let spots = [
        ((grid_left - 2, layout.volume_rect(1).center().1), 1, "right of the volume slider"),
        ((layout.rows_area().x + 1, layout.row_top(0) + 1), 0, "above the switch boxes"),
        ((layout.rows_area().x - 2, layout.row_top(1) + 4), 1, "the VU stripe"),
    ];
    for ((x, y), track, place) in spots {
        assert_eq!(layout.spot_at(ui.session.pattern().unwrap(), x, y), Some(Spot::Row(track)), "{place}");
        ui.session.click(Spot::Name(1 - track));
        ui.pointer_moved(f64::from(x), f64::from(y));
        assert!(ui.pointer_pressed(Button::Left), "{place}");
        ui.pointer_released(Button::Left);
        assert_eq!(ui.session.editor_track(), Some(track), "{place}");
    }
}
