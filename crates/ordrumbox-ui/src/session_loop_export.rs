//! File > Export pattern as WAV and as MIDI: a modal chooses how many loops
//! of the pattern the file holds, then the folder is asked for. The count
//! chosen is kept for the next export, of either.

use ordrumbox_core::steps::MAX_LOOP_COUNT;
use ordrumbox_core::wording::count_label;

use super::Session;
use super::session_files::{NOTHING_TO_EXPORT, NOTHING_TO_RENDER};
use super::session_form::{FormState, SettingsDraft};
use super::session_labels::settings_help;
use super::session_overlay::Overlay;
use crate::file_request::{Export, FileTarget};
use crate::view::Modal;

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
    state: FormState,
}

impl SettingsDraft for Draft {
    /// The modal: the pattern, the loop count, Cancel and Export.
    fn modal(&self) -> Modal {
        let lengths = (1..=MAX_LOOP_COUNT).map(|n| count_label(n, "loop")).collect();
        Modal::new(self.export.title())
            .text("Pattern", &self.pattern_name)
            .choice("Length", lengths, self.loop_index())
            .button("Cancel", false)
            .button("Export...", true)
            .help(settings_help("export"))
            .focus(self.state.row())
    }

    fn state(&self) -> FormState {
        self.state
    }

    fn state_mut(&mut self) -> &mut FormState {
        &mut self.state
    }

    /// The loop count, from 1 to [`MAX_LOOP_COUNT`].
    fn choose(&mut self, _setting: usize, option: usize) {
        self.loop_count = u32::try_from(option).map_or(MAX_LOOP_COUNT, |option| (option + 1).min(MAX_LOOP_COUNT));
    }
}

impl Draft {
    /// The loop count's place among the lengths offered.
    fn loop_index(&self) -> usize {
        usize::try_from(self.loop_count.clamp(1, MAX_LOOP_COUNT) - 1).unwrap_or(0)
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
        self.chrome.overlay =
            Some(Overlay::LoopExport(Draft { export, target, pattern_name, loop_count, state: FormState::default() }));
    }

    /// The count chosen is kept, and the folder asked for.
    pub(super) fn confirm_loop_export(&mut self) {
        let Some(Overlay::LoopExport(draft)) = self.chrome.overlay.take() else { return };
        self.chrome.export_loop_count = draft.loop_count;
        self.open_export_of(draft.export.export(), draft.target);
    }
}
