//! The overlays drawn over the window: the keyboard shortcuts, the edit
//! history, About, the factory reset, and the keys and clicks they take.
// audit: allow(duplicates): the help text repeats its own layout lines.

use super::session_confirm::Pending;
use super::session_types::OverlayKey;
use super::{Session, session_controls, session_loop_export, session_note_tool, session_prefs};
use crate::action_log::{LogLayout, Seen};
use crate::panel::Step;
use crate::picker::{Export, Picker};
use crate::picker::{Outcome, PickerLayout};
use crate::scale::Scale;
use crate::view::{Modal, ModalHit, NoticeButton};
use crate::{store, view};
use std::path::PathBuf;

/// What is shown over the window.
#[derive(Debug)]
pub(super) enum Overlay {
    Picker(Picker),
    /// The keyboard shortcuts, from line `scroll` on.
    Shortcuts {
        scroll: usize,
    },
    /// Help > About: its lines, read once when it opens (the paths read files).
    About(Vec<String>),
    /// Edit > Preferences: the settings being chosen, kept when OK is chosen.
    Preferences(session_prefs::Prefs),
    /// Edit > MIDI controls: the knob being bound.
    Controls(session_controls::Draft),
    /// Edit > Quantize or Humanize: the tool's two settings being chosen.
    NoteTool(session_note_tool::Draft),
    /// File > Export pattern as WAV or as MIDI: the loop count being chosen.
    LoopExport(session_loop_export::Draft),
    /// File > Demos: the style or the demo being chosen.
    Demos(crate::demo_browser::DemoBrowser),
    /// Help > Factory reset, until the user says so: `yes` is the button
    /// ENTER would run, `false` (the default) keeps.
    FactoryReset {
        yes: bool,
    },
    /// What was done; the first row shown.
    History {
        scroll: usize,
    },
    /// The file an export would replace, until the user says so: `yes` is
    /// the button ENTER would run, `false` (the default) keeps the file.
    ConfirmOverwrite {
        export: Export,
        path: PathBuf,
        yes: bool,
    },
    /// What removes or replaces the user's work, until the user says so:
    /// `yes` is the button ENTER would run, `false` (the default) keeps.
    Confirm {
        pending: Pending,
        yes: bool,
    },
}

/// The choice notice open: what it shows, its two buttons (the first keeps,
/// the second runs) and the one ENTER would run.
#[derive(Debug)]
pub(super) struct NoticeChoice {
    pub(super) title: String,
    pub(super) lines: Vec<String>,
    pub(super) buttons: [String; 2],
    pub(super) focus: NoticeButton,
}

impl NoticeChoice {
    /// The notice as a modal: its lines, then its two buttons, the one ENTER would run focused.
    pub(super) fn modal(&self) -> Modal {
        let [keep, run] = &self.buttons;
        let modal = self.lines.iter().fold(Modal::new(&self.title), |modal, line| modal.text("", line));
        modal
            .button(keep, false)
            .button(run, false)
            .help("Left Right: choose   Enter: the button outlined   Esc: keep")
            .focus(self.focus.index())
    }
}

/// Every key, for Help > Keyboard shortcuts.
const SHORTCUTS: &[&str] = &[
    "MENUS",
    "  F10 or Alt             open the menus: Arrows move, Enter runs, Esc closes",
    "  F1-F7, Ctrl+1-7        this list, track editor, song, piano roll, grid, synth, note editor",
    "  F12                    the mixer",
    "                         (Ctrl+K: kit editor)",
    "GRID",
    "  Arrows                 move the cursor",
    "  click / double-click   add or select a note / delete it       Enter  the same at the cursor",
    "  drag                   from a note: move it; from an empty step: a zone (Ctrl+C, Ctrl+X, Delete)",
    "  zone corner / edges    drag the move icon: its notes; an edge: resize the selection",
    "  Shift+click            select the step's note for the note editor, adding none",
    "  Shift+Arrows           grow a zone from the cursor     Ctrl+click  take a step into it",
    "  Ctrl+A                 select the whole pattern as a zone",
    "  Alt+Arrows             pitch (up/down) of the selected note, one step in time (left/right)",
    "  Delete                 clear the zone, the selected note or the step   Esc  deselect",
    "  wheel                  scroll the tracks, when they do not all fit",
    "  L                      accent the cursor step's notes, or take the accent off",
    "  right-click            a track's name: track menu   a step: notes menu",
    "  double-click a name    the piano roll on that track",
    "  bar under the tracks   drag: scroll the beats; its ends zoom   Ctrl+wheel: zoom   Shift+wheel: scroll",
    "  F, Shift+G             random pattern, random drumkit",
    "  Shift+C                next colour scheme",
    "  Shift+H, J, K          every track: synth sounds, Auto sample, random samples",
    "PLAY",
    "  M, S                   mute / solo the track under the cursor",
    "  1-9 / Shift+1-9        mute / solo track 1-9        Q-P  hear track 1-10 (any view)",
    "                         (these two rows by their place; other keys as the layout marks them)",
    "  Space / Shift+Space    play or stop the pattern / the song (a song stops where it is: Space goes on)",
    "  Home, keypad Enter     back to the first beat / measure (the loop's first measure)",
    "  drag (song ruler)      the song's loop, on the zoom's lines; drag its ends to move them",
    "  Ctrl+L                 the song's loop on / off (its ends kept; right-click the ruler to remove it)",
    "  Shift+click (ruler)    loop the song from the cursor's measure to that one",
    "  F9, F8                 metronome on/off, tap the tempo (a tap a beat)",
    "  Shift+F5-F9            fill, drop, sweep, echo, swap (held past a beat: they stop when let go)",
    "  Shift+F1-F4            stutter 1, 1/2, 1/4, 1/8 beat: held, the last one heard again and again;",
    "                         a click: to the start of the loop",
    "  Ctrl+R                 record: while the pattern plays, Q-P (or a MIDI keyboard) put notes on the step",
    "                         (Play > Record off the grid: they keep how early or late they were played)",
    "  [ ] / Shift+[ ]        previous / next pattern / song (also PageUp PageDown)",
    "  - = (Shift: x10)       tempo (every pattern's; the song's in the song panel)",
    "  , .                    previous / next kit",
    "SONG PANEL",
    "  double-click           an empty cell: add the row's pattern there; a clip: open its pattern",
    "  drag a clip            move it (with the others selected); its right edge: repeat it longer",
    "  Shift+click, Ctrl+A    select more clips, all of them     Esc  select none, then leave",
    "  Delete, Ctrl+D         remove, repeat the clips selected",
    "  Ctrl+C, Ctrl+X, Ctrl+V copy, cut, paste them (at the measure under the pointer, else the cursor)",
    "FILE AND EDIT",
    "  Ctrl+S                 save the library now (it is also saved on its own)",
    "  Ctrl+Shift+S           export the pattern as JSON",
    "  Ctrl+O, Ctrl+Q         open a project, quit (Ctrl+W too)       F11  full screen",
    "  Ctrl+E, Ctrl+Shift+M   export WAV (Shift: the song), export MIDI",
    "  Ctrl+Z, Ctrl+Shift+Z   undo, redo (also Ctrl+Y)",
    "  (Edit menu)            Quantize: the zone, track or pattern onto a grid, fully or by a strength",
    "  (Edit menu)            Humanize: the zone, track or pattern a little early or late, softer or louder",
    "  Ctrl+,                 preferences: sound output, MIDI ports and clock, metronome, toasts",
    "  (Edit menu)            MIDI controls: bind the knobs of a MIDI controller to volumes, pans, cutoffs, mutes",
    "  Ctrl+C, Ctrl+X, Ctrl+V copy, cut, paste the zone or the step (Shift: the track)",
    "  Ctrl+N, Ctrl+D         new pattern, duplicate pattern",
    "  Ctrl+T, Ctrl+Backspace add a KICK track, remove a track",
    "  Ctrl+G                 next grid (loop one step shorter: the Pattern menu)",
    "  Ctrl+- Ctrl+= Ctrl+0   zoom out, in, back to the display's size (also the keypad's - +)",
    "GENERATE",
    "  Shift+B, Ctrl+Shift+B  the pattern again in its style, a new pattern in the style",
    "  Shift+D, Shift+S       new drum lines, a new bass line, in the style",
    "  Shift+X                random notes on the track",
    "KNOBS, SLIDERS, LISTS (track editor, note editor, kit editor, volumes)",
    "  Tab / Shift+Tab        focus the next / previous control      Esc  back to the grid",
    "  Arrows, - =, wheel     change (Shift or Alt: finely, Ctrl: x10); a list: next option",
    "  drag                   a knob up / down, a slider along (Shift: finely)",
    "  double-click           default value     right-click or Enter: type a value",
    "  Enter or Space         open a list, press a button",
    "PIANO ROLL (F4)",
    "  click / double-click / drag / right-click a cell: add or select, delete, move the note; menu",
    "  drag a note's right edge                its length, by quarters of a step",
    "  Arrows, Shift+Arrows   the cursor; the note's pitch (up/down), time (left/right)   Enter, Delete",
    "  Shift+drag             a zone of steps and keys: Ctrl+C, Ctrl+X, Delete; Ctrl+V at the cursor",
    "  zone corner / edges    drag the move icon: its notes; an edge: resize the selection",
    "  a key: hear it, right-click: clear, chord progression     wheel (Shift: beats, Ctrl: zoom)",
    "SYNTH EDITOR (F6)",
    "  OSC, FLT, MOD, ENV     the track's preset: knobs, waves, lists, power buttons (saved)",
    "MIXER (F12)",
    "  Left Right             the track before / after (the track editor's)",
    "  drag, wheel            sends, pan, faders; the wheel on a strip scrolls the strips",
    "  M S, a name            mute, solo; the track editor edits it      Esc  the grid",
    "SONG PANEL (F3)",
    "  click / right-click    the ruler: aim the cursor; a pattern, row, clip, the grid: menu",
    "  double-click a clip    open its pattern in the grid (pattern mode)",
    "  Left Right, Up Down    the cursor a measure back / on, previous / next pattern",
    "  Space, wheel           play the song from the cursor; scroll (Shift: the rows), or drag the bars",
    "KIT EDITOR (Ctrl+K)",
    "  Up Down                sample      Enter  hear      Delete  remove",
    "  N, E                   normalize, export the mapping",
    "  drop files             a .wav joins the kit (Shift: replaces the sample), a folder",
    "                         becomes a kit, a .json mapping loads, a .mid imports",
];

impl Session {
    /// A panel (file picker, key list, about) is over the window.
    pub fn overlay_open(&self) -> bool {
        self.chrome.overlay.is_some()
    }

    pub fn close_overlay(&mut self) {
        self.chrome.overlay = None;
    }

    /// A click on the status line: what was done so far.
    pub fn open_history(&mut self) {
        self.note_actions();
        self.chrome.overlay = Some(Overlay::History { scroll: 0 });
    }

    /// Add what the last events did to the log.
    pub(super) fn note_actions(&mut self) {
        let history = self.editor.history();
        self.action_log.note(Seen {
            message: &self.message,
            revision: self.editor.revision(),
            steps: history.undo_len(),
            undo: history.next_undo(),
            dragging: self.chrome.widgets.drag.is_some(),
        });
    }

    /// The lines of the keyboard shortcuts panel, as the platform shows them
    /// (Cmd in place of Ctrl on macOS).
    pub(super) fn shortcut_lines(&self) -> Vec<String> {
        SHORTCUTS.iter().map(|line| crate::menu::platform_shortcuts(line).into_owned()).collect()
    }

    /// Scroll the shortcuts panel, if open, for `key`; whether it was.
    fn shortcuts_key(&mut self, key: &OverlayKey) -> bool {
        let count = self.shortcut_lines().len();
        let Some(Overlay::Shortcuts { scroll }) = &mut self.chrome.overlay else { return false };
        let (_, height, scale) = self.chrome.panel_size;
        let max = count.saturating_sub(view::notice_rows(height, scale));
        match scrolled(key, *scroll, max) {
            Some(to) => *scroll = to,
            None => self.chrome.overlay = None,
        }
        true
    }

    /// Scroll the history panel, if open, for `key`; whether it was.
    fn history_key(&mut self, key: &OverlayKey) -> bool {
        let Some(Overlay::History { scroll }) = &mut self.chrome.overlay else { return false };
        let (width, height, scale) = self.chrome.panel_size;
        let max = LogLayout::new(width, height, scale).max_scroll(&self.action_log);
        match (scrolled(key, *scroll, max), key) {
            (Some(to), _) => *scroll = to,
            (None, OverlayKey::Escape) => self.chrome.overlay = None,
            (None, _) => {}
        }
        true
    }

    /// A key while a panel is open: the panel's own keys, the confirm's, the
    /// file picker's; Escape closes a panel that has no keys of its own.
    pub fn overlay_key(&mut self, key: OverlayKey) {
        if self.history_key(&key)
            || self.shortcuts_key(&key)
            || self.prefs_key(&key)
            || self.controls_key(&key)
            || self.note_tool_key(&key)
            || self.loop_export_key(&key)
            || self.demos_key(&key)
        {
            return;
        }
        // The confirms: the default is to keep (ENTER closes), ← → choose,
        // ENTER on the chosen button runs it.
        if self.notice_confirm_open() {
            let mut yes = self.confirm_yes();
            match key {
                OverlayKey::Move(_) => yes = !yes,
                OverlayKey::Side(step) => yes = step == Step::Next,
                OverlayKey::Enter if yes => {
                    self.run_confirm();
                    return;
                }
                OverlayKey::Enter | OverlayKey::Escape => {
                    self.chrome.overlay = None;
                    return;
                }
                _ => {}
            }
            self.set_confirm_yes(yes);
            return;
        }
        let Some(Overlay::Picker(picker)) = &mut self.chrome.overlay else {
            if matches!(key, OverlayKey::Escape) {
                self.chrome.overlay = None;
            }
            return;
        };
        let outcome = match key {
            OverlayKey::Escape => {
                self.chrome.overlay = None;
                return;
            }
            OverlayKey::Enter => picker.activate(),
            OverlayKey::Back => {
                picker.up();
                Outcome::Browsing
            }
            OverlayKey::Move(delta) => {
                picker.step(delta);
                Outcome::Browsing
            }
            OverlayKey::Side(_) => Outcome::Browsing,
            OverlayKey::Edge(edge) => {
                picker.home_end(edge);
                Outcome::Browsing
            }
            OverlayKey::Letter(c) => {
                picker.jump(c);
                Outcome::Browsing
            }
        };
        self.picker_outcome(outcome);
    }

    /// A click while a panel is open.
    pub fn overlay_click(&mut self, width: i32, height: i32, scale: Scale, x: i32, y: i32) {
        if self.prefs_click(width, height, scale, x, y)
            || self.controls_click(width, height, scale, x, y)
            || self.note_tool_click(width, height, scale, x, y)
            || self.loop_export_click(width, height, scale, x, y)
            || self.demos_click(width, height, scale, x, y)
        {
            return;
        }
        // A choice notice: its buttons take the click as ENTER takes the
        // focused one; outside it, it closes.
        if let Some(choice) = self.notice_choice() {
            match choice.modal().hit((width, height), scale, (x, y)) {
                ModalHit::Control { index, .. } if index == NoticeButton::Run.index() => self.run_confirm(),
                ModalHit::Control { .. } | ModalHit::Outside => self.chrome.overlay = None,
                ModalHit::Inside => {}
            }
            return;
        }
        if matches!(self.chrome.overlay, Some(Overlay::History { .. })) {
            if !LogLayout::new(width, height, scale).contains(x, y) {
                self.chrome.overlay = None;
            }
            return;
        }
        let Some(Overlay::Picker(picker)) = &mut self.chrome.overlay else {
            self.chrome.overlay = None;
            return;
        };
        let layout = PickerLayout::new(width, height, scale);
        if !layout.contains(x, y) {
            self.chrome.overlay = None;
            return;
        }
        if let Some(i) = layout.entry_at(picker, x, y) {
            let outcome = picker.click(i);
            self.picker_outcome(outcome);
        }
    }

    /// Lines of Help > About.
    pub(super) fn about(&self) -> Vec<String> {
        let shown = |p: Option<PathBuf>| shown_path(p.as_deref());
        vec![
            format!("orDrumbox {} - native port of ordrumbox-v2", crate::version::BUILD),
            "MIT - https://www.ordrumbox.com".into(),
            String::new(),
            format!("library   {}", shown(self.saving.library_path.clone())),
            format!("user data {}{}", shown(self.user_folder()), self.user_folder_origin()),
            format!("exports   {}", shown(store::exports_dir())),
            format!("assets    {}", shown(self.assets_dir.clone())),
        ]
    }

    /// Where the user data folder comes from, after its path in Help > About.
    fn user_folder_origin(&self) -> &'static str {
        if store::env_library().is_some() {
            " (ORDRUMBOX_LIBRARY)"
        } else if self
            .user_folder()
            .zip(store::default_dir())
            .is_some_and(|(d, default)| !store::same_folder(&d, &default))
        {
            " (chosen in the app)"
        } else {
            ""
        }
    }

    /// Lines of Help > Factory reset.
    pub(super) fn factory_reset_lines(&self) -> Vec<String> {
        vec![
            "Restore the factory settings?".into(),
            String::new(),
            "The user files are moved to backups/ in the user data folder:".into(),
            "  library.json, kits.json, settings.json,".into(),
            "  synth_presets.json, samples/, songs/".into(),
            "File > Restore user data brings them back.".into(),
            String::new(),
            format!("folder: {}", shown_path(self.user_folder().as_deref())),
        ]
    }

    /// The choice notice open, if any: what the factory reset, the replace
    /// of a file and the confirms show.
    pub(super) fn notice_choice(&self) -> Option<NoticeChoice> {
        match &self.chrome.overlay {
            Some(Overlay::FactoryReset { yes }) => Some(NoticeChoice {
                title: "Factory reset".into(),
                lines: self.factory_reset_lines(),
                buttons: ["Keep".into(), "Reset".into()],
                focus: NoticeButton::focused(*yes),
            }),
            Some(Overlay::ConfirmOverwrite { path, yes, .. }) => {
                let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                Some(NoticeChoice {
                    title: "Replace the file?".into(),
                    lines: vec![format!("{name} already exists in this folder.")],
                    buttons: ["Keep it".into(), "Replace it".into()],
                    focus: NoticeButton::focused(*yes),
                })
            }
            Some(Overlay::Confirm { pending, yes }) => {
                let (title, lines, action) = pending.confirm_text(&self.kits);
                Some(NoticeChoice {
                    title: title.into(),
                    lines,
                    buttons: ["Keep".into(), action],
                    focus: NoticeButton::focused(*yes),
                })
            }
            _ => None,
        }
    }
}

/// The scroll of a panel of `max + 1` positions after `key`, if `key` scrolls it.
fn scrolled(key: &OverlayKey, scroll: usize, max: usize) -> Option<usize> {
    match key {
        OverlayKey::Move(delta) => Some(scroll.min(max).saturating_add_signed(*delta).min(max)),
        OverlayKey::Edge(edge) => Some(edge.index_in(max + 1)),
        _ => None,
    }
}

/// A path as Help shows it, `-` for none.
fn shown_path(path: Option<&std::path::Path>) -> String {
    path.map_or_else(|| "-".to_owned(), |p| p.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scroll_thumb::Edge;
    use crate::test_support::SIZE;
    use ordrumbox_core::Library;

    #[test]
    fn the_history_panel_scrolls_and_closes() {
        let library = Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#).unwrap().0;
        let mut s = Session::for_tests(library);
        s.set_size(SIZE);
        for i in 0..200 {
            s.message = format!("action {i}");
            s.note_actions();
        }
        s.open_history();
        let scroll = |s: &Session| match s.chrome.overlay {
            Some(Overlay::History { scroll }) => scroll,
            _ => panic!("the history panel is open"),
        };
        s.overlay_key(OverlayKey::Move(-3));
        assert_eq!(scroll(&s), 0);
        s.overlay_key(OverlayKey::Move(3));
        assert_eq!(scroll(&s), 3);
        s.overlay_key(OverlayKey::Edge(Edge::End));
        let last = scroll(&s);
        assert!(last > 0);
        s.overlay_key(OverlayKey::Move(1));
        assert_eq!(scroll(&s), last);
        s.overlay_click(SIZE.0, SIZE.1, SIZE.2, SIZE.0 / 2, SIZE.1 / 2);
        assert!(s.overlay_open(), "a click inside keeps it open");
        s.overlay_click(SIZE.0, SIZE.1, SIZE.2, 1, 1);
        assert!(!s.overlay_open());
    }
}
