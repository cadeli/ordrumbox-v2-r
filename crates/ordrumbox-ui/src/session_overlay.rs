//! The overlays drawn over the window: the keyboard shortcuts, the edit
//! history, About, the factory reset, and the keys and clicks they take.

use super::session_confirm::Pending;
use super::{Session, session_controls, session_loop_export, session_note_tool, session_prefs};
use crate::action_log::{LogLayout, Seen};
use crate::file_request::{Export, FileTarget};
use crate::overlay_key::OverlayKey;
use crate::panel::Step;
use crate::picker::Picker;
use crate::picker::{Outcome, PickerLayout};
use crate::scale::Scale;
use crate::view;
use crate::view::{Modal, ModalHit, NoticeButton};
use ordrumbox_system::{store, user_data};
use std::path::PathBuf;

/// What is shown over the window.
#[derive(Debug)]
pub(super) enum Overlay {
    Picker(Picker),
    /// The keyboard shortcuts that hold `filter`, typed, from line `scroll` on.
    Shortcuts {
        scroll: usize,
        filter: String,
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
    /// Help > Search the menus: what is typed and the command chosen.
    MenuSearch(crate::menu::search::MenuSearch),
    /// Help > Factory reset, until the user says so: `focus` is the button
    /// ENTER would run.
    FactoryReset {
        focus: NoticeButton,
    },
    /// What was done; the first row shown.
    History {
        scroll: usize,
    },
    /// The file an export would replace, until the user says so: `focus` is
    /// the button ENTER would run.
    ConfirmOverwrite {
        export: Export,
        target: FileTarget,
        path: PathBuf,
        focus: NoticeButton,
    },
    /// What removes or replaces the user's work, until the user says so:
    /// `focus` is the button ENTER would run.
    Confirm {
        pending: Pending,
        focus: NoticeButton,
    },
}

impl Overlay {
    /// The button ENTER runs, for a confirm (replace the library, replace a
    /// file, factory reset); `None` for another panel.
    pub(super) fn confirm_focus_mut(&mut self) -> Option<&mut NoticeButton> {
        match self {
            Self::Confirm { focus, .. } | Self::FactoryReset { focus } | Self::ConfirmOverwrite { focus, .. } => {
                Some(focus)
            }
            _ => None,
        }
    }

    /// What [`Self::confirm_focus_mut`] points to, read.
    pub(super) fn confirm_focus(&self) -> Option<NoticeButton> {
        match self {
            Self::Confirm { focus, .. } | Self::FactoryReset { focus } | Self::ConfirmOverwrite { focus, .. } => {
                Some(*focus)
            }
            _ => None,
        }
    }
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
            .help("Left/Right: choose   Enter: the button outlined   Esc: keep")
            .focus(self.focus.index())
    }
}

impl Session {
    /// A panel (file picker, key list, about) is over the window.
    pub fn overlay_open(&self) -> bool {
        self.chrome.overlay.is_some()
    }

    /// Letters are being typed: an entry, a list's filter, or an overlay that reads them.
    pub fn takes_text(&self) -> bool {
        self.popup_open()
            || matches!(
                self.chrome.overlay,
                Some(Overlay::Picker(_) | Overlay::MenuSearch(_) | Overlay::Shortcuts { .. })
            )
    }

    /// The panel over the window closed, a dialog's changes left.
    pub fn close_overlay(&mut self) {
        if let Some(Overlay::Preferences(prefs)) = self.chrome.overlay.take() {
            self.show_color_scheme(prefs.color_scheme_before());
        }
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
            step_count: history.step_count(),
            undo: history.next_undo(),
            is_dragging: self.held().is_some() || self.chrome.widgets.is_held(),
        });
    }

    /// The lines of the keyboard shortcuts panel, as the platform shows them
    /// (Cmd in place of Ctrl on macOS), those that hold `filter`.
    pub(super) fn shortcut_lines(&self, filter: &str) -> Vec<String> {
        let (_, height, scale) = self.chrome.window_size();
        crate::shortcut_list::found(filter, view::notice_rows(height, scale))
    }

    /// Scroll the shortcuts panel, if open, for `key`, or search it for what
    /// is typed (Esc: all of them again, then closed); whether it was open.
    fn shortcuts_key(&mut self, key: &OverlayKey) -> bool {
        let Some(Overlay::Shortcuts { filter, .. }) = &self.chrome.overlay else { return false };
        let count = self.shortcut_lines(filter).len();
        let (_, height, scale) = self.chrome.window_size();
        let Some(Overlay::Shortcuts { scroll, filter }) = &mut self.chrome.overlay else { return false };
        match key {
            OverlayKey::Letter(c) => filter.push(*c),
            OverlayKey::Back => _ = filter.pop(),
            OverlayKey::Escape if !filter.is_empty() => filter.clear(),
            _ => {
                let max = count.saturating_sub(view::notice_rows(height, scale));
                if scroll_or_close(key, scroll, max) {
                    self.chrome.overlay = None;
                }
                return true;
            }
        }
        *scroll = 0;
        true
    }

    /// Scroll the history panel, if open, for `key`; whether it was.
    fn history_key(&mut self, key: &OverlayKey) -> bool {
        let (width, height, scale) = self.chrome.window_size();
        let Some(Overlay::History { scroll }) = &mut self.chrome.overlay else { return false };
        let max = LogLayout::new(width, height, scale).max_scroll(&self.action_log);
        if scroll_or_close(key, scroll, max) {
            self.chrome.overlay = None;
        }
        true
    }

    /// A key while a panel is open: the panel's own keys, the confirm's, the
    /// file picker's; Escape closes a panel that has no keys of its own.
    pub fn overlay_key(&mut self, key: OverlayKey) {
        if self.history_key(&key)
            || self.shortcuts_key(&key)
            || self.form_key(&key)
            || self.controls_key(&key)
            || self.demos_key(&key)
            || self.menu_search_key(&key)
        {
            return;
        }
        // The confirms: the default is to keep (ENTER closes), ← → choose,
        // ENTER on the chosen button runs it.
        if self.notice_confirm_open() {
            let mut focus = self.confirm_focus();
            match key {
                OverlayKey::Move(_) => focus = focus.other(),
                OverlayKey::Side(Step::Next) => focus = NoticeButton::Run,
                OverlayKey::Side(Step::Previous) => focus = NoticeButton::Keep,
                OverlayKey::Enter if focus == NoticeButton::Run => {
                    self.run_confirm();
                    return;
                }
                OverlayKey::Enter | OverlayKey::Escape => {
                    self.chrome.overlay = None;
                    return;
                }
                _ => {}
            }
            self.set_confirm_focus(focus);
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
        if self.form_click(width, height, scale, x, y)
            || self.controls_click(width, height, scale, x, y)
            || self.demos_click(width, height, scale, x, y)
            || self.menu_search_click(width, height, scale, x, y)
        {
            return;
        }
        // A choice notice: its buttons take the click as ENTER takes the
        // focused one; outside it, it closes.
        if let Some(choice) = self.notice_choice() {
            match choice.modal().hit((width, height), scale, (x, y)) {
                ModalHit::Control(index) if index == NoticeButton::Run.index() => self.run_confirm(),
                ModalHit::Control(_) | ModalHit::Outside => self.chrome.overlay = None,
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
            format!("orDrumbox v2 {}", crate::version::BUILD),
            "MIT - https://www.ordrumbox.com".into(),
            String::new(),
            format!("library   {}", shown(self.saving.library_path.clone())),
            format!("user data {}{}", shown(self.user_folder()), self.user_folder_origin()),
            format!("exports   {}", shown(store::exports_dir())),
            format!("assets    {}", shown(self.assets_dir.clone())),
        ]
    }

    /// Where the user data folder comes from, after its path in Help > About.
    fn user_folder_origin(&self) -> String {
        if store::env_library().is_some() {
            format!(" ({})", store::ENV_VAR)
        } else if self
            .user_folder()
            .zip(store::default_dir())
            .is_some_and(|(d, default)| !store::same_folder(&d, &default))
        {
            " (chosen in the app)".into()
        } else {
            String::new()
        }
    }

    /// Lines of Help > Factory reset.
    pub(super) fn factory_reset_lines(&self) -> Vec<String> {
        let mut lines = vec![
            "Restore the factory settings?".into(),
            String::new(),
            format!("The user files are moved to {}/ in the user data folder:", user_data::BACKUPS_DIR),
        ];
        let folders = user_data::FOLDERS.map(|f| format!("{f}/"));
        let names: Vec<String> = user_data::FILES.iter().map(|&f| f.to_owned()).chain(folders).collect();
        let rows: Vec<String> = names.chunks(NAMES_PER_LINE).map(|row| format!("  {}", row.join(", "))).collect();
        let last = rows.len().saturating_sub(1);
        lines.extend(rows.into_iter().enumerate().map(|(i, row)| if i < last { format!("{row},") } else { row }));
        lines.extend([
            "File > Restore user data brings them back.".into(),
            String::new(),
            format!("folder: {}", shown_path(self.user_folder().as_deref())),
        ]);
        lines.extend(self.lost_edits_warning());
        lines
    }

    /// The choice notice open, if any: what the factory reset, the replace
    /// of a file and the confirms show.
    pub(super) fn notice_choice(&self) -> Option<NoticeChoice> {
        match &self.chrome.overlay {
            Some(Overlay::FactoryReset { focus }) => Some(NoticeChoice {
                title: "Factory reset".into(),
                lines: self.factory_reset_lines(),
                buttons: ["Keep".into(), "Reset".into()],
                focus: *focus,
            }),
            Some(Overlay::ConfirmOverwrite { path, focus, .. }) => {
                let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                Some(NoticeChoice {
                    title: "Replace the file?".into(),
                    lines: vec![format!("{name} already exists in this folder.")],
                    buttons: ["Keep it".into(), "Replace it".into()],
                    focus: *focus,
                })
            }
            Some(Overlay::Confirm { pending, focus }) => {
                let (title, mut lines, action) = pending.confirm_text(&self.kits);
                if pending.reloads_session() {
                    lines.extend(self.lost_edits_warning());
                }
                Some(NoticeChoice { title: title.into(), lines, buttons: ["Keep".into(), action], focus: *focus })
            }
            _ => None,
        }
    }
}

/// A panel that only reads, scrolled by `key` to at most `max`; whether
/// the key closes it (Escape: the other keys do nothing).
fn scroll_or_close(key: &OverlayKey, scroll: &mut usize, max: usize) -> bool {
    match scrolled(key, *scroll, max) {
        Some(to) => *scroll = to,
        None => return *key == OverlayKey::Escape,
    }
    false
}

/// The scroll of a panel of `max + 1` positions after `key`, if `key` scrolls it.
fn scrolled(key: &OverlayKey, scroll: usize, max: usize) -> Option<usize> {
    match key {
        OverlayKey::Move(delta) => Some(scroll.min(max).saturating_add_signed(*delta).min(max)),
        OverlayKey::Edge(edge) => Some(edge.index_in(max + 1)),
        _ => None,
    }
}

/// User files named on one line of Help > Factory reset.
const NAMES_PER_LINE: usize = 3;

/// A path as Help shows it, `-` for none.
fn shown_path(path: Option<&std::path::Path>) -> String {
    path.map_or_else(|| "-".to_owned(), |p| p.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edge::Edge;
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

    #[test]
    fn the_history_panel_has_a_line_an_edit_past_the_steps_kept() {
        let library = Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#).unwrap().0;
        let mut s = Session::for_tests(library);
        let before = s.action_log.line_count();
        // More edits than the undo steps kept, without a message.
        for i in 0..70 {
            s.editor.set_pattern_beat_count(0, 1 + i % 2).unwrap();
            s.note_actions();
        }
        assert_eq!(s.action_log.line_count() - before, 70);
    }
}
