//! The keyboard: where a key goes, in order the menus, the overlay, the play
//! key, the focused widget, the track rows, the shortcuts and the open view.

use std::time::Instant;

use ordrumbox_core::Switch;

use super::Ui;
use super::keys::{is_step, jam_pad_key, menu_letter, perform_key, shift_hint, shortcut};
use super::piano::piano_key;
use crate::command::Command;
use crate::edge::Edge;
use crate::menu;
use crate::overlay_key::OverlayKey;
use crate::panel::Step;
use crate::scale::Scale;
use crate::session::{Holder, MainEditor, Move, PanelKey, Session};
use crate::ui_input::{Key, KeyEvent, MACOS, Modifiers};

/// Rows Page Up / Page Down move in the file picker.
const PAGE: isize = 10;
/// Keys of the track rows, in order: 1–9 mute (shift: solo).
const ROW_DIGITS: [Key; 9] = [
    Key::Digit(1),
    Key::Digit(2),
    Key::Digit(3),
    Key::Digit(4),
    Key::Digit(5),
    Key::Digit(6),
    Key::Digit(7),
    Key::Digit(8),
    Key::Digit(9),
];
/// Keys of the track rows, in order: Q–P audition.
const ROW_LETTERS: [Key; 10] = [
    Key::Letter('Q'),
    Key::Letter('W'),
    Key::Letter('E'),
    Key::Letter('R'),
    Key::Letter('T'),
    Key::Letter('Y'),
    Key::Letter('U'),
    Key::Letter('I'),
    Key::Letter('O'),
    Key::Letter('P'),
];

impl Ui {
    /// Open the first menu from the keyboard, or close the open one.
    fn toggle_menu(&mut self) -> bool {
        let s = &mut self.session;
        let open = s.open_menu();
        s.close_overlay();
        s.set_menu(if open.is_some() { None } else { Some(menu::Open::with_first_item(&s.menus(), 0)) });
        true
    }

    /// A key pressed or released.
    pub fn key(&mut self, event: &KeyEvent) -> bool {
        let view = |ui: &Self| (ui.session.main_editor(), ui.session.is_jam_open(), ui.session.is_pedals_open());
        let before = view(self);
        let redraw = self.input(|ui| ui.key_event(event));
        if view(self) != before {
            self.session.forget_hover();
        }
        redraw
    }

    /// Alt plus the first letter of a menu's title opens it (Y: Play, the
    /// Pattern's P taken). Whether `key`, as the layout marks it, was such a letter.
    fn open_menu_by_letter(&mut self, key: Key) -> bool {
        let Some(i) = key.letter() else { return false };
        let s = &mut self.session;
        let menus = s.menus();
        let Some(menu) = menus.iter().position(|m| menu_letter(m.title, i)) else { return false };
        s.close_overlay();
        s.set_menu(Some(menu::Open::with_first_item(&menus, menu)));
        true
    }

    /// The window lost the keyboard: the keys held are let go elsewhere, and
    /// their release never comes here. Whether to redraw.
    pub fn focus_lost(&mut self) -> bool {
        self.alt_alone = false;
        self.input(|ui| ui.session.release_perform(Holder::Key, None, Instant::now()))
    }

    fn key_event(&mut self, event: &KeyEvent) -> bool {
        let code = event.key;
        let is_alt = code == Key::Alt;
        if !event.pressed {
            return self.key_released(code);
        }
        self.alt_alone = is_alt && !event.repeat;
        if is_alt {
            return false;
        }
        // What these do is done once: held, a button would switch in bursts,
        // or what a menu or a list closed on would go on in the view.
        if event.repeat && matches!(code, Key::Enter | Key::NumpadEnter | Key::F(10)) {
            return false;
        }
        // The sound is cut from wherever the focus is, a menu or a dialog open.
        if shortcut(code, Modifiers::default()) == Some(Command::Panic) {
            self.session.panic();
            return true;
        }
        let shift = self.modifiers.shift;
        let control = self.modifiers.command();
        let alt = self.modifiers.alt;
        let layout = event.layout_key();
        if let Some(open) = self.session.open_menu() {
            return self.menu_key(open, layout);
        }
        // On a Mac, Option writes characters (`@` is Option+L on a German keyboard).
        let writes = MACOS && self.session.takes_text();
        if alt && !writes && self.open_menu_by_letter(layout) {
            return true;
        }
        if self.session.overlay_open() {
            // A dialog's list first: it is over it.
            return if self.session.popup_open() {
                self.widget_key(event, layout, false, control)
            } else {
                self.overlay_key(event)
            };
        }
        // Held, not repeated: let go, it stops (`session_perform_hold.rs`).
        if let Some(held) = perform_key(code).filter(|_| shift && !control && !alt) {
            if !event.repeat {
                self.session.press_perform(held, Holder::Key, Instant::now());
            }
            return true;
        }
        if !(shift || control || alt) && self.jam_row_key(event) {
            return true;
        }
        // Space plays or stops, once however long it is held, wherever the
        // focus is (a button, a knob, an open list…), except while writing text: an open entry keeps it (it types a
        // space). Menus and the file picker are modal and take it first.
        if code == Key::Space && !control && !self.session.entry_open() {
            return self.play_key(event.repeat, shift);
        }
        // The keys of the rows (1-9 mute, Q-P hear) are read by their place, a
        // keyboard of its own on every layout; every other key is the one the
        // layout marks. The kit and synth editors have no rows: their keys
        // play the sound selected (`piano.rs`).
        let row_key =
            !control && !self.session.piano_open() && (ROW_DIGITS.contains(&code) || ROW_LETTERS.contains(&code));
        let key = if row_key { code } else { layout };
        if self.widget_key(event, key, shift || alt, control) {
            return true;
        }
        let size = self.size();
        let pressed = Pressed { code, key, is_row_key: row_key };
        session_key(&mut self.session, event, pressed, self.modifiers, size)
    }

    /// Space: play or stop the song with Shift, else the pattern. Whether to redraw.
    fn play_key(&mut self, is_repeat: bool, is_song: bool) -> bool {
        if is_repeat {
            return false;
        }
        if is_song {
            self.session.toggle_play_song();
        } else {
            self.session.toggle_play();
        }
        true
    }

    /// Key `code` let go. Whether to redraw.
    fn key_released(&mut self, code: Key) -> bool {
        // A Perform control let go, with Shift or not any more.
        for held in [perform_key(code), jam_pad_key(code)].into_iter().flatten() {
            if self.session.release_perform(Holder::Key, Some(held), Instant::now()) {
                return true;
            }
        }
        // Alt pressed and released alone opens the menus, as on Windows.
        code == Key::Alt && std::mem::take(&mut self.alt_alone) && self.toggle_menu()
    }

    /// In JAM, the keys of the rows are the pads', 8 and 9 AUTO and EVOLVE:
    /// no key of a row mutes or plays a track there. Whether the key was one.
    fn jam_row_key(&mut self, event: &KeyEvent) -> bool {
        let code = event.key;
        let s = &mut self.session;
        let is_row_key = ROW_DIGITS.contains(&code) || ROW_LETTERS.contains(&code);
        if !is_row_key || !s.is_jam_open() || s.popup_open() {
            return false;
        }
        if event.repeat {
            return true;
        }
        match (jam_pad_key(code), code) {
            (Some(pad), _) => s.press_perform(pad, Holder::Key, Instant::now()),
            (None, Key::Digit(8)) => s.run(Command::PerformAuto),
            (None, _) => s.run(Command::AutoAll),
        }
        true
    }

    /// Keys for the editors' widgets: an open list or number entry takes
    /// them all; a focused knob, slider, select or button its own; Tab moves
    /// the focus. Whether the key was theirs.
    fn widget_key(&mut self, event: &KeyEvent, key: Key, fine: bool, control: bool) -> bool {
        let size = self.size();
        let key = match key {
            Key::ArrowUp => Some(PanelKey::Up),
            Key::ArrowDown => Some(PanelKey::Down),
            Key::ArrowLeft => Some(PanelKey::Left),
            Key::ArrowRight => Some(PanelKey::Right),
            // Ctrl+- and Ctrl+= stay the zoom.
            Key::Minus | Key::NumpadSubtract if !control => Some(PanelKey::Minus),
            Key::Equal | Key::NumpadAdd if !control => Some(PanelKey::Plus),
            Key::Enter | Key::NumpadEnter => Some(PanelKey::Enter),
            Key::Space => Some(PanelKey::Space),
            Key::Escape => Some(PanelKey::Escape),
            Key::Tab => Some(PanelKey::Tab),
            Key::PageUp => Some(PanelKey::PageUp),
            Key::PageDown => Some(PanelKey::PageDown),
            Key::Home => Some(PanelKey::Home),
            Key::End => Some(PanelKey::End),
            Key::Backspace => Some(PanelKey::Backspace),
            _ => None,
        };
        let s = &mut self.session;
        // What the LFO popup changes is undone in sight, the popup open.
        let is_undo = matches!(shortcut(event.layout_key(), self.modifiers), Some(Command::Undo | Command::Redo));
        if is_undo && s.is_lfo_popup_on_top() {
            return false;
        }
        if s.popup_open() {
            match key {
                Some(key) if !(key == PanelKey::Minus || key == PanelKey::Plus) => {
                    s.panel_key(size, key, fine, control);
                }
                // Ctrl or Cmd held is a shortcut, not a letter typed.
                _ if control => {}
                _ => {
                    for c in event.text.as_deref().unwrap_or("").chars() {
                        s.panel_text(c);
                    }
                }
            }
            return true;
        }
        key.is_some_and(|key| s.panel_key(size, key, fine, control))
    }

    /// Keys while a menu is open.
    fn menu_key(&mut self, open: menu::Open, key: Key) -> bool {
        let s = &mut self.session;
        let menus = s.menus();
        match key {
            Key::Escape => s.set_menu(None),
            Key::ArrowLeft => s.set_menu(Some(open.switch(&menus, -1))),
            Key::ArrowRight => s.set_menu(Some(open.switch(&menus, 1))),
            Key::ArrowUp => s.set_menu(Some(open.step(&menus, -1))),
            Key::ArrowDown => s.set_menu(Some(open.step(&menus, 1))),
            Key::Home => s.set_menu(Some(open.step_to(&menus, Edge::Start))),
            Key::End => s.set_menu(Some(open.step_to(&menus, Edge::End))),
            Key::Letter(c) => s.set_menu(Some(open.jump(&menus, c))),
            Key::Enter | Key::NumpadEnter | Key::Space => match open.command(&menus) {
                Some(command) => s.run(command),
                None => return false,
            },
            _ => return false,
        }
        true
    }

    /// Keys while the file picker (or another panel) is open.
    fn overlay_key(&mut self, event: &KeyEvent) -> bool {
        let key = match event.key {
            Key::Escape => OverlayKey::Escape,
            Key::Enter | Key::NumpadEnter => OverlayKey::Enter,
            Key::Backspace => OverlayKey::Back,
            Key::ArrowUp => OverlayKey::Move(-1),
            Key::ArrowDown => OverlayKey::Move(1),
            Key::ArrowLeft => OverlayKey::Side(Step::Previous),
            Key::ArrowRight => OverlayKey::Side(Step::Next),
            Key::PageUp => OverlayKey::Move(-PAGE),
            Key::PageDown => OverlayKey::Move(PAGE),
            Key::Home => OverlayKey::Edge(Edge::Start),
            Key::End => OverlayKey::Edge(Edge::End),
            Key::Space if !self.modifiers.command() => OverlayKey::Letter(' '),
            // Ctrl or Cmd held is a shortcut, not a letter typed.
            _ if self.modifiers.command() => return false,
            _ => match event.text.as_ref().and_then(|t| t.chars().next()).filter(|c| !c.is_control()) {
                Some(c) => OverlayKey::Letter(c),
                None => return false,
            },
        };
        self.session.overlay_key(key);
        true
    }
}

/// A key pressed, read two ways.
#[derive(Debug, Clone, Copy)]
struct Pressed {
    /// The key by its place.
    code: Key,
    /// The key as the layout marks it.
    key: Key,
    /// Whether it is read as a row's key (1-9, Q-P), by its place.
    is_row_key: bool,
}

/// A key no menu, overlay or widget took: a row's mute, solo or note, a
/// shortcut, a Shift hint, the rewind, else the open view's.
fn session_key(
    s: &mut Session,
    event: &KeyEvent,
    Pressed { code, key, is_row_key: row_key }: Pressed,
    modifiers: Modifiers,
    size: (i32, i32, Scale),
) -> bool {
    let (shift, control, alt) = (modifiers.shift, modifiers.command(), modifiers.alt);
    let piano = piano_key(code).filter(|_| s.piano_open() && !s.entry_open() && !(shift || control || alt));
    if let Some(piano) = piano {
        if !event.repeat {
            s.piano_key(piano);
        }
        return true;
    }
    if let Some(row) = ROW_DIGITS.iter().position(|&k| k == code).filter(|_| row_key) {
        if !event.repeat {
            s.switch_track(row, if shift { Switch::Solo } else { Switch::Mute });
        }
        return true;
    }
    if let Some(row) = ROW_LETTERS.iter().position(|&k| k == code).filter(|_| row_key) {
        s.audition_row(row);
        if !event.repeat {
            s.record_note(row);
        }
        return true;
    }
    // Ctrl+D on a clip selected in the song panel repeats it; else it duplicates the pattern.
    let repeats_clips = control && !shift && !event.repeat && key == Key::Letter('D');
    if repeats_clips && s.is_song_view_open() && s.repeat_selected_clips() {
        return true;
    }
    if let Some(command) = shortcut(key, modifiers) {
        // Held, only what goes a step at a time goes on.
        if !event.repeat || is_step(command) {
            s.run(command);
        }
        return true;
    }
    if control {
        return false;
    }
    if let Some(hint) = shift_hint(key).filter(|_| !shift && !alt && !s.kit_editor_open()) {
        s.say(&hint);
        return true;
    }
    // Home and the keypad's Enter rewind the transport (the kit editor's Enter hears a sample).
    if matches!(key, Key::Home | Key::NumpadEnter) && !s.kit_editor_open() && !s.synth_open() {
        s.rewind();
        return true;
    }
    if tempo_key(s, key, shift) {
        return true;
    }
    // A view's letters act on the whole kit: once.
    if event.repeat && key.letter().is_some() {
        return true;
    }
    view_key(s, size, key, shift, alt)
}

/// What `key` does in the view that is open (the kit editor, the synth, the
/// mixer, the stage, the piano roll, the song view, else the grid): whether it was one of its keys.
fn view_key(s: &mut Session, size: (i32, i32, Scale), key: Key, shift: bool, alt: bool) -> bool {
    match s.main_editor() {
        MainEditor::Kit => kit_editor_key(s, key, shift),
        MainEditor::Synth => synth_key(s, key),
        MainEditor::Mixer => mixer_key(s, size, key),
        MainEditor::Stage => stage_key(s, key, alt),
        MainEditor::PianoRoll => piano_roll_key(s, key, shift, alt),
        MainEditor::Song => song_view_key(s, key, alt),
        MainEditor::Orbit if key == Key::Escape => {
            s.toggle_orbit();
            true
        }
        MainEditor::Grid | MainEditor::Orbit => grid_key(s, key, shift, alt),
    }
}

/// The keys of the map of sounds; the table's own act on the sample selected in it.
fn sound_map_key(s: &mut Session, key: Key) -> bool {
    match key {
        Key::Escape => s.leave_kit_editor(),
        Key::ArrowLeft => s.piano_octave_step(-1),
        Key::ArrowRight => s.piano_octave_step(1),
        Key::ArrowUp => s.sound_map_track(-1),
        Key::ArrowDown => s.sound_map_track(1),
        Key::Enter | Key::NumpadEnter => s.kit_audition(0.0),
        _ => return false,
    }
    true
}

fn kit_editor_key(s: &mut Session, key: Key, shift: bool) -> bool {
    if s.is_sound_map_open() {
        return sound_map_key(s, key);
    }
    match key {
        Key::ArrowLeft => s.piano_octave_step(-1),
        Key::ArrowRight => s.piano_octave_step(1),
        Key::Escape => s.leave_kit_editor(),
        Key::ArrowUp => s.kit_select(-1),
        Key::ArrowDown => s.kit_select(1),
        Key::Enter | Key::NumpadEnter => s.kit_audition(0.0),
        Key::Delete | Key::Backspace => s.kit_remove(),
        Key::Letter('N') if shift => s.kit_normalize(),
        Key::Letter('E') if shift => s.run(Command::ExportMapping),
        _ => return false,
    }
    true
}

fn synth_key(s: &mut Session, key: Key) -> bool {
    match key {
        Key::Escape => s.leave_synth(),
        Key::ArrowLeft => s.piano_octave_step(-1),
        Key::ArrowRight => s.piano_octave_step(1),
        _ => return false,
    }
    true
}

fn mixer_key(s: &mut Session, size: (i32, i32, Scale), key: Key) -> bool {
    match key {
        Key::Escape => s.toggle_mixer(),
        Key::ArrowLeft => s.mixer_select(size, -1),
        Key::ArrowRight => s.mixer_select(size, 1),
        _ => return false,
    }
    true
}

/// The arrows go from track to track; with Alt, they move the track.
fn stage_key(s: &mut Session, key: Key, alt: bool) -> bool {
    match (arrow_move(key), alt) {
        (Some(Move::Left), true) => s.stage_nudge((-1.0, 0.0)),
        (Some(Move::Right), true) => s.stage_nudge((1.0, 0.0)),
        (Some(Move::Up), true) => s.stage_nudge((0.0, -1.0)),
        (Some(Move::Down), true) => s.stage_nudge((0.0, 1.0)),
        (Some(Move::Left | Move::Up), false) => {
            s.select_neighbour(-1);
        }
        (Some(Move::Right | Move::Down), false) => {
            s.select_neighbour(1);
        }
        (None, _) if key == Key::Escape && s.is_pedals_open() => s.toggle_pedals(),
        (None, _) if key == Key::Escape => s.toggle_stage(),
        (None, _) => return false,
    }
    true
}

fn piano_roll_key(s: &mut Session, key: Key, shift: bool, alt: bool) -> bool {
    if let Some(to) = arrow_move(key) {
        match (alt, shift) {
            (true, _) => s.roll_nudge(to),
            (false, true) => s.extend_roll_zone(to),
            (false, false) => s.roll_move_cursor(to),
        }
        return true;
    }
    match key {
        Key::Escape => s.roll_escape(),
        Key::Enter | Key::NumpadEnter => s.roll_enter(),
        Key::Delete | Key::Backspace => s.roll_delete(),
        _ => return false,
    }
    true
}

/// The way an arrow key moves.
const fn arrow_move(key: Key) -> Option<Move> {
    Some(match key {
        Key::ArrowLeft => Move::Left,
        Key::ArrowRight => Move::Right,
        Key::ArrowUp => Move::Up,
        Key::ArrowDown => Move::Down,
        _ => return None,
    })
}

/// `-` and `=` (the keypad's too) step the tempo, by 10 with Shift: whether `key` was one of them.
fn tempo_key(s: &mut Session, key: Key, shift: bool) -> bool {
    let step = if shift { 10.0 } else { 1.0 };
    match key {
        Key::Minus | Key::NumpadSubtract => s.step_tempo(-step),
        Key::Equal | Key::NumpadAdd => s.step_tempo(step),
        _ => return false,
    }
    true
}

fn song_view_key(s: &mut Session, key: Key, alt: bool) -> bool {
    match key {
        // Escape lets the clips selected go before it leaves the song.
        Key::Escape => {
            if !s.clear_clip_selection() {
                s.toggle_song_view();
            }
        }
        Key::ArrowLeft if alt => s.nudge_selected_clips(-1),
        Key::ArrowRight if alt => s.nudge_selected_clips(1),
        Key::ArrowLeft => s.move_song_cursor(-1),
        Key::ArrowRight => s.move_song_cursor(1),
        Key::ArrowUp => s.scroll_song_rows(-1),
        Key::ArrowDown => s.scroll_song_rows(1),
        Key::Delete | Key::Backspace => return s.remove_selected_clips(),
        _ => return false,
    }
    true
}

fn grid_key(s: &mut Session, key: Key, shift: bool, alt: bool) -> bool {
    if let Some(to) = arrow_move(key) {
        match (alt, shift) {
            (true, _) => s.nudge(to),
            (false, true) => s.extend_zone(to),
            (false, false) => s.move_cursor(to),
        }
        return true;
    }
    match key {
        Key::Enter | Key::NumpadEnter => s.enter(),
        Key::Delete | Key::Backspace => s.delete_selection(),
        Key::Escape => s.deselect(),
        _ => return false,
    }
    true
}
