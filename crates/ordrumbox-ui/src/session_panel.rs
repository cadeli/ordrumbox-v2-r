//! The session's side of the editors' widgets: what the track editor, the
//! note editor, the kit editor's controls and the grid's volume sliders show
//! (built at every frame from the library, the kits and the player), and
//! what a click, a drag, the wheel, a key or a typed number on them does.
//!
//! This file lays the widgets out; `session_panel_views.rs` builds what they
//! show, `session_panel_input.rs` takes the mouse and the keys,
//! `session_panel_dispatch.rs` sends each control to what it does, and
//! `session_panel_edit.rs` makes the edits.

use ordrumbox_core::{Note, Pattern};

use super::Session;
use super::session_types::{MainEditor, Workspace};
use crate::control::Spec;
use crate::editors::{
    self, FX_DEFS, FX_KNOBS, GENERATION_COMPOSE, GENERATION_DENSITY, GENERATION_ENGINE, GENERATION_GROOVY,
    GENERATION_MANUAL, GenerationRow, KIT_KNOBS, KNOB_BAR, LOOP_PROPS, NOTE_GROUPS, NOTE_KNOBS, NoteRow,
};
use crate::panel::{EditorTab, Id, Item, Kind, Skin, ViewButton};
use crate::panes::EditorPane;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::{frame, view};

/// The editors' widgets on screen.
#[derive(Debug, Default)]
pub struct PanelLayout {
    pub items: Vec<Item>,
    /// Where the items of the LFO popup start, which go over everything else.
    pub over: usize,
    /// Width the track editor takes on the right (0: not shown).
    pub right: i32,
}

/// The keys the widgets read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelKey {
    Up,
    Down,
    Left,
    Right,
    Minus,
    Plus,
    Enter,
    Space,
    Escape,
    Tab,
    PageUp,
    PageDown,
    Home,
    End,
    Backspace,
}

/// What the note editor edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoteTarget {
    /// Note `n` of the track.
    Note(usize),
    /// A step without a note.
    Empty { beat: i32, step: i32 },
    /// The default note shown for a track without notes.
    Detached,
}

/// Width of the track editor on a `width`-wide window.
fn panel_width(width: i32, scale: Scale) -> i32 {
    (view::TRACK_EDITOR_WIDTH * scale).min(width / 2)
}

/// Where the controls of the track editor start across a `width`-wide
/// window, and their width, the editor shown or not.
pub(super) fn track_editor_column(width: i32, scale: Scale) -> (i32, i32) {
    /// The metal at each side of them (at scale 1).
    const SIDE: i32 = 10;
    let right = panel_width(width, scale);
    (width - right + SIDE * scale, right - 2 * SIDE * scale)
}

/// Width the track editor takes on the right of a `width`-wide window when
/// it is shown (0: the window is too narrow for it).
#[must_use]
pub(super) fn track_editor_room(width: i32, scale: Scale) -> i32 {
    /// The narrowest window (at scale 1) with room for the track editor.
    const TRACK_EDITOR_MIN_WINDOW: i32 = 480;
    if width >= TRACK_EDITOR_MIN_WINDOW * scale { panel_width(width, scale) } else { 0 }
}

impl Session {
    // ─── What is shown ───────────────────────────────────────────────────────

    /// The track the track editor edits: the focused one, else the first.
    pub(super) fn editor_track(&self) -> Option<usize> {
        self.focus_track().or_else(|| self.pattern().filter(|p| !p.tracks.is_empty()).map(|_| 0))
    }

    /// The track the track commands act on (M, S, copy, delete, lock...): the
    /// focused one, else the one the view shows as edited; `None` when nothing on screen says which.
    pub(super) fn edited_track(&self) -> Option<usize> {
        // The synth editor names the track beside its USE ON button.
        let names_edited = self.is_track_editor_shown() || self.synth_open();
        let is_named = (names_edited && self.missing_instrument().is_none())
            || self.is_pedals_open()
            || matches!(self.workspace, Workspace::PianoRoll | Workspace::Mixer | Workspace::Stage);
        self.focus_track().or_else(|| self.editor_track().filter(|_| is_named))
    }

    /// What control `id` is called, over its menu and its entry.
    pub(super) fn control_title(&self, id: Id) -> String {
        let field = if let Id::SynthField(fi) = id { self.synth_field_tip(fi) } else { None };
        field.map_or_else(|| control_name(id).0.to_owned(), |[name, _]| name)
    }

    /// The widgets of a `width` × `height` window.
    pub(super) fn panel_layout(&self, width: i32, height: i32, scale: Scale) -> PanelLayout {
        let mut layout = PanelLayout::default();
        self.header_items(&mut layout, width, scale);
        if !self.is_jam_open() {
            // The pads are in its place.
            self.live_bar_items(&mut layout, width, height, scale);
        }
        // The window split: the main editor top-left, the track editor down the right.
        let right = self.track_editor_width(width, scale);
        let body = self.body((width, height, scale));
        layout.right = right;
        // The track editor, always down the right edge (when shown).
        if right > 0 {
            self.track_editor_items(&mut layout, (width, right), (body.main_bottom, body.panels_bottom), scale);
        }
        // The note editor, under the grid or the piano roll, in a card of its own.
        if body.note.h > 0 {
            self.note_editor_items(&mut layout, body.note, body.panels_bottom, scale);
        }
        // The main editor (top-left): exactly one of the kit editor, the song
        // panel, the piano roll, the synth editor, or the grid.
        match self.main_editor() {
            MainEditor::Kit => self.kit_editor_items(&mut layout, (width, height, scale)),
            MainEditor::Song => self.song_items(&mut layout, width, height, scale),
            MainEditor::PianoRoll => self.roll_items(&mut layout, (width, height, scale)),
            MainEditor::Synth => self.synth_items(&mut layout, (width, height, scale)),
            MainEditor::Mixer => self.mixer_items(&mut layout, (width, height, scale)),
            MainEditor::Orbit => self.orbit_items(&mut layout, (width, height, scale)),
            MainEditor::Pedals => self.pedal_items(&mut layout, (width, height, scale)),
            MainEditor::Stage => self.stage_items(&mut layout, (width, height, scale)),
            MainEditor::Grid => {
                if let Some(pattern) = self.pattern() {
                    self.grid_items(&mut layout, pattern, &body, scale);
                }
            }
        }
        self.mark_lfos(&mut layout.items, (width, height, scale));
        self.mark_taken_back(&mut layout.items, scale);
        self.lfo_popup_items(&mut layout, (width, height, scale));
        layout
    }

    /// The track editor down the right edge of a window `width` wide: its
    /// column is `right` wide, its controls end at `bottom`, its metal at
    /// `metal_bottom`.
    fn track_editor_items(
        &self,
        layout: &mut PanelLayout,
        (width, right): (i32, i32),
        (bottom, metal_bottom): (i32, i32),
        scale: Scale,
    ) {
        let s = scale;
        let top = frame::body_top(scale);
        let back = Rect::new(width - right, top - 4 * s, right, metal_bottom - top + 4 * s);
        layout.items.push(Item::new(None, back, Kind::Panel).skinned(Skin::Metal));
        let (x, w) = track_editor_column(width, scale);
        let area = Rect::new(x, top, w, bottom - top);
        let items = match self.editor_track().and_then(|t| self.track_view(t)) {
            Some(view) => editors::track_editor(&view, &self.editors, area, scale),
            None => editors::empty_track_editor(area, scale),
        };
        let items = match self.missing_instrument() {
            Some(name) => editors::without_instrument(items, name, editors::track_editor_cards(area, scale), scale),
            None => items,
        };
        // The controls in the cards' look, as the header's; the texts keep
        // their own colours.
        layout.items.extend(items.into_iter().map(Item::on_card));
    }

    /// The note editor in `r`, its cards on the metal of the hardware look,
    /// from the window's edge to the track editor's and down to `metal_bottom`.
    fn note_editor_items(&self, layout: &mut PanelLayout, r: Rect, metal_bottom: i32, scale: Scale) {
        let s = scale;
        // `r` is centred in the main editor: its margin is on both sides.
        let back = Rect::new(0, r.y - 4 * s, 2 * r.x + r.w, metal_bottom - r.y + 4 * s);
        layout.items.push(Item::new(None, back, Kind::Panel).skinned(Skin::Metal));
        let view = match self.editor_track() {
            Some(t) => self.note_view(t),
            None => editors::NoteView::none("No note"),
        };
        let Some(name) = self.missing_instrument() else {
            return layout.items.extend(editors::note_editor(&view, r, scale));
        };
        // A default note: the one of another track is not shown.
        let view = editors::NoteView { title: format!("Note: {name}"), note: Some(Note::default()), ..view };
        layout.items.extend(editors::without_instrument(editors::note_editor(&view, r, scale), name, r, scale));
    }

    /// The kit editor in the main region: its controls, on the shared row.
    fn kit_editor_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale)) {
        let scale = size.2;
        let kit_layout = self.kit_layout(size);
        let area = kit_layout.controls_area();
        // The controls on the cards of the hardware look, as the synth
        // editor's (`view/kit.rs`); the texts keep their own colours.
        layout.items.extend(self.kit_items(&kit_layout, scale).into_iter().map(Item::on_card));
        if self.is_sound_map_open() {
            layout.items.extend(self.sound_map_items(kit_layout.map_area(), scale));
        } else if let Some(view) = self.kit_controls() {
            layout.items.extend(editors::kit_controls(&view, area, scale).into_iter().map(Item::on_card));
        }
    }

    /// The grid in the main region: the lane's list and the tracks' volume sliders.
    fn grid_items(&self, layout: &mut PanelLayout, pattern: &Pattern, body: &view::Body, scale: Scale) {
        let grid = self.grid_place().layout(body, scale, pattern, self.status.len());
        layout.items.push(Item::new(Some(Id::LaneList), grid.lane_list_rect(), self.lane_kind()).in_look());
        let spec = Spec::slider(0.0, 1.0, 0.01, 1.0).percent();
        for (t, track) in pattern.tracks.iter().enumerate().skip(grid.rows().start).take(grid.tracks()) {
            let (value, lfo) = self.shown_track_volume(t, track.volume, spec);
            let kind = Kind::Value { spec, value, label: None, text: String::new(), lfo };
            layout.items.push(Item::new(Some(Id::TrackVolume(t)), grid.volume_rect(t), kind));
        }
    }

    /// The list that picks the lane's setting (the grid's, the piano roll's).
    pub(super) fn lane_kind(&self) -> Kind {
        let (values, labels): (Vec<_>, Vec<_>) =
            editors::LANES.iter().enumerate().map(|(i, (_, label))| (i.to_string(), (*label).to_owned())).unzip();
        let selected = usize::from(self.editors.lane).min(labels.len().saturating_sub(1));
        Kind::Select { values, labels, selected }
    }

    /// The volume a slider or a fader of track `t` shows, and whether
    /// something else moves it: the song's volume lane while it plays moves
    /// the control, in the colour of a modulated value; the track's own `volume` stays what is saved.
    pub(super) fn shown_track_volume(&self, t: usize, volume: f64, spec: Spec) -> (f64, bool) {
        if let Some(gain) = self.automated_now(t, ordrumbox_core::AutomationTarget::Volume) {
            return (gain.clamp(spec.min, spec.max), true);
        }
        let moved = self.lfo_now(t, "volume");
        (moved.unwrap_or(volume).clamp(spec.min, spec.max), moved.is_some())
    }

    /// Width the track editor takes on the right of a `width`-wide window (0:
    /// none): each view shows or folds its own, and the window must be wide enough.
    pub fn track_editor_width(&self, width: i32, scale: Scale) -> i32 {
        if self.is_track_editor_shown() { track_editor_room(width, scale) } else { 0 }
    }

    /// The track editor is not folded in the view shown (JAM and the pedals have none).
    pub(super) fn is_track_editor_shown(&self) -> bool {
        self.is_pane_shown(EditorPane::Track)
    }

    /// The view shown has `pane` beside it, not folded.
    pub(super) fn is_pane_shown(&self, pane: EditorPane) -> bool {
        self.view_with_panes().is_some_and(|view| self.chrome.panes.is_shown(pane, view))
    }

    /// `pane` shown beside the view shown, if it has a place there.
    pub(super) fn show_pane(&mut self, pane: EditorPane) {
        if let Some(view) = self.view_with_panes() {
            self.chrome.panes.set_shown(pane, view, true);
        }
    }

    /// `pane` shown or folded beside the view shown.
    pub(super) fn toggle_pane(&mut self, pane: EditorPane) {
        if let Some(view) = self.view_with_panes() {
            self.chrome.panes.toggle(pane, view);
        }
        self.chrome.widgets.focus = None;
        self.chrome.widgets.close_dropdown();
    }

    /// The view whose editors are beside the main editor; none for the pedals.
    pub(super) fn view_with_panes(&self) -> Option<ViewButton> {
        match self.main_editor() {
            MainEditor::Kit => Some(ViewButton::Kit),
            MainEditor::Pedals => None,
            _ => Some(self.workspace.view_button()),
        }
    }

    /// The main editor shows the grid: its workspace, the kit editor closed.
    pub(super) fn is_grid_shown(&self) -> bool {
        self.main_editor() == MainEditor::Grid
    }

    /// A drop-down list or a number entry is open (it takes every key and click).
    pub fn popup_open(&self) -> bool {
        self.chrome.widgets.is_popup_open()
    }

    /// A drop-down list or an entry is open: they are placed in the window,
    /// whatever part of the UI it shows.
    pub(crate) fn is_list_or_entry_open(&self) -> bool {
        self.chrome.widgets.dropdown().is_some() || self.chrome.widgets.entry().is_some()
    }

    /// A number or text entry is open. It is the one place that keeps Space:
    /// a text entry types a space in it.
    pub fn entry_open(&self) -> bool {
        self.chrome.widgets.entry().is_some()
    }

    /// The track editor on its Generate tab.
    pub fn show_generation_tab(&mut self) {
        self.show_pane(EditorPane::Track);
        self.editors.tab = EditorTab::Generate;
    }
}

/// Label and unit of a control, for the number entry's title.
pub(super) fn control_name(id: Id) -> (&'static str, &'static str) {
    let prop = |list: &[editors::Prop], key: &str| list.iter().find(|p| p.key == key).map_or("", |p| p.label);
    match id {
        Id::KnobBar(key) => KNOB_BAR.iter().find(|(p, _)| p.key == key).map_or(("", ""), |(p, u)| (p.label, *u)),
        Id::Decay => ("Decay", ""),
        Id::Bpm => ("BPM", ""),
        Id::Master(key) => crate::output::find(key).map_or(("", ""), |p| (p.label, p.unit)),
        Id::Returns(key) => crate::output::find_return(key).map_or(("", ""), |p| (p.label, p.unit)),
        // `Session::control_title` names it, by the preset.
        Id::SynthField(_) => ("value", ""),
        Id::Breed(_) => ("strangeness", "%"),
        Id::Chord(_) => ("Octave", ""),
        Id::OrbitLoop(_) => control_name(Id::Loop("loopLength")),
        Id::FrontKnob(path) => editors::front_control(path).map_or(("", ""), |control| (control.label, control.unit)),
        Id::Fx(key) => (prop(&FX_KNOBS, key), ""),
        Id::Generation(key) => (generation_slider_label(key).unwrap_or_else(|| prop(&GENERATION_MANUAL, key)), ""),
        Id::Compose(key) => (prop(&GENERATION_COMPOSE, key), ""),
        Id::Loop(key) => (prop(&LOOP_PROPS, key), ""),
        Id::Lfo(i, param) => (param.label(), editors::lfo_unit(i, param)),
        Id::NoteKnob(key) => NOTE_KNOBS.iter().find(|(p, _)| p.key == key).map_or(("", ""), |(p, u)| (p.label, *u)),
        Id::NoteFader(key) | Id::NoteSpin(key) | Id::NoteSelect(key) => (note_row_label(key).unwrap_or(""), ""),
        Id::KitKnob(field) | Id::SampleKnob(field) => KIT_KNOBS
            .iter()
            .find(|(f, ..)| *f == field)
            .map(|(_, p, u, ..)| (p.label, *u))
            .or_else(|| editors::SHAPE_KNOBS.iter().find(|(f, ..)| *f == field).map(|(_, label, _)| (*label, "ms")))
            .unwrap_or(("", "")),
        Id::TrackSelect(key) => (editors::fx_label(key), ""),
        Id::Toggle(key) => (editors::switch_label(key).unwrap_or(""), ""),
        Id::TrackVolume(_) => ("Volume", ""),
        Id::MixerKnob(_, key) => crate::mixer::TrackKnob::of(key).map_or(("", ""), |knob| (knob.label, "")),
        _ => ("", ""),
    }
}

/// The label of the density's slider, or of the Groovy or Engine slider `key`.
fn generation_slider_label(key: &str) -> Option<&'static str> {
    let groovy = GENERATION_GROOVY.iter().filter_map(|row| match row {
        GenerationRow::Slider(p) => Some(p),
        GenerationRow::Toggle(..) => None,
    });
    let mut sliders = groovy.chain(&GENERATION_ENGINE).chain([&GENERATION_DENSITY]);
    sliders.find(|p| p.key == key).map(|p| p.label)
}

/// The label of the note editor's fader or spin `key`.
fn note_row_label(key: &str) -> Option<&'static str> {
    NOTE_GROUPS.iter().flat_map(|g| g.iter()).find(|r| r.key() == key).map(NoteRow::label)
}

/// What an edit of control `id` is called in the undo history: its label,
/// after its effect's for an effect setting (`Dly Mix`), else its key.
pub(super) fn history_label(id: Id) -> String {
    let key = match id {
        Id::Fx(key)
        | Id::TrackSelect(key)
        | Id::Generation(key)
        | Id::Compose(key)
        | Id::Loop(key)
        | Id::Toggle(key) => key,
        Id::NoteFader(key) | Id::NoteSpin(key) | Id::NoteKnob(key) | Id::NoteSelect(key) => key,
        _ => "",
    };
    let label = Some(control_name(id).0).filter(|l| !l.is_empty()).unwrap_or(key);
    match FX_DEFS.iter().find(|fx| fx.has_control(key)) {
        Some(fx) => format!("{} {label}", fx.label),
        None => label.to_owned(),
    }
}

#[cfg(test)]
#[path = "session_panel/tests.rs"]
mod tests;
