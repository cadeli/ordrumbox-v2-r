//! File > Export pattern as WAV and as MIDI: a modal chooses how many loops
//! of the pattern the file holds, then the folder is asked for. The count
//! chosen is kept for the next export, of either.

use ordrumbox_core::steps::MAX_LOOP_COUNT;
use ordrumbox_core::wording::count_label;

use super::Session;
use super::session_files::{NOTHING_TO_EXPORT, NOTHING_TO_RENDER};
use super::session_labels::modal_help;
use super::session_overlay::Overlay;
use super::session_types::RowKey;
use crate::file_request::{Export, FileTarget};
use crate::overlay_key::OverlayKey;
use crate::scale::Scale;
use crate::view::{Modal, Press};

/// The rows of settings: the loop count; then Cancel and Export.
const SETTINGS: usize = 1;

/// The exports of a pattern that loop it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LoopExport {
    Wav,
    Midi,
}

impl LoopExport {
    /// The export the folder is then asked for.
    const fn export(self) -> Export {
        match self {
            Self::Wav => Export::PatternWav,
            Self::Midi => Export::PatternMidi,
        }
    }

    /// The modal's title.
    const fn title(self) -> &'static str {
        match self {
            Self::Wav => "Export pattern as WAV",
            Self::Midi => "Export pattern as MIDI",
        }
    }
}

/// The modal's state: which export, of which pattern, how many loops, the control focused.
#[derive(Debug, Clone)]
pub(super) struct Draft {
    export: LoopExport,
    /// The pattern it is asked for, whichever is shown when it runs.
    target: FileTarget,
    pattern_name: String,
    loop_count: u32,
    row: usize,
}

impl Draft {
    /// The modal: the pattern, the loop count, Cancel and Export.
    pub(super) fn modal(&self) -> Modal {
        let lengths = (1..=MAX_LOOP_COUNT).map(|n| count_label(n, "loop")).collect();
        Modal::new(self.export.title())
            .text("Pattern", &self.pattern_name)
            .choice("Length", lengths, self.loop_index())
            .button("Cancel", false)
            .button("Export...", true)
            .help(modal_help(&[("Left/Right", "change"), ("Enter", "run")]))
            .focus(self.row)
    }

    /// The loop count's place among the lengths offered.
    fn loop_index(&self) -> usize {
        usize::try_from(self.loop_count.clamp(1, MAX_LOOP_COUNT) - 1).unwrap_or(0)
    }

    /// The loop count `press` leads to, from 1 to [`MAX_LOOP_COUNT`].
    fn change(&mut self, press: Press) {
        let count = usize::try_from(MAX_LOOP_COUNT).unwrap_or(usize::MAX);
        let index = press.index(self.loop_index(), count);
        self.loop_count = u32::try_from(index + 1).unwrap_or(MAX_LOOP_COUNT);
    }
}

impl Session {
    /// Ctrl+E (WAV) or Ctrl+Shift+M (MIDI):
    /// the modal, opened with the loop count of the last export.
    pub(super) fn open_loop_export(&mut self, export: LoopExport) {
        if export == LoopExport::Wav && self.render.is_none() {
            self.message = NOTHING_TO_RENDER.into();
            return;
        }
        let Some(pattern) = self.pattern() else {
            self.message = NOTHING_TO_EXPORT.into();
            return;
        };
        let pattern_name = pattern.display_name().to_owned();
        let target = FileTarget::Pattern(pattern.id.clone());
        let loop_count = self.chrome.export_loop_count;
        self.chrome.overlay = Some(Overlay::LoopExport(Draft { export, target, pattern_name, loop_count, row: 0 }));
    }

    /// A key while the modal is open; whether it was.
    pub(super) fn loop_export_key(&mut self, key: &OverlayKey) -> bool {
        let Some(Overlay::LoopExport(draft)) = &self.chrome.overlay else { return false };
        let action = key.row_key(draft.row, SETTINGS);
        self.loop_export_action(None, action);
        true
    }

    /// A click while the modal is open: outside it leaves it, on a control
    /// presses it; whether it was open.
    pub(super) fn loop_export_click(&mut self, width: i32, height: i32, scale: Scale, x: i32, y: i32) -> bool {
        let Some(Overlay::LoopExport(draft)) = &self.chrome.overlay else { return false };
        let (focus, action) = RowKey::from_hit(draft.modal().hit((width, height), scale, (x, y)), SETTINGS);
        self.loop_export_action(focus, action);
        true
    }

    /// `action` on the modal, `focus` focused first.
    fn loop_export_action(&mut self, focus: Option<usize>, action: RowKey) {
        let Some(Overlay::LoopExport(draft)) = &mut self.chrome.overlay else { return };
        match action.apply(focus, draft, |d| &mut d.row, Draft::change) {
            RowKey::Close => self.chrome.overlay = None,
            RowKey::Run => self.confirm_loop_export(),
            _ => {}
        }
    }

    /// The count chosen is kept, and the folder asked for.
    fn confirm_loop_export(&mut self) {
        let Some(Overlay::LoopExport(draft)) = self.chrome.overlay.take() else { return };
        self.chrome.export_loop_count = draft.loop_count;
        self.open_export_of(draft.export.export(), draft.target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::Step;

    fn draft(loop_count: u32) -> Draft {
        Draft { export: LoopExport::Wav, target: FileTarget::Whole, pattern_name: "p".into(), loop_count, row: 0 }
    }

    #[test]
    fn the_loop_count_steps_from_1_to_the_most() {
        let mut d = draft(1);
        d.change(Press::Step(Step::Previous));
        assert_eq!(d.loop_count, 1, "an arrow stops at 1");
        // ENTER or a click on the screen goes round.
        d.loop_count = MAX_LOOP_COUNT;
        d.change(Press::Activate);
        assert_eq!(d.loop_count, 1);
        for _ in 0..3 {
            d.change(Press::Step(Step::Next));
        }
        assert_eq!(d.loop_count, 4);
        d.loop_count = MAX_LOOP_COUNT;
        d.change(Press::Step(Step::Next));
        assert_eq!(d.loop_count, MAX_LOOP_COUNT, "an arrow stops at the most");
    }

    #[test]
    fn enter_on_cancel_closes_and_on_export_asks_for_the_folder() {
        let key = |row| OverlayKey::Enter.row_key(row, SETTINGS);
        assert_eq!(key(0), RowKey::Change(Press::Activate));
        assert_eq!(key(1), RowKey::Close);
        assert_eq!(key(2), RowKey::Run);
    }
}
