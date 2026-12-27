//! A MIDI controller's knobs and pads: Edit > MIDI controls binds a control
//! change (a knob) or a note (a pad) to a control of the mix (the master
//! volume, the filter and the echo of the whole mix, a track's volume, pan,
//! filter cutoff, mute or sends) or to an action (Perform's moves, Evolve,
//! the transport...: `session_control_action.rs`): choose the control, press
//! Learn, then turn the knob or hit the pad. The stage binds them from the screen
//! (`session_jam_learn.rs`). A knob turned then moves what it is bound to, on
//! top of the tracks' settings; a pad bound plays no track. The bindings are a
//! setting (`midiControls`); the knobs' places are not saved, nor an undo step.

use super::session_labels::modal_help;
use ordrumbox_core::wording::capitalized;
use ordrumbox_engine::{Control, ControlMap, ControlSource, Knob, MidiNote, NoteSet, Turn};

use super::Session;
use super::session_jam_learn::{Learn, control_for};
use super::session_overlay::Overlay;
use super::session_perform_hold::Holder;
use super::session_user_data::NO_USER_FOLDER;
use crate::overlay_key::OverlayKey;
use crate::scale::Scale;
use crate::view::{Modal, ModalHit, Press};
use std::time::Instant;

/// The key of the bindings in `settings.json`.
const CONTROLS_KEY: &str = "midiControls";
/// The longest a track's name is shown in a control's label.
const NAME_CHARS: usize = 10;
/// The modal's title.
const TITLE: &str = "MIDI controls";
/// The widest text of the Knob row, `note 127, channel 16`, or what it waits
/// for: the modal keeps its width.
const SOURCE_CHARS: usize = 24;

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
/// whether the next knob turned or pad hit is to be bound to it.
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
        label(control, control.track().and_then(|t| self.names.get(t)).map_or("", String::as_str))
    }

    /// The modal: the control chosen, its knob or its pad, then Learn (lit while
    /// it waits for one), Clear and Close.
    pub(super) fn modal(&self, map: &ControlMap) -> Modal {
        let labels = self.controls.iter().map(|&c| self.label(c)).collect();
        let source = match (self.learning, map.source_of(self.selected())) {
            (true, _) => "turn a knob, hit a pad...".to_owned(),
            (false, Some(source)) => source.to_string(),
            (false, None) => "not bound".to_owned(),
        };
        Modal::new(TITLE)
            .choice("Control", labels, self.at)
            .text("Knob, pad", format!("{source:<SOURCE_CHARS$}"))
            .button("Learn", self.learning)
            .button("Clear", false)
            .button("Close", false)
            .help(modal_help(&[("Left/Right", "control"), ("Enter", "run")]))
            .focus(self.row)
    }

    /// The control chosen moved by `press`; a knob awaited no longer is.
    fn change(&mut self, press: Press) {
        self.at = press.index(self.at, self.controls.len());
        self.learning = false;
    }
}

/// What `control` is called, its track named `name`.
fn label(control: Control, name: &str) -> String {
    let Some(t) = control.track() else { return capitalized(control.what()) };
    let name: String = name.chars().take(NAME_CHARS).collect();
    format!("T{} {name} {}", t + 1, control.what())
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
        if let Some(value) = self.saving.setting(CONTROLS_KEY) {
            let (map, issues) = ControlMap::from_json(&value);
            self.status.extend(issues.into_iter().map(|issue| format!("settings.json: {CONTROLS_KEY}: {issue}")));
            self.controls = map;
        }
    }

    fn save_controls(&mut self) {
        if self.saving.settings_file.is_none() {
            self.message = format!("MIDI controls not saved: {NO_USER_FOLDER}");
        } else if let Err(e) = self.saving.save_setting("MIDI controls", CONTROLS_KEY, self.controls.to_json()) {
            self.message = e;
        }
    }

    /// The live mix the knobs make, given to the engine; the mutes shown.
    pub(super) fn post_controls(&mut self) {
        let mix = *self.controls.mix();
        self.playback.set_live_mix(mix);
        self.set_live_muted(mix.muted);
    }

    /// What `control` is called, on the pattern shown.
    pub(super) fn control_label(&self, control: Control) -> String {
        label(control, control.track().and_then(|t| self.track(t)).map_or("", |track| track.name.as_str()))
    }

    /// The notes of the pads bound: they play no track. Every note while a
    /// control waits for one.
    #[must_use]
    pub fn bound_pads(&self) -> NoteSet {
        if self.control_learning().is_some() { NoteSet::EVERY } else { self.controls.pads() }
    }

    /// The control that waits for a knob or a pad: the one of the modal, or the one clicked on the stage.
    fn control_learning(&self) -> Option<Control> {
        match (&self.chrome.overlay, self.chrome.stage.learn) {
            (Some(Overlay::Controls(draft)), _) => draft.learning.then(|| draft.selected()),
            (_, Some(Learn::Source(control))) => Some(control),
            _ => None,
        }
    }

    /// A MIDI control change: `value` (0–127) of controller `controller` on
    /// `channel`. True when something shown changed.
    pub fn midi_control(&mut self, channel: u8, controller: u8, value: u8) -> bool {
        self.turn_control(ControlSource::Knob(Knob { channel, controller }), value)
    }

    /// The pad of `note`, one of [`Self::bound_pads`], hit at `velocity`
    /// (1–127) or let go (0). True when something shown changed.
    pub fn midi_pad(&mut self, note: MidiNote, velocity: u8) -> bool {
        self.turn_control(ControlSource::Pad(note), velocity)
    }

    /// `source` at `value`: bound to the control that waits for one, else it
    /// moves what it is bound to.
    fn turn_control(&mut self, source: ControlSource, value: u8) -> bool {
        if let Some(control) = self.control_learning() {
            let is_let_go = value == 0 && matches!(source, ControlSource::Pad(_));
            if !is_let_go {
                self.bind_control(source, control);
            }
            return !is_let_go;
        }
        let muted = self.followed.muted;
        match self.controls.turn(source, value) {
            None => false,
            Some(Turn::Action(action, gesture)) => {
                self.run_action(action, gesture, Instant::now());
                true
            }
            Some(Turn::Mix) => {
                self.post_controls();
                self.followed.muted != muted || self.is_stage_open()
            }
        }
    }

    /// `source` bound to `control`, which waited for it.
    fn bind_control(&mut self, source: ControlSource, control: Control) {
        let is_modal = matches!(self.chrome.overlay, Some(Overlay::Controls(_)));
        if let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay {
            draft.learning = false;
        } else {
            self.chrome.stage.learn = Some(Learn::Control);
        }
        let control = if is_modal { control } else { control_for(source, control) };
        // A pad held may be the one bound to something else: what it held is let go.
        self.release_perform(Holder::Midi, None, Instant::now());
        self.controls.bind(source, control);
        self.message = format!("{source}: {}", self.control_label(control));
        self.save_controls();
        self.post_controls();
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
                let was_bound = self.controls.source_of(control).is_some();
                self.release_perform(Holder::Midi, None, Instant::now());
                self.controls.unbind(control);
                self.message = if was_bound { format!("{label}: let go") } else { format!("{label}: not bound") };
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
