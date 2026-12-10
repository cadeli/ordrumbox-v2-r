//! A MIDI controller's knobs: Edit > MIDI controls binds a control change
//! (a knob of the controller) to the master volume or to a track's volume,
//! pan, filter cutoff or mute (choose the control, press Learn, turn the
//! knob); and a knob turned then moves what it is bound to, on top of the
//! tracks' settings. The bindings are a setting
//! (`midiControls`); the knobs' places are not saved, nor an undo step.

use super::session_labels::modal_help;
use ordrumbox_engine::{Control, ControlMap, Knob};

use super::Session;
use super::session_overlay::Overlay;
use super::session_types::OverlayKey;
use crate::scale::Scale;
use crate::store;
use crate::view::{Modal, ModalHit, Press};

/// The key of the bindings in `settings.json`.
const KEY: &str = "midiControls";
/// The longest a track's name is shown in a control's label.
const NAME_CHARS: usize = 10;
/// The modal's title.
const TITLE: &str = "MIDI controls";
/// The widest text of the Knob row, `CC 127, channel 16`: the modal keeps its width.
const KNOB_CHARS: usize = 18;

/// A control of the modal: the choice of a control, then its buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Control,
    Learn,
    Clear,
    Close,
}

const ROWS: [Row; 4] = [Row::Control, Row::Learn, Row::Clear, Row::Close];

/// The modal's state: the controls of the pattern shown, the one chosen, and
/// whether the next control change turned is the knob to bind to it.
#[derive(Debug, Clone)]
pub(super) struct Draft {
    controls: Vec<Control>,
    names: Vec<String>,
    at: usize,
    row: usize,
    learning: bool,
}

impl Draft {
    fn selected(&self) -> Control {
        self.controls[self.at]
    }

    /// What `control` is called: "Master volume", "T3 KICK cutoff".
    fn label(&self, control: Control) -> String {
        match control.track() {
            None => {
                let what = control.what();
                format!("{}{}", what[..1].to_uppercase(), &what[1..])
            }
            Some(t) => {
                let name: String = self.names.get(t).map_or("", String::as_str).chars().take(NAME_CHARS).collect();
                format!("T{} {name} {}", t + 1, control.what())
            }
        }
    }

    /// The modal: the control chosen, its knob, then Learn (lit while it
    /// waits for a knob), Clear and Close.
    pub(super) fn modal(&self, map: &ControlMap) -> Modal {
        let labels = self.controls.iter().map(|&c| self.label(c)).collect();
        let knob = match (self.learning, map.knob_of(self.selected())) {
            (true, _) => "turn a knob...".to_owned(),
            (false, Some(Knob { channel, controller })) => format!("CC {controller}, channel {}", channel + 1),
            (false, None) => "not bound".to_owned(),
        };
        Modal::new(TITLE)
            .choice("Control", labels, self.at)
            .text("Knob", format!("{knob:<KNOB_CHARS$}"))
            .button("Learn", self.learning)
            .button("Clear", false)
            .button("Close", false)
            .help(modal_help(&[("Left Right", "control"), ("Enter", "run")]))
            .focus(self.row)
    }

    /// The control chosen moved by `press`; a knob awaited no longer is.
    fn change(&mut self, press: Press) {
        self.at = press.index(self.at, self.controls.len());
        self.learning = false;
    }
}

impl Session {
    /// Edit > MIDI controls.
    pub fn open_controls(&mut self) {
        let Some(pattern) = self.pattern() else {
            self.message = "MIDI controls: no pattern".into();
            return;
        };
        let names: Vec<String> = pattern.tracks.iter().map(|t| t.name.clone()).collect();
        self.chrome.overlay = Some(Overlay::Controls(Draft {
            controls: Control::all(names.len()),
            names,
            at: 0,
            row: 0,
            learning: false,
        }));
    }

    /// The bindings of the settings file; what is wrong with them is shown at startup.
    pub(super) fn load_controls(&mut self) {
        if let Some(value) = self.saving.setting(KEY) {
            let (map, issues) = ControlMap::from_json(&value);
            self.status.extend(issues.into_iter().map(|issue| format!("settings.json: {KEY}: {issue}")));
            self.controls = map;
        }
    }

    fn save_controls(&mut self) {
        let Some(path) = &self.saving.settings_file else {
            self.message = "MIDI controls not saved: no user data folder".into();
            return;
        };
        if let Err(e) = store::save_setting(path, KEY, self.controls.to_json()) {
            self.message = format!("MIDI controls not saved: {}: {e}", path.display());
        }
    }

    /// The live mix the knobs make, given to the engine; the mutes shown.
    fn post_controls(&mut self) {
        let mix = *self.controls.mix();
        self.playback.set_live_mix(mix);
        self.set_live_muted(mix.muted);
    }

    /// A MIDI control change: `value` (0–127) of controller `controller` on
    /// `channel`. While the modal learns, it binds the knob to the control
    /// chosen; else it moves the control the knob is bound to. True when
    /// something shown changed.
    pub fn midi_control(&mut self, channel: u8, controller: u8, value: u8) -> bool {
        let knob = Knob { channel, controller };
        if let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay
            && draft.learning
        {
            draft.learning = false;
            let (control, label) = (draft.selected(), draft.label(draft.selected()));
            self.controls.bind(knob, control);
            self.message = format!("CC {controller}, channel {}: {label}", channel + 1);
            self.save_controls();
            self.post_controls();
            return true;
        }
        let muted = self.followed.muted;
        if self.controls.turn(knob, value).is_none() {
            return false;
        }
        self.post_controls();
        self.followed.muted != muted
    }

    /// A key while the modal is open; whether it was.
    pub(super) fn controls_key(&mut self, key: &OverlayKey) -> bool {
        let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay else { return false };
        let last = ROWS.len() - 1;
        match key {
            OverlayKey::Escape => self.chrome.overlay = None,
            OverlayKey::Move(delta) => {
                draft.row = draft.row.saturating_add_signed(*delta).min(last);
                draft.learning = false;
            }
            OverlayKey::Edge(edge) => {
                draft.row = edge.index_in(last + 1);
                draft.learning = false;
            }
            OverlayKey::Side(step) => draft.change(Press::Step(*step)),
            OverlayKey::Enter => self.run_controls_row(Press::Activate),
            OverlayKey::Back | OverlayKey::Letter(_) => {}
        }
        true
    }

    /// `press` on the focused control.
    fn run_controls_row(&mut self, press: Press) {
        let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay else { return };
        match ROWS[draft.row] {
            Row::Control => draft.change(press),
            Row::Learn => draft.learning = !draft.learning,
            Row::Clear => {
                let (control, label) = (draft.selected(), draft.label(draft.selected()));
                draft.learning = false;
                let had_knob = self.controls.knob_of(control).is_some();
                self.controls.unbind(control);
                self.message = if had_knob { format!("{label}: knob let go") } else { format!("{label}: no knob") };
                self.save_controls();
                self.post_controls();
            }
            Row::Close => self.chrome.overlay = None,
        }
    }

    /// A click while the modal is open: outside it leaves it, on a control
    /// focuses it and presses it; whether it was open.
    pub(super) fn controls_click(&mut self, width: i32, height: i32, scale: Scale, x: i32, y: i32) -> bool {
        let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay else { return false };
        match draft.modal(&self.controls).hit((width, height), scale, (x, y)) {
            ModalHit::Outside => self.chrome.overlay = None,
            ModalHit::Control { index, press } if index < ROWS.len() => {
                // A click on Learn while it waits stops waiting, as ENTER does.
                if ROWS[index] != Row::Learn {
                    draft.learning = false;
                }
                draft.row = index;
                self.run_controls_row(press);
            }
            ModalHit::Control { .. } | ModalHit::Inside => {}
        }
        true
    }
}
