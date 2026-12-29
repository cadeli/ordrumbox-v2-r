//! The right-click menus: a track's switches, a step's chords, a sample of
//! the kit.

use super::session;
use crate::session::Session;

const DRUM_AND_KEYS: &str = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"},{"name":"PIANO"}]}]}"#;

fn labels(s: &Session) -> Vec<String> {
    s.chrome.widgets.dropdown().expect("a menu").labels().to_vec()
}

#[test]
fn a_chord_is_offered_in_a_menu_of_its_own_and_never_on_a_drum() {
    let (mut s, _audio) = session(DRUM_AND_KEYS);
    s.step_menu(0, 0, 0, 0, 0);
    assert!(!labels(&s).iter().any(|label| label.contains("chord")), "{:?}", labels(&s));
    s.step_menu(1, 1, 0, 0, 0);
    assert_eq!(labels(&s).iter().filter(|label| label.contains("chord")).count(), 1);
    s.pick_labelled("Add chord >");
    s.pick_labelled("minor");
    assert_eq!(s.track(1).unwrap().notes.len(), 3);
    assert!(s.track(1).unwrap().notes.iter().all(|note| note.is_at(1, 0)));

    // The piano roll's, the same.
    s.roll_grid_menu(0, 0, 40, 0, 0);
    assert!(!labels(&s).iter().any(|label| label.contains("chord")));
    s.selection.selected = Some((1, 0));
    s.roll_grid_menu(1, 8, 40, 0, 0);
    s.pick_labelled("Add chord >");
    s.pick_labelled("major");
    assert_eq!(s.track(1).unwrap().notes.len(), 6);
}

#[test]
fn a_track_s_menu_holds_its_switches_and_says_which_are_on() {
    let (mut s, _audio) = session(DRUM_AND_KEYS);
    let flags = |s: &Session| s.track(1).map(|t| (t.mute, t.solo, t.auto_mode, t.compose_lock)).unwrap();
    for (label, undo_label, expected) in [
        ("Mute", "Unmute", (true, false, false, false)),
        ("Solo", "Solo off", (false, true, false, false)),
        ("Evolve", "Evolve off", (false, false, true, false)),
        ("Lock", "Unlock", (false, false, false, true)),
    ] {
        s.track_menu(1, 0, 0);
        s.pick_labelled(label);
        assert_eq!(flags(&s), expected, "{label}");
        s.track_menu(1, 0, 0);
        s.pick_labelled(undo_label);
        assert_eq!(flags(&s), (false, false, false, false), "{undo_label}");
    }
}

#[test]
fn without_a_cursor_the_track_commands_act_on_the_track_shown_as_edited() {
    let (mut s, _audio) = session(DRUM_AND_KEYS);
    s.deselect();
    assert!(s.is_track_editor_shown() && s.focus_track().is_none());
    let menus = s.menu_state();
    assert!(menus.edited_track.is_some() && menus.can_remove_track);
    s.toggle_lock();
    assert!(s.track(0).unwrap().compose_lock, "the track editor shows KICK");
    s.deselect();
    s.remove_track();
    assert_eq!(s.pattern().unwrap().tracks.len(), 1);
}
