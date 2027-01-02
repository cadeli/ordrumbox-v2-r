//! A MIDI controller's knobs and pads: Edit > MIDI controls binds a control
//! change (a knob) or a note (a pad) to a control of the mix (the master
//! volume, the filter and the echo of the whole mix, a track's volume, pan,
//! filter cutoff, mute or sends) or to an action (Perform's moves, Evolve,
//! the transport...: `session_control_action.rs`): a list of them all, those
//! bound first (`view/control_list.rs`); LEARN on a line, then turn the knob or
//! hit the pad. The stage binds them from the screen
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
use crate::view::control_list::{ControlHit, ControlLine, ControlList, ControlListLayout, hit};
use std::time::Instant;

/// The key of the bindings in `settings.json`.
const CONTROLS_KEY: &str = "midiControls";
/// The longest a track's name is shown in a control's label.
const NAME_CHARS: usize = 10;
/// The panel's title.
const TITLE: &str = "MIDI controls";

/// The panel's state: the controls of the pattern shown, the one chosen, and
/// whether the next knob turned or pad hit is to be bound to it.
#[derive(Debug, Clone)]
pub(super) struct Draft {
    /// Those bound when the panel opened first: a line keeps its place while it is open.
    controls: Vec<Control>,
    names: Vec<String>,
    row: usize,
    /// The first line shown.
    first: usize,
    is_learning: bool,
}

impl Draft {
    fn selected(&self) -> Control {
        self.controls[self.row]
    }

    /// What `control` is called: "Master volume", "T3 KICK cutoff".
    fn label(&self, control: Control) -> String {
        label(control, control.track().and_then(|t| self.names.get(t)).map_or("", String::as_str))
    }

    /// The panel: a line for each control, with what `map` binds to it.
    pub(super) fn list(&self, map: &ControlMap) -> ControlList {
        let line = |&c: &Control| ControlLine {
            name: self.label(c),
            source: map.source_of(c).map(|source| source.to_string()),
        };
        ControlList {
            title: TITLE.to_owned(),
            lines: self.controls.iter().map(line).collect(),
            row: self.row,
            first: self.first,
            is_learning: self.is_learning,
            help: modal_help(&[("Enter", "learn"), ("Backspace", "clear")]),
        }
    }

    pub(super) fn layout(&self, (width, height, scale): (i32, i32, Scale)) -> ControlListLayout {
        ControlListLayout::new(width, height, scale, self.controls.len())
    }

    /// Line `row` chosen, and shown; a knob awaited on another no longer is.
    fn choose(&mut self, row: usize, window: (i32, i32, Scale)) {
        let row = row.min(self.controls.len().saturating_sub(1));
        self.is_learning &= row == self.row;
        self.row = row;
        self.first = self.layout(window).first(self.first, row);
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
        let mut controls = Control::all(names.len());
        // Those bound first, each group in its order.
        controls.sort_by_key(|&control| self.controls.source_of(control).is_none());
        self.chrome.overlay = Some(Overlay::Controls(Draft { controls, names, row: 0, first: 0, is_learning: false }));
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
        match (&self.chrome.overlay, self.chrome.learn) {
            (Some(Overlay::Controls(draft)), _) => draft.is_learning.then(|| draft.selected()),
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
    /// moves what it is bound to; the list open shows its line.
    fn turn_control(&mut self, source: ControlSource, value: u8) -> bool {
        if let Some(control) = self.control_learning() {
            let is_let_go = value == 0 && matches!(source, ControlSource::Pad(_));
            if !is_let_go {
                self.bind_control(source, control);
            }
            return !is_let_go;
        }
        let is_line_found = self.show_bound_line(source);
        let muted = self.followed.muted;
        match self.controls.turn(source, value) {
            None => is_line_found,
            Some(Turn::Action(action, gesture)) => {
                self.run_action(action, gesture, Instant::now());
                true
            }
            Some(Turn::Mix) => {
                self.post_controls();
                is_line_found || self.followed.muted != muted || self.is_stage_open() || self.is_pedals_open()
            }
        }
    }

    /// `source` bound to `control`, which waited for it.
    fn bind_control(&mut self, source: ControlSource, control: Control) {
        let is_modal = matches!(self.chrome.overlay, Some(Overlay::Controls(_)));
        if let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay {
            draft.is_learning = false;
        } else {
            self.chrome.learn = Some(Learn::Control);
        }
        let control = if is_modal { control } else { control_for(source, control) };
        // A pad held may be the one bound to something else: what it held is let go.
        self.release_perform(Holder::Midi, None, Instant::now());
        self.controls.bind(source, control);
        self.message = format!("{source}: {}", self.control_label(control));
        self.save_controls();
        self.post_controls();
    }

    /// The line of what `source` is bound to chosen, in the list open;
    /// whether it was another.
    fn show_bound_line(&mut self, source: ControlSource) -> bool {
        let window = self.chrome.window_size();
        let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay else { return false };
        let is_bound = |&control: &Control| self.controls.source_of(control) == Some(source);
        match draft.controls.iter().position(is_bound).filter(|&row| row != draft.row) {
            Some(row) => draft.choose(row, window),
            None => return false,
        }
        true
    }

    /// A key while the list is open; whether it was.
    pub(super) fn controls_key(&mut self, key: &OverlayKey) -> bool {
        let window = self.chrome.window_size();
        let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay else { return false };
        match key {
            OverlayKey::Escape if draft.is_learning => draft.is_learning = false,
            OverlayKey::Escape => self.chrome.overlay = None,
            OverlayKey::Move(delta) => draft.choose(draft.row.saturating_add_signed(*delta), window),
            OverlayKey::Edge(edge) => draft.choose(edge.index_in(draft.controls.len()), window),
            OverlayKey::Enter | OverlayKey::Letter(' ') => draft.is_learning = !draft.is_learning,
            OverlayKey::Back => self.clear_control(),
            OverlayKey::Side(_) | OverlayKey::Letter(_) => {}
        }
        true
    }

    /// The control chosen bound to nothing.
    fn clear_control(&mut self) {
        let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay else { return };
        draft.is_learning = false;
        let (control, label) = (draft.selected(), draft.label(draft.selected()));
        let was_bound = self.controls.source_of(control).is_some();
        self.release_perform(Holder::Midi, None, Instant::now());
        self.controls.unbind(control);
        self.message = if was_bound { format!("{label}: let go") } else { format!("{label}: not bound") };
        self.save_controls();
        self.post_controls();
    }

    /// A click while the list is open: beside it, it closes; on a line it
    /// chooses it, or does what its button says; whether it was open.
    pub(super) fn controls_click(&mut self, width: i32, height: i32, scale: Scale, x: i32, y: i32) -> bool {
        let window = (width, height, scale);
        let Some(Overlay::Controls(draft)) = &mut self.chrome.overlay else { return false };
        match hit(&draft.list(&self.controls), &draft.layout(window), (x, y)) {
            ControlHit::Outside | ControlHit::Close => self.chrome.overlay = None,
            ControlHit::Line(row) => draft.choose(row, window),
            ControlHit::Learn(row) => {
                draft.choose(row, window);
                // A second click while it waits stops waiting.
                draft.is_learning = !draft.is_learning;
            }
            ControlHit::Clear(row) => {
                draft.choose(row, window);
                self.clear_control();
            }
            ControlHit::Inside => {}
        }
        true
    }
}
