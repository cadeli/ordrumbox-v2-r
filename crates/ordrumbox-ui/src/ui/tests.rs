//! Tests of ui.

use super::keys::*;
use super::*;
use crate::command::Command;
use crate::menu::{self, MenuState};
use crate::panel::ViewButton;
use crate::session::PerformControl;
use crate::ui_input::{Key, KeyEvent, Modifiers};

/// What the tests' refused action says.
const REFUSAL: &str = "select a track first";

/// `text` said by an input, as an action that changes nothing does; whether to redraw.
fn say(ui: &mut Ui, text: &'static str) -> bool {
    ui.input(|ui| {
        ui.session.say(text);
        false
    })
}

/// A `Ui` on a library of one pattern with one KICK track.
fn one_track_ui() -> Ui {
    let library =
        ordrumbox_core::Library::parse(r#"{"patterns":[{"name":"demo","tracks":[{"name":"KICK"}]}]}"#).unwrap().0;
    let mut ui = Ui::new(Session::for_tests(library));
    let (width, height) = ui.needed_size();
    ui.set_size(width, height, Scale::ONE);
    ui
}

#[test]
fn a_letter_on_a_switch_box_is_its_key() {
    use crate::track_switches::TrackBox;
    let boxes = [
        (TrackBox::Mute, Some(Command::Mute)),
        (TrackBox::Solo, Some(Command::Solo)),
        (TrackBox::Auto, None),
        (TrackBox::Lock, None),
    ];
    for (b, command) in boxes {
        let mut chars = b.label().chars();
        let letter = chars.next().filter(|c| c.is_ascii_uppercase() && chars.next().is_none());
        match (letter, command) {
            (Some(c), Some(_)) => assert_eq!(shortcut(Key::Letter(c), Modifiers::default()), command, "{b:?}"),
            (None, None) => {}
            _ => panic!("{b:?} shows {:?}: a letter only where it is the box's key", b.label()),
        }
    }
}

#[test]
fn shortcuts_follow_the_command_modifier() {
    let shortcut = |key, shift, control| shortcut(key, Modifiers { shift, control, ..Modifiers::default() });
    assert_eq!(shortcut(Key::Letter('Z'), false, true), Some(Command::Undo));
    assert_eq!(shortcut(Key::Letter('Z'), true, true), Some(Command::Redo));
    assert_eq!(shortcut(Key::Letter('Z'), false, false), None, "on the play keys of AZERTY");
    assert_eq!(shortcut(Key::Letter('A'), false, false), None, "on the play keys of AZERTY");
    // Ctrl+- and Ctrl+= zoom, main row and keypad alike; the pattern length has no key.
    assert_eq!(shortcut(Key::Minus, false, true), Some(Command::ZoomOut));
    assert_eq!(shortcut(Key::Equal, false, true), Some(Command::ZoomIn));
    assert_eq!(shortcut(Key::NumpadSubtract, false, true), Some(Command::ZoomOut));
    assert_eq!(shortcut(Key::NumpadAdd, false, true), Some(Command::ZoomIn));
    assert_eq!(shortcut(Key::Minus, true, true), Some(Command::ZoomOut));
    assert_eq!(shortcut(Key::Equal, true, true), Some(Command::ZoomIn));
    assert_eq!(shortcut(Key::Digit(0), false, true), Some(Command::ZoomReset));
    // Ctrl+1 to Ctrl+8 show the views in the order of the header's buttons, as the menus say.
    for (n, view) in (1..).zip(ViewButton::ALL) {
        assert_eq!(shortcut(Key::Digit(n), false, true), Some(view.command()), "Ctrl+{n}");
        assert!(crate::menu::written(view.command()).ends_with(&format!("Ctrl+{n}")), "{view:?}");
    }
    assert_eq!(shortcut(Key::Digit(9), false, true), Some(Command::TrackEditor));
    assert_eq!(shortcut(Key::Letter('N'), true, true), Some(Command::NoteEditor));
    assert_eq!(shortcut(Key::F(3), false, false), Some(Command::SongView));
    assert_eq!(shortcut(Key::Letter('L'), false, false), Some(Command::ToggleAccent));
    assert_eq!(shortcut(Key::Letter('S'), false, true), Some(Command::Save));
    assert_eq!(shortcut(Key::Letter('S'), true, true), Some(Command::ExportPatternJson));
    // Ctrl+O loads a song (O alone hears track 9); importing a MIDI file has no key.
    assert_eq!(shortcut(Key::Letter('O'), false, true), Some(Command::LoadProject));
    assert_eq!(shortcut(Key::Letter('O'), false, false), None);
    // Solo and mute of the focused track, as every DAW spells them.
    assert_eq!(shortcut(Key::Letter('S'), false, false), Some(Command::Solo));
    assert_eq!(shortcut(Key::Letter('M'), false, false), Some(Command::Mute));
    for (letter, command) in [
        ('B', Command::GeneratePattern),
        ('C', Command::NextColorScheme),
        ('D', Command::GenerateDrums),
        ('G', Command::SelectRandomKit),
        ('H', Command::ConvertToSynth),
        ('J', Command::AutoAssignAll),
        ('K', Command::RandomSamples),
        ('X', Command::RandomTrack),
    ] {
        assert_eq!(shortcut(Key::Letter(letter), true, false), Some(command), "Shift+{letter}");
        assert_eq!(shortcut(Key::Letter(letter), false, false), None, "{letter} alone");
        assert!(shift_hint(Key::Letter(letter)).is_some(), "{letter} says to hold Shift");
    }
}

#[test]
fn the_play_rows_stay_put_and_other_keys_follow_the_layout() {
    let mut ui = one_track_ui();
    let press = |key, c| KeyEvent { key, pressed: true, repeat: false, text: None, unmodified: Some(c) };
    let bpm = ui.session.tempo();
    // AZERTY's `-` is on the 6: alone, it mutes track 6; with Ctrl, it zooms out.
    assert!(ui.key(&press(Key::Digit(6), '-')));
    assert_eq!(ui.session.tempo(), bpm);
    ui.set_modifiers(Modifiers::CONTROL);
    assert!(ui.key(&press(Key::Digit(6), '-')));
    assert_eq!(ui.session.message(), "zoom x1, the limit", "the zoom out ran, not the length");
    // QWERTZ's `-`, in the place of `/`: the tempo.
    ui.set_modifiers(Modifiers::default());
    assert!(ui.key(&press(Key::Other, '-')));
    assert_eq!(ui.session.tempo(), bpm - 1.0);
}

#[test]
fn a_zoom_bigger_than_the_window_scrolls_it() {
    let mut ui = one_track_ui();
    let (w, h) = view::min_window_size(Scale::ONE, view::Shown::all());
    ui.set_size(w, h, Scale::ONE);
    ui.session.run(Command::ZoomIn);
    ui.session.run(Command::ZoomIn);
    let mut pixels = vec![0; (w * h) as usize];
    ui.draw(&mut pixels, w as usize, h as usize);
    let viewport = ui.viewport((w, h));
    assert!(viewport.scrolls(), "the UI at ×1.5 is drawn whole, the window shows a part");
    assert_eq!(ui.session.wanted_scale(), Scale::from_quarters(6), "the zoom asked for, not one that fits");
    // The vertical bar's thumb, under the header, dragged to the bottom: the
    // middle shows its last rows, between the header and the live bar.
    let bar_x = f64::from(viewport.view().0 + 2);
    let middle = frame::body_top(Scale::from_quarters(6));
    ui.pointer_moved(bar_x, f64::from(middle));
    assert!(ui.pointer_pressed(Button::Left));
    assert!(ui.pointer_moved(bar_x, f64::from(h)));
    assert!(ui.pointer_released(Button::Left));
    let scrolled = viewport.content().1 - viewport.view().1;
    ui.pointer_moved(0.0, f64::from(middle));
    assert_eq!(ui.at().1, middle + scrolled);
    ui.pointer_moved(0.0, 0.0);
    assert_eq!(ui.at().1, 0, "the header is where it was");
    ui.pointer_moved(0.0, f64::from(viewport.view().1 - 1));
    assert_eq!(ui.at().1, viewport.content().1 - 1, "and the footer");
}

#[test]
fn alt_alone_opens_the_menus_but_not_after_a_click_or_a_wheel_turn() {
    let mut ui = one_track_ui();
    let alt = |pressed| KeyEvent { key: Key::Alt, pressed, repeat: false, text: None, unmodified: None };

    ui.key(&alt(true));
    assert!(ui.key(&alt(false)));
    assert!(ui.session.open_menu().is_some(), "Alt alone");
    ui.key(&alt(true));
    ui.key(&alt(false));
    assert!(ui.session.open_menu().is_none(), "Alt alone again closes them");

    ui.key(&alt(true));
    ui.pointer_pressed(Button::Left);
    ui.pointer_released(Button::Left);
    assert!(!ui.key(&alt(false)));
    assert!(ui.session.open_menu().is_none(), "Alt+click");

    ui.key(&alt(true));
    ui.wheel(ScrollDelta::Lines(0.0, 1.0));
    assert!(!ui.key(&alt(false)));
    assert!(ui.session.open_menu().is_none(), "Alt+wheel");
}

#[test]
fn a_new_message_stands_out_even_the_same_words_again_and_then_goes_back() {
    let mut ui = one_track_ui();

    assert!(say(&mut ui, REFUSAL), "a message is a redraw");
    let first = ui.session.flash_until().expect("stands out");
    assert!(ui.session.end_flash(first));
    assert_eq!(ui.session.flash_until(), None, "its time is over");

    // The same refusal again stands out again.
    assert!(say(&mut ui, REFUSAL));
    assert!(ui.session.flash_until().is_some_and(|until| until >= first));

    // An input that says nothing keeps the message, its toast left as it is.
    let until = ui.session.flash_until();
    assert!(!ui.input(|_| false));
    assert_eq!(ui.session.message(), "select a track first");
    assert_eq!(ui.session.flash_until(), until);

    // A message given outside an input (an MCP call) stands out at the next idle pass.
    ui.session.end_flash(Instant::now() + Duration::from_secs(60));
    ui.session.say("stopped");
    let idle = ui.idle();
    assert!(ui.session.flash_until().is_some());
    assert!(idle.wake_at.is_some(), "woken when the toast goes");
}

#[test]
fn with_toasts_on_a_message_leaves_the_footer_to_the_help() {
    let mut ui = one_track_ui();
    say(&mut ui, REFUSAL);
    assert_eq!(ui.session.toast_texts(), ["select a track first"], "said once, in a toast");
    assert_eq!(ui.session.message_shown(), "", "the footer shows the help at once");
    assert_eq!(ui.session.message_until(), None, "nothing to wait for");
    assert_eq!(ui.session.message(), "select a track first", "the action log still has it");

    // Toasts turned on again take the footer's message away with them.
    ui.input(|ui| {
        ui.session.toggle_toasts();
        false
    });
    assert_eq!(ui.session.message_shown(), "toasts off");
    ui.input(|ui| {
        ui.session.toggle_toasts();
        false
    });
    assert_eq!(ui.session.message_shown(), "");
}

#[test]
fn with_toasts_off_a_message_only_goes_on_the_status_line() {
    let mut ui = one_track_ui();
    say(&mut ui, REFUSAL);
    assert!(ui.session.flash_until().is_some());

    // Turning them off takes the ones on screen away too.
    ui.input(|ui| {
        ui.session.toggle_toasts();
        false
    });
    assert_eq!(ui.session.flash_until(), None);
    say(&mut ui, REFUSAL);
    assert_eq!(ui.session.flash_until(), None);
    assert_eq!(ui.session.message(), "select a track first");
    assert_eq!(ui.session.message_shown(), "select a track first", "the footer keeps a trace");
    let until = ui.session.message_until().expect("the help comes back later");
    ui.session.end_flash(until);
    assert_eq!(ui.session.message_shown(), "", "then the help is back");

    ui.input(|ui| {
        ui.session.toggle_toasts();
        false
    });
    assert_eq!(ui.session.toast_texts(), ["toasts on"]);
}

#[test]
fn a_click_on_the_toast_hides_it_at_once() {
    let mut ui = one_track_ui();
    say(&mut ui, REFUSAL);
    assert!(ui.session.flash_until().is_some());
    let (width, height, scale) = ui.size();
    let bottom = ui.session.toast_bottom((width, height, scale));
    let toast = view::toast_rect(width, "select a track first", bottom, scale);
    // Off the toast: it stays.
    assert!(!ui.session.toast_click((width, height, scale), toast.x - 1, toast.y));
    assert!(ui.session.flash_until().is_some());
    // On it: it goes, the message stays on the status line.
    let at = toast.center();
    assert!(ui.input(|ui| ui.session.toast_click((width, height, scale), at.0, at.1)));
    assert_eq!(ui.session.flash_until(), None);
    assert_eq!(ui.session.message(), "select a track first");
}

#[test]
fn toasts_stack_upwards_up_to_five_and_a_click_hides_one() {
    let mut ui = one_track_ui();
    say(&mut ui, "one");
    say(&mut ui, "two");
    assert_eq!(ui.session.toast_texts(), ["one", "two"]);
    // The same words again get a toast of their own, which counts them.
    say(&mut ui, "two");
    say(&mut ui, "two");
    assert_eq!(ui.session.toast_texts(), ["one", "two", "two (×2)", "two (×3)"]);
    for text in ["three", "four", "five", "six"] {
        say(&mut ui, text);
    }
    assert_eq!(ui.session.toast_texts(), ["two (×3)", "three", "four", "five", "six"], "five at most");
    // Other words in between start the count again.
    say(&mut ui, "five");
    assert_eq!(ui.session.toast_texts(), ["three", "four", "five", "six", "five"]);

    // The newest at the bottom, the older ones above it, apart.
    let (width, height, scale) = ui.size();
    // Above the note editor and the live bar, whose controls they never hide.
    let bottom = ui.session.toast_bottom((width, height, scale));
    let newest = view::toast_rect(width, "five", bottom, scale);
    let above = view::toast_rect(width, "six", newest.y - view::toast_gap(scale), scale);
    assert!(bottom <= ui.session.body((width, height, scale)).note.y && bottom < frame::live_bar_top(height, scale));
    assert_eq!(newest.bottom(), bottom);
    assert!(above.bottom() < newest.y);

    // A click on the one above hides it alone.
    let at = above.center();
    assert!(ui.input(|ui| ui.session.toast_click((width, height, scale), at.0, at.1)));
    assert_eq!(ui.session.toast_texts(), ["three", "four", "five", "five"]);

    // They go when their time is over.
    assert!(ui.session.end_flash(Instant::now() + Duration::from_secs(60)));
    assert!(ui.session.toast_texts().is_empty());
    assert_eq!(ui.session.flash_until(), None);
}

#[test]
fn a_toast_differing_only_by_a_number_goes_at_once() {
    let mut ui = one_track_ui();
    say(&mut ui, "one");
    say(&mut ui, "tempo 120");
    say(&mut ui, "tempo 121.5");
    assert_eq!(ui.session.toast_texts(), ["one", "tempo 121.5"]);
    say(&mut ui, "tempo 121.5");
    assert_eq!(ui.session.toast_texts(), ["one", "tempo 121.5", "tempo 121.5 (×2)"]);
}

/// The key and modifiers a menu writes as `text` (`Ctrl+Shift+B`, `F3`, `[`);
/// `None` for a range of keys (`1-9`, `Q-P`).
fn written_key(text: &str) -> Option<(Key, Modifiers)> {
    let mut modifiers = Modifiers::default();
    let mut rest = text;
    loop {
        if let Some(after) = rest.strip_prefix("Ctrl+") {
            modifiers.control = true;
            rest = after;
        } else if let Some(after) = rest.strip_prefix("Shift+") {
            modifiers.shift = true;
            rest = after;
        } else {
            break;
        }
    }
    let key = match rest {
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Space" => Key::Space,
        "Esc" => Key::Escape,
        "Home" => Key::Home,
        "[" => Key::BracketLeft,
        "]" => Key::BracketRight,
        "," => Key::Comma,
        "." => Key::Period,
        "-" => Key::Minus,
        "=" => Key::Equal,
        _ if rest.len() > 1 && rest.starts_with('F') => Key::F(rest[1..].parse().ok()?),
        _ => match rest.chars().collect::<Vec<_>>()[..] {
            [c] if c.is_ascii_uppercase() => Key::Letter(c),
            [c] => Key::Digit(u8::try_from(c.to_digit(10)?).ok()?),
            _ => return None,
        },
    };
    Some((key, modifiers))
}

#[test]
fn every_shortcut_a_menu_shows_runs_its_command() {
    // The keys the views and the transport take before or after the shortcuts (`key_input.rs`).
    let elsewhere = [Key::Space, Key::Escape, Key::Home, Key::Delete, Key::Minus, Key::Equal];
    let mut checked = 0;
    for menu in menu::menus(&MenuState::default()) {
        for item in &menu.items {
            let menu::Item::Command { label, shortcut: shown, command, .. } = item else { continue };
            // The sources write Ctrl; macOS shows Cmd.
            let written = shown.replace("Cmd+", "Ctrl+");
            for (key, modifiers) in written.split(", ").filter_map(written_key) {
                // Perform's triggers are held, read before the shortcuts.
                let held = match command {
                    Command::Perform(trigger) => Some(PerformControl::Trigger(*trigger)),
                    Command::Stutter(stutter) => Some(PerformControl::Stutter(*stutter)),
                    _ => None,
                };
                if held.is_some() {
                    assert!(modifiers.shift, "{written}");
                    assert_eq!(perform_key(key), held, "{written}");
                    checked += 1;
                    continue;
                }
                match shortcut(key, modifiers) {
                    Some(run) => assert_eq!(run, *command, "{} > {label}: {written}", menu.title),
                    None => assert!(elsewhere.contains(&key), "{} > {label}: {written} runs nothing", menu.title),
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 50, "{checked} shortcuts read from the menus");
}

#[test]
fn orbit_opens_with_its_key_takes_the_grids_keys_and_escape_leaves_it() {
    let mut ui = one_track_ui();
    ui.set_size(1280, 864, crate::scale::Scale::ONE);
    let press = |key| KeyEvent { key, pressed: true, repeat: false, text: None, unmodified: None };
    let views = |ui: &Ui| {
        (
            ui.session.main_editor() == crate::session::MainEditor::Orbit,
            ui.session.pattern().unwrap().tracks[0].notes.len(),
        )
    };
    assert_eq!(shortcut(Key::Digit(2), Modifiers { logo: true, ..Modifiers::CONTROL }), Some(Command::Orbit));
    ui.session.run(Command::Orbit);
    ui.key(&press(Key::ArrowRight));
    ui.key(&press(Key::Enter));
    assert_eq!(views(&ui), (true, 1), "Enter adds a note at the cursor");
    ui.key(&press(Key::Delete));
    assert_eq!(views(&ui), (true, 0));
    ui.key(&press(Key::Escape));
    assert_eq!(views(&ui), (false, 0));
}

#[test]
fn ctrl_f_opens_the_search_of_the_menus_which_takes_words() {
    let mut ui = one_track_ui();
    ui.session.set_size((1100, 732, Scale::ONE));
    ui.session.run(Command::SearchMenus);
    assert!(ui.session.overlay_open());
    let mut press = |key, text: &str| {
        let event = KeyEvent { key, text: Some(text.into()), pressed: true, repeat: false, unmodified: None };
        ui.key(&event);
    };
    for c in "tap t".chars() {
        press(if c == ' ' { Key::Space } else { Key::Letter(c.to_ascii_uppercase()) }, &c.to_string());
    }
    press(Key::Enter, "\r");
    assert!(!ui.session.overlay_open(), "a space joins the search: Tap tempo is found and run");
}

#[test]
fn the_frames_of_an_animation_keep_to_a_grid_however_late_the_window_wakes() {
    let mut ui = one_track_ui();
    ui.set_refresh_rate(Some(100_000));
    let ms = Duration::from_millis;
    let start = Instant::now();
    assert!(ui.plan_frame(start), "the first frame at once");
    assert!(!ui.plan_frame(start + ms(4)), "not before the next refresh");
    assert_eq!(ui.next_frame, Some(start + ms(10)));
    // Woken 6 ms late: the frame is drawn, the next one stays on the grid.
    assert!(ui.plan_frame(start + ms(16)));
    assert_eq!(ui.next_frame, Some(start + ms(20)), "the lateness is not carried over");
    // After a pause of more than a frame, the grid starts again.
    assert!(ui.plan_frame(start + ms(55)));
    assert_eq!(ui.next_frame, Some(start + ms(65)));
}

#[test]
fn a_refresh_rate_no_display_has_is_taken_as_60_hz() {
    let mut ui = one_track_ui();
    for millihertz in [None, Some(0), Some(1), Some(10_000_000)] {
        ui.set_refresh_rate(millihertz);
        assert_eq!(ui.frame_interval, FRAME_INTERVAL, "{millihertz:?}");
    }
    ui.set_refresh_rate(Some(120_000));
    assert_eq!(ui.frame_interval, Duration::from_secs_f64(1.0 / 120.0));
}
