//! Edit > Quantize and Edit > Humanize: the notes of the zone selected (else
//! of the cursor's track, else of the pattern) moved towards the lines of a
//! grid, or off them and to other velocities by a random amount. A modal
//! chooses two settings, then runs the tool as one undo step. Notes recorded
//! off the grid (`shiftSteps`) come back to their step with a full strength.

use ordrumbox_core::wording::count_label;
use ordrumbox_logic::humanize::Humanize;
use ordrumbox_logic::quantize::{Quantize, Scope};

use super::Session;
use super::session_labels::modal_help;
use super::session_overlay::Overlay;
use super::session_types::RowKey;
use super::session_zone::zone_label;
use crate::overlay_key::OverlayKey;
use crate::scale::Scale;
use crate::view::{Modal, Press};

/// The grids offered: lines to a beat, and how they are called.
const GRIDS: [(u32, &str); 4] = [(1, "1/4"), (2, "1/8"), (4, "1/16"), (8, "1/32")];
/// The strengths offered, in percent.
const STRENGTHS: [u32; 4] = [25, 50, 75, 100];
/// The ranges Humanize offers, either way, in percent: of a step for the
/// timing, of the note's velocity for the velocity.
const SPREADS: [u32; 5] = [0, 5, 10, 20, 30];

/// The tool the modal runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Quantize,
    Humanize,
}

impl Tool {
    fn title(self) -> &'static str {
        match self {
            Self::Quantize => "Quantize",
            Self::Humanize => "Humanize",
        }
    }

    /// How many values each setting has.
    fn value_counts(self) -> [usize; 2] {
        match self {
            Self::Quantize => [GRIDS.len(), STRENGTHS.len()],
            Self::Humanize => [SPREADS.len(); 2],
        }
    }

    /// The values the modal opens with: sixteenths at 100 %; ±10 % and ±10 %.
    fn defaults(self) -> [usize; 2] {
        match self {
            Self::Quantize => [2, STRENGTHS.len() - 1],
            Self::Humanize => [2, 2],
        }
    }

    /// The two settings: their labels and the options of each.
    fn settings(self) -> [(&'static str, Vec<String>); 2] {
        let spreads = |of: &str| SPREADS.iter().map(|p| format!("±{p} %{of}")).collect();
        match self {
            Self::Quantize => [
                ("Grid", GRIDS.iter().map(|(_, name)| (*name).to_owned()).collect()),
                ("Strength", STRENGTHS.iter().map(|p| format!("{p} %")).collect()),
            ],
            Self::Humanize => [("Timing", spreads(" of a step")), ("Velocity", spreads(""))],
        }
    }
}

/// The rows of settings; then Cancel, and the button that runs the tool.
const SETTINGS: usize = 2;

/// The modal's state: which tool, which notes, and how.
#[derive(Debug, Clone)]
pub(super) struct Draft {
    tool: Tool,
    scope: Scope,
    /// What the scope is, for the modal and the message.
    what: String,
    values: [usize; 2],
    row: usize,
}

impl Draft {
    fn quantize(&self) -> Quantize {
        Quantize { lines_per_beat: GRIDS[self.values[0]].0, strength: f64::from(STRENGTHS[self.values[1]]) / 100.0 }
    }

    fn humanize(&self) -> Humanize {
        let share = |index: usize| f64::from(SPREADS[index]) / 100.0;
        Humanize { shift_steps: share(self.values[0]), velocity_share: share(self.values[1]) }
    }

    /// The modal: the notes, the two settings, Cancel and the tool's button.
    pub(super) fn modal(&self) -> Modal {
        let [(first, first_options), (second, second_options)] = self.tool.settings();
        Modal::new(self.tool.title())
            .text("Notes", &self.what)
            .choice(first, first_options, self.values[0])
            .choice(second, second_options, self.values[1])
            .button("Cancel", false)
            .button(self.tool.title(), true)
            .help(modal_help(&[("Left/Right", "change"), ("Enter", "run")]))
            .focus(self.row)
    }

    /// The value of the focused setting that `press` leads to.
    fn change(&mut self, press: Press) {
        let Some(count) = self.tool.value_counts().get(self.row).copied() else { return };
        let value = &mut self.values[self.row];
        *value = press.index(*value, count);
    }
}

impl Session {
    /// Edit > Quantize or Edit > Humanize: the modal of `tool`.
    pub(super) fn open_note_tool(&mut self, tool: Tool) {
        if self.pattern().is_none() {
            self.message = format!("{}: no pattern", tool.title().to_lowercase());
            return;
        }
        let (scope, what) = self.note_tool_scope();
        let values = tool.defaults();
        self.chrome.overlay = Some(Overlay::NoteTool(Draft { tool, scope, what, values, row: 0 }));
    }

    /// The notes a tool takes, and how the modal calls them: those of the zone
    /// of the view shown, else of the track, else of the pattern.
    fn note_tool_scope(&self) -> (Scope, String) {
        let is_roll = self.piano_roll_open();
        if let Some(zone) = self.roll_zone().filter(|_| is_roll) {
            return (Scope::Roll(zone), format!("the zone: {}", self.roll_zone_label(&zone)));
        }
        if let Some(zone) = self.selection.zone.filter(|_| !is_roll) {
            return (Scope::Zone(zone), format!("the zone: {}", zone_label(&zone)));
        }
        let track = if is_roll { self.editor_track() } else { self.selection.cursor.map(|cursor| cursor.track) };
        match track {
            Some(t) => (Scope::Track(t), format!("track {} {}", t + 1, self.track_name(t))),
            None => (Scope::Pattern, "the whole pattern".to_owned()),
        }
    }

    /// A key while the modal is open; whether it was.
    pub(super) fn note_tool_key(&mut self, key: &OverlayKey) -> bool {
        let Some(Overlay::NoteTool(draft)) = &self.chrome.overlay else { return false };
        let action = key.row_key(draft.row, SETTINGS);
        self.note_tool_action(None, action);
        true
    }

    /// A click while the modal is open: outside it leaves it, on a control
    /// presses it; whether it was open.
    pub(super) fn note_tool_click(&mut self, width: i32, height: i32, scale: Scale, x: i32, y: i32) -> bool {
        let Some(Overlay::NoteTool(draft)) = &self.chrome.overlay else { return false };
        let (focus, action) = RowKey::from_hit(draft.modal().hit((width, height), scale, (x, y)), SETTINGS);
        self.note_tool_action(focus, action);
        true
    }

    /// `action` on the modal, `focus` focused first.
    fn note_tool_action(&mut self, focus: Option<usize>, action: RowKey) {
        let Some(Overlay::NoteTool(draft)) = &mut self.chrome.overlay else { return };
        match action.apply(focus, draft, |d| &mut d.row, Draft::change) {
            RowKey::Close => self.chrome.overlay = None,
            RowKey::Run => self.apply_note_tool(),
            _ => {}
        }
    }

    fn apply_note_tool(&mut self) {
        let Some(Overlay::NoteTool(draft)) = self.chrome.overlay.take() else { return };
        self.undoable(|s| {
            let (changed, done) = match draft.tool {
                Tool::Quantize => {
                    let moved = s.editor.quantize(s.pattern_index, draft.scope, draft.quantize());
                    let (grid, strength) = (GRIDS[draft.values[0]].1, STRENGTHS[draft.values[1]]);
                    (moved, format!("Quantized {} to {grid} at {strength} %", count_label(moved, "note")))
                }
                Tool::Humanize => {
                    let how = draft.humanize();
                    let changed = s.editor.humanize(s.pattern_index, draft.scope, how, &mut s.generators.rng);
                    let (timing, velocity) = (SPREADS[draft.values[0]], SPREADS[draft.values[1]]);
                    let done = format!(
                        "Humanized {} by ±{timing} % of a step, ±{velocity} % velocity",
                        count_label(changed, "note")
                    );
                    (changed, done)
                }
            };
            if changed > 0 {
                s.edited();
            }
            s.message = format!("{done} — {}", draft.what);
        });
    }
}
