//! The session's side of the editors' widgets: what the track editor, the
//! note editor, the kit editor's controls and the grid's volume sliders show
//! (built at every frame from the library, the kits and the player), and
//! what a click, a drag, the wheel, a key or a typed number on them does.
//!
//! This file lays the widgets out; `session_panel_views.rs` builds what they
//! show, `session_panel_input.rs` takes the mouse and the keys, and
//! `session_panel_edit.rs` makes the edits.

use super::session_chrome::EditorPane;
use super::session_types::Workspace;
use crate::scale::Scale;
use ordrumbox_core::json::Value;

use super::Session;
use super::session_types::MainEditor;
use crate::control::Spec;
use crate::editors::{
    self, FX_DEFS, FX_KNOBS, GENERATION_COMPOSE, GENERATION_ENGINE, GENERATION_GROOVY, GENERATION_MANUAL,
    GenerationRow, KIT_KNOBS, KNOB_BAR, LOOP_PROPS, NOTE_GROUPS, NOTE_KNOBS, NoteRow,
};
use crate::frame;
use crate::panel::{EditorTab, Id};
use crate::panel::{Item, Kind, Rect, Skin};
use crate::view;
use ordrumbox_core::{FilterType, Pattern, Track};

/// The editors' widgets on screen.
#[derive(Debug, Default)]
pub struct PanelLayout {
    pub items: Vec<Item>,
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

    /// The widgets of a `width` × `height` window.
    pub(super) fn panel_layout(&self, width: i32, height: i32, scale: Scale) -> PanelLayout {
        let mut layout = PanelLayout::default();
        self.header_items(&mut layout, width, scale);
        self.live_bar_items(&mut layout, width, height, scale);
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
            MainEditor::Grid => {
                if let Some(pattern) = self.pattern() {
                    self.grid_items(&mut layout, pattern, &body, scale);
                }
            }
        }
        self.mark_taken_back(&mut layout.items, scale);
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
        let area = Rect::new(back.x + 10 * s, top, back.w - 20 * s, bottom - top);
        let items = match self.editor_track().and_then(|t| self.track_view(t)) {
            Some(view) => editors::track_editor(&view, &self.editors, area, scale).items,
            None => editors::empty_track_editor(area, scale),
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
        layout.items.extend(editors::note_editor(&view, r, scale));
    }

    /// The kit editor in the main region: its controls, on the shared row.
    fn kit_editor_items(&self, layout: &mut PanelLayout, size: (i32, i32, Scale)) {
        let scale = size.2;
        let kit_layout = self.kit_layout(size);
        let area = kit_layout.controls_area();
        // The controls on the cards of the hardware look, as the synth
        // editor's (`view/kit.rs`); the texts keep their own colours.
        layout.items.extend(self.kit_items(&kit_layout, scale).into_iter().map(Item::on_card));
        if let Some(view) = self.kit_controls() {
            layout.items.extend(editors::kit_controls(&view, area, scale).into_iter().map(Item::on_card));
        }
    }

    /// The grid in the main region: the lane's list and the tracks' volume sliders.
    fn grid_items(&self, layout: &mut PanelLayout, pattern: &Pattern, body: &view::Body, scale: Scale) {
        let grid = self.grid_place().layout(body, scale, pattern, self.status.len());
        layout.items.push(Item::new(Some(Id::LaneList), grid.lane_list_rect(), self.lane_kind()));
        let spec = Spec::slider(0.0, 1.0, 0.01, 1.0);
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
        (volume, false)
    }

    /// Width the track editor takes on the right of a `width`-wide window (0:
    /// none). It is shown for every main editor (grid, piano roll, song, synth,
    /// the kit editor) whenever it is toggled on and the window is wide enough.
    pub fn track_editor_width(&self, width: i32, scale: Scale) -> i32 {
        if self.is_track_editor_shown() { track_editor_room(width, scale) } else { 0 }
    }

    /// The track editor is not folded in the view shown (the song panel folds
    /// its own, closed at first).
    pub(super) fn is_track_editor_shown(&self) -> bool {
        self.chrome.panes.is_shown(self.track_editor_pane())
    }

    /// The track editor of the view shown: the song panel's, or the grid's.
    pub(super) fn track_editor_pane(&self) -> EditorPane {
        if self.song_view_open() { EditorPane::SongTrack } else { EditorPane::Track }
    }

    /// The main editor shows the grid: its workspace, the kit editor closed.
    pub(super) fn is_grid_shown(&self) -> bool {
        self.workspace == Workspace::Grid && !self.kit_editor.is_open()
    }

    /// A drop-down list or a number entry is open (it takes every key and click).
    pub fn popup_open(&self) -> bool {
        self.chrome.widgets.is_popup_open()
    }

    /// A number or text entry is open. It is the one place that keeps Space:
    /// a text entry types a space in it.
    pub fn entry_open(&self) -> bool {
        self.chrome.widgets.entry().is_some()
    }

    /// The track editor on its Generate tab.
    pub fn show_generation_tab(&mut self) {
        self.chrome.panes.show(self.track_editor_pane());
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
        Id::SynthField(_) => ("value", ""),
        Id::BassKnob(path) => editors::bass_control(path).map_or(("", ""), |control| (control.label, control.unit)),
        Id::Fx(key) => (prop(&FX_KNOBS, key), ""),
        Id::Generation(key) => (generation_slider_label(key).unwrap_or_else(|| prop(&GENERATION_MANUAL, key)), ""),
        Id::Compose(key) => (prop(&GENERATION_COMPOSE, key), ""),
        Id::Loop(key) => (prop(&LOOP_PROPS, key), ""),
        Id::Lfo(_, param) => (param.label(), ""),
        Id::NoteKnob(key) => NOTE_KNOBS.iter().find(|(p, _)| p.key == key).map_or(("", ""), |(p, u)| (p.label, *u)),
        Id::NoteFader(key) | Id::NoteSpin(key) | Id::NoteSelect(key) => (note_row_label(key).unwrap_or(""), ""),
        Id::KitKnob(field) | Id::SampleKnob(field) => KIT_KNOBS
            .iter()
            .find(|(f, ..)| *f == field)
            .map(|(_, p, u, _)| (p.label, *u))
            .or_else(|| editors::SHAPE_KNOBS.iter().find(|(f, ..)| *f == field).map(|(_, label, _)| (*label, "ms")))
            .unwrap_or(("", "")),
        Id::TrackSelect(key) => (editors::fx_label(key), ""),
        Id::Toggle(key) => (editors::switch_label(key).unwrap_or(""), ""),
        Id::TrackVolume(_) => ("Volume", ""),
        Id::MixerKnob(_, key) => crate::mixer::TrackKnob::of(key).map_or(("", ""), |knob| (knob.label, "")),
        _ => ("", ""),
    }
}

/// The label of the Groove or Engine slider `key`.
fn generation_slider_label(key: &str) -> Option<&'static str> {
    GENERATION_GROOVY.iter().chain(GENERATION_ENGINE.iter()).find_map(|r| match r {
        GenerationRow::Slider(p) if p.key == key => Some(p.label),
        _ => None,
    })
}

/// The label of the note editor's fader or spin `key`.
fn note_row_label(key: &str) -> Option<&'static str> {
    NOTE_GROUPS.iter().flat_map(|g| g.iter()).find(|r| r.key() == key).map(NoteRow::label)
}

/// The edits that set the filter of `track` to `filter_type`: from the bypass,
/// a cutoff at its 20 Hz default moves to [`editors::FILTER_ON_CUTOFF`].
pub(super) fn filter_on(track: &Track, filter_type: FilterType) -> Vec<(&'static str, Value)> {
    let mut updates = vec![("filterType", Value::String(filter_type.name().into()))];
    if track.filter_type == FilterType::Allpass && track.filter_cutoff <= Track::default().filter_cutoff {
        updates.push(("filterCutoff", Value::Number(editors::FILTER_ON_CUTOFF)));
    }
    updates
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
mod tests {
    use super::super::{OverlayKey, PlayMode};
    use super::*;
    use crate::canvas::Canvas;
    use crate::kits::KitSet;
    use crate::menu::Command;
    use crate::panel::{self, GenerationTab, ViewButton};
    use crate::track_state::TrackState;
    use crate::ui_input::Button;
    use ordrumbox_core::Macro;
    use ordrumbox_core::{Library, Styles};
    use ordrumbox_engine::SynthPresets;
    use ordrumbox_logic::generate;

    /// The styles the program ships.
    fn factory_styles() -> Styles {
        Styles::from_json(&ordrumbox_core::json::parse(&ordrumbox_test_support::asset_text("styles.json")).unwrap()).0
    }

    #[test]
    fn history_names_an_edit_by_its_label() {
        assert_eq!(history_label(Id::Fx("delayMix")), "Delay Mix");
        assert_eq!(history_label(Id::TrackSelect("delayBeats")), "Delay Beats");
        assert_eq!(history_label(Id::TrackSelect("autoVariant")), "Variant");
        assert_eq!(history_label(Id::Generation("autoPitchChance")), "Pitch");
        assert_eq!(history_label(Id::Generation("hitVariation")), "Hit Variation");
        assert_eq!(history_label(Id::Compose("composeSyncopation")), "Syncopation");
        assert_eq!(history_label(Id::Loop("loopLength")), "Loop Length");
        assert_eq!(history_label(Id::Toggle("pitchScaleLock")), "Scale Lock");
        assert_eq!(history_label(Id::NoteSpin("euclideanPulses")), "Pulses");
        assert_eq!(history_label(Id::NoteSelect("arpDirection")), "Direction");
        assert_eq!(history_label(Id::NoteKnob("velocity")), "Velocity");
    }

    use crate::test_support::{SIZE, click};

    #[test]
    fn the_mouse_over_a_tab_or_a_knob_shows_what_it_is() {
        let mut s = session();
        let (width, height, scale) = SIZE;
        let center = |s: &Session, id: Id| {
            let item = panel::find(&s.panel_layout(width, height, scale).items, id).cloned().expect("shown");
            item.rect.center()
        };
        let (x, y) = center(&s, Id::Tab(EditorTab::Loop));
        assert!(s.control_hover(SIZE, x, y));
        assert_eq!(s.chrome.control_hover.map(|(id, _)| id), Some(Id::Tab(EditorTab::Loop)));
        assert!(!s.control_hover(SIZE, x, y), "unchanged");
        let (x, y) = center(&s, Id::KnobBar("transpose"));
        assert!(s.control_hover(SIZE, x, y));
        let mut pixels = vec![0; (width * height) as usize];
        s.draw(&mut Canvas::new(&mut pixels, width as usize, height as usize), scale);
        // Off every control: no tooltip.
        assert!(s.control_hover(SIZE, 1, height - 1));
        assert_eq!(s.chrome.control_hover, None);
    }

    #[test]
    fn no_control_is_on_the_info_line() {
        let s = session();
        let (width, height, scale) = SIZE;
        let layout = s.panel_layout(width, height, scale);
        let y = crate::frame::info_line(height, scale);
        for y in y..y + 10 * scale {
            assert!(crate::frame::on_info_line(y, height, scale));
            for x in 0..width {
                assert!(crate::panel::item_at(&layout.items, x, y).is_none(), "a control at {x}, {y}");
            }
        }
    }

    fn session() -> Session {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","bpm":100,"beatCount":4,"tracks":[{"name":"KICK","notes":[{}]},{"name":"SNARE"}]}]}"#,
        )
        .unwrap();
        let mut session = Session::new(library, KitSet::empty(), Vec::new());
        session.set_size(SIZE);
        session
    }

    #[test]
    fn h_j_k_change_every_track_in_one_undo_step() {
        let mut s = session();
        // No synth patches, no samples: nothing changes.
        s.run(Command::ConvertToSynth);
        assert_eq!(s.message, "No synth patches loaded");
        s.run(Command::RandomSamples);
        assert_eq!(s.message, "No samples loaded");
        assert!(s.editor.history().next_undo().is_none());

        let presets = ordrumbox_core::json::parse(r#"{"BASS0":{},"KICK_SYNTH":{},"SNARE_SYNTH":{}}"#).unwrap();
        s.set_asset_synths(SynthPresets::from_json(&presets).unwrap());
        s.run(Command::ConvertToSynth);
        let tracks = &s.pattern().unwrap().tracks;
        assert!(tracks.iter().all(|t| t.use_synth && !t.auto_assign));
        let keys: Vec<_> = tracks.iter().map(|t| t.synth_preset.as_deref()).collect();
        assert_eq!(keys, [Some("KICK_SYNTH"), Some("SNARE_SYNTH")]);
        assert_eq!(s.message, "All tracks converted to generated sounds");
        assert_eq!(s.editor.history().next_undo(), Some("Convert tracks to generated sounds"));
        s.run(Command::ConvertToSynth);
        assert_eq!(s.message, "Every track already plays its synth patch", "nothing to convert again");

        s.run(Command::AutoAssignAll);
        let tracks = &s.pattern().unwrap().tracks;
        assert!(tracks.iter().all(|t| !t.use_synth && t.auto_assign));
        // One undo brings both tracks back to their synth.
        s.run(Command::Undo);
        assert!(s.pattern().unwrap().tracks.iter().all(|t| t.use_synth));
    }

    #[test]
    fn a_synth_track_shows_none_as_its_sample() {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"b"},{"name":"KICK"}]}]}"#,
        )
        .unwrap();
        let s = Session::new(library, KitSet::empty(), Vec::new());
        let shown = |t| s.track_view(t).map(|v| v.samples.labels[v.samples.selected].clone());
        assert_eq!(shown(0).as_deref(), Some("none"));
        assert_eq!(shown(1).as_deref(), Some("— no samples —"));
    }

    #[test]
    fn every_track_editor_tab_fits_the_smallest_window() {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[{"name":"KICK","notes":[{}]},{"name":"SNARE","autoMode":true}]}]}"#,
        )
        .unwrap();
        let mut s = Session::new(library, KitSet::empty(), Vec::new());
        s.status = vec!["a status line".into()];
        let mut tallest = 0;
        for scale in (Scale::ONE.quarters()..=Scale::MAX.quarters()).map(Scale::from_quarters) {
            let (width, height) = view::min_window_size(scale, view::Shown::all());
            let body = view::Body::new(width, height, scale, s.track_editor_width(width, scale), 1, true);
            for (track, tab, sub, advanced) in (0..2).flat_map(|t| {
                EditorTab::ALL.into_iter().flat_map(move |tab| {
                    GenerationTab::ALL.into_iter().flat_map(move |sub| [false, true].map(|a| (t, tab, sub, a)))
                })
            }) {
                s.editors.tab = tab;
                s.editors.generation_tab = sub;
                s.editors.generation_advanced = advanced;
                s.selection.cursor = Some(ordrumbox_logic::block::StepAt { track, beat: 0, step: 0 });
                let mut layout = s.panel_layout(width, height, scale);
                // The live bar under the panels is not theirs.
                layout.items.retain(|i| i.rect.y < body.panels_bottom);
                let bottom = (layout.items.iter())
                    .filter(|i| i.rect.x >= width - layout.right)
                    .filter(|i| !matches!(i.kind, Kind::Panel | Kind::Card))
                    .map(|i| i.rect.bottom())
                    .max()
                    .unwrap();
                assert!(bottom <= body.main_bottom, "scale {scale} tab {tab:?}/{sub:?}: {bottom}");
                if scale == Scale::ONE {
                    tallest = tallest.max(bottom - frame::body_top(scale));
                }
                // The note editor, under the grid: inside its strip.
                let strip = body.note;
                for item in layout.items.iter().filter(|i| i.rect.x < width - layout.right && i.rect.y >= strip.y) {
                    if matches!(item.kind, Kind::Panel | Kind::Card) {
                        continue;
                    }
                    let r = item.rect;
                    assert!(r.bottom() <= body.main_bottom, "scale {scale}: {r:?}");
                    assert!(r.right() <= strip.right(), "scale {scale}: {r:?}");
                }
            }
            let c = view::header_controls(scale);
            let right = |r: panel::Rect| r.right();
            assert!(right(c.track_editor) <= width && right(c.note_editor) <= width, "scale {scale}");
        }
        // The constant is the tallest tab, not more: the window is no taller than it needs.
        assert_eq!(tallest, view::TRACK_EDITOR_HEIGHT);
    }

    #[test]
    fn the_mode_switch_goes_between_the_pattern_and_the_song() {
        let mut s = session();
        let c = view::header_controls(Scale::ONE);
        let lit = |s: &Session| {
            let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
            [PlayMode::Pattern, PlayMode::Song].map(|mode| {
                match panel::find(&items, Id::Mode(mode)).map(|item| &item.kind) {
                    Some(Kind::Nav { active, .. }) => *active,
                    other => panic!("mode {mode:?}: {other:?}"),
                }
            })
        };
        assert_eq!(lit(&s), [true, false]);
        click(&mut s, c.mode[1].x + 2, c.mode[1].y + 2);
        s.mouse_up();
        assert!(s.song_view_open());
        assert_eq!(lit(&s), [false, true]);
        // Again: nothing changes. The pattern's button brings the grid back.
        click(&mut s, c.mode[1].x + 2, c.mode[1].y + 2);
        s.mouse_up();
        assert!(s.song_view_open());
        click(&mut s, c.mode[0].x + 2, c.mode[0].y + 2);
        s.mouse_up();
        assert!(!s.song_view_open());
        assert_eq!(lit(&s), [true, false]);
        // The views, the song panel included, leave the mode as it is.
        s.run(crate::menu::Command::SongView);
        assert!(s.song_view_open());
        assert_eq!(lit(&s), [true, false]);
        for view in [ViewButton::Grid, ViewButton::PianoRoll, ViewButton::Synth, ViewButton::Mixer, ViewButton::Song] {
            s.show_view(view);
            assert_eq!(lit(&s), [true, false], "view {view:?}");
        }
    }

    #[test]
    fn the_song_view_button_shows_the_panel_without_choosing_the_mode() {
        let mut s = session();
        let c = view::header_controls(Scale::ONE);
        let (_, song) =
            ViewButton::ALL.into_iter().zip(c.views).find(|(button, _)| *button == ViewButton::Song).unwrap();
        let lit = |s: &Session| {
            let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
            match panel::find(&items, Id::View(ViewButton::Song)).map(|item| &item.kind) {
                Some(Kind::Nav { active, .. }) => *active,
                other => panic!("song view: {other:?}"),
            }
        };
        assert!(!lit(&s));
        click(&mut s, song.x + 2, song.y + 2);
        s.mouse_up();
        assert!(s.song_view_open());
        assert!(!s.is_song_mode(), "the view button does not choose the mode");
        assert!(lit(&s));
    }

    #[test]
    fn the_track_and_note_buttons_fold_their_panels_from_every_view() {
        use crate::menu::Command;
        let mut s = session();
        let c = view::header_controls(Scale::ONE);
        let lit = |s: &Session| {
            let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
            [(Command::TrackEditor, c.track_editor), (Command::NoteEditor, c.note_editor)].map(|(command, rect)| {
                match panel::find(&items, Id::Command(command)) {
                    Some(item) if item.rect == rect => matches!(item.kind, Kind::Nav { active: true, .. }),
                    other => panic!("{command:?}: {other:?}"),
                }
            })
        };
        for view in [ViewButton::Grid, ViewButton::PianoRoll, ViewButton::Song] {
            s.show_view(view);
            let shown = [s.is_track_editor_shown(), s.chrome.panes.is_shown(EditorPane::Note)];
            assert_eq!(lit(&s), shown, "view {view:?}");
            for (i, rect) in [c.track_editor, c.note_editor].into_iter().enumerate() {
                click(&mut s, rect.x + 2, rect.y + 2);
                s.mouse_up();
                let mut toggled = shown;
                toggled[i] = !toggled[i];
                assert_eq!(
                    [s.is_track_editor_shown(), s.chrome.panes.is_shown(EditorPane::Note)],
                    toggled,
                    "view {view:?}"
                );
                assert_eq!(lit(&s), toggled, "view {view:?}: lit as shown, in place");
                click(&mut s, rect.x + 2, rect.y + 2);
                s.mouse_up();
                assert_eq!(lit(&s), shown, "view {view:?}: back");
            }
            assert!(!s.is_song_mode(), "view {view:?}: the panels leave the mode as it is");
        }
        // Folded away, the view buttons stay where they were.
        let views = |s: &Session| {
            let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
            ViewButton::ALL.map(|button| panel::find(&items, Id::View(button)).map(|item| item.rect))
        };
        s.show_view(ViewButton::Grid);
        let before = views(&s);
        s.run(Command::SimpleView);
        assert_eq!(lit(&s), [false, false]);
        assert_eq!(views(&s), before);
    }

    #[test]
    fn the_tempo_knob_is_the_songs_in_song_mode_else_the_sessions() {
        let mut s = session();
        let (x, y) = view::header_controls(Scale::ONE).bpm.center();
        s.show_mode(PlayMode::Song);
        s.run(crate::menu::Command::NewSong);
        *s.chrome.widgets.entry_mut().unwrap().text_mut().unwrap() = "verse".into();
        s.panel_key(SIZE, PanelKey::Enter, false, false);
        assert!(s.song_view_open());
        let song_bpm = s.song().unwrap().bpm;
        assert!(s.wheel(SIZE, x, y, 2, false, false));
        assert_eq!((s.song().unwrap().bpm, s.editor.library().bpm), (song_bpm + 2.0, 100.0));
        // The grid in song mode: still the song's.
        s.run(crate::menu::Command::SongView);
        assert!(!s.song_view_open());
        assert!(s.wheel(SIZE, x, y, 1, false, false));
        assert_eq!((s.song().unwrap().bpm, s.editor.library().bpm), (song_bpm + 3.0, 100.0));
        // The pattern mode takes the song's tempo on, and turns its own.
        s.show_mode(PlayMode::Pattern);
        assert_eq!(s.editor.library().bpm, song_bpm + 3.0);
        assert!(s.wheel(SIZE, x, y, 3, false, false));
        assert_eq!((s.song().unwrap().bpm, s.editor.library().bpm), (song_bpm + 3.0, song_bpm + 6.0));
    }

    #[test]
    fn header_controls_set_tempo_length_and_generation() {
        let mut s = session();
        let c = view::header_controls(Scale::ONE);
        // The tempo knob: the wheel steps it, a typed number sets it (its
        // right-click menu's "Type a value...").
        let (x, y) = c.bpm.center();
        assert!(s.wheel(SIZE, x, y, 3, false, false));
        assert_eq!(s.editor.library().bpm, 103.0);
        s.mouse_down(SIZE, x, y, Button::Right, false);
        s.pick(0);
        *s.chrome.widgets.entry_mut().unwrap().text_mut().unwrap() = "140".into();
        s.panel_key(SIZE, PanelKey::Enter, false, false);
        assert_eq!(s.editor.library().bpm, 140.0);
        // The beats list: 8.
        let (x, y) = c.beats.center();
        click(&mut s, x, y);
        for _ in 0..4 {
            s.panel_key(SIZE, PanelKey::Down, false, false);
        }
        s.panel_key(SIZE, PanelKey::Enter, false, false);
        assert_eq!(s.pattern().unwrap().beat_count, 8);
        // EVOLVE's LED: every track in auto mode, the LED lit.
        let (x, y) = view::live_bar(SIZE.0, SIZE.1, Scale::ONE).evolve.center();
        click(&mut s, x, y);
        assert!(s.pattern().unwrap().tracks.iter().all(|t| t.auto_mode));
        let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
        assert_eq!(panel::find(&layout.items, Id::AutoAll).unwrap().kind, Kind::Led { on: true });
    }

    #[test]
    fn the_header_cards_run_the_pattern_commands_and_set_its_key_and_scale() {
        let mut s = session();
        let c = view::header_controls(Scale::ONE);
        // NEW, then DUP: two patterns more, the copy shown.
        let [.., new, dup, _] = c.pattern_buttons;
        click(&mut s, new.center().0, new.center().1);
        s.mouse_up();
        click(&mut s, dup.center().0, dup.center().1);
        s.mouse_up();
        assert_eq!((s.editor.library().patterns.len(), s.pattern_index), (3, 2));
        // ◄ and ►: the pattern before, the one after, one click each.
        let [previous, next, ..] = c.pattern_buttons;
        click(&mut s, previous.center().0, previous.center().1);
        s.mouse_up();
        assert_eq!(s.pattern_index, 1);
        click(&mut s, next.center().0, next.center().1);
        s.mouse_up();
        assert_eq!(s.pattern_index, 2);
        s.step_pattern(-2);
        // QUANT opens the quantize card over the whole pattern.
        let g = view::live_bar(SIZE.0, SIZE.1, Scale::ONE).generate;
        let quantize = g.edit_buttons[0];
        click(&mut s, quantize.center().0, quantize.center().1);
        s.mouse_up();
        assert!(matches!(s.chrome.overlay, Some(super::super::session_overlay::Overlay::NoteTool(_))));
        s.chrome.overlay = None;
        // The key spin's ▲ and the scale chosen: written to the pattern, one
        // undo step each, no note changed.
        let lines = s.pattern().unwrap().tracks.clone();
        s.wheel(SIZE, g.key.center().0, g.key.center().1, 1, false, false);
        assert_eq!(generate::pattern_key(s.pattern().unwrap()), 1.0);
        assert_eq!(s.editor.history().next_undo(), Some("Set key → +1"));
        s.select(Id::PatternScale, "dorian");
        assert_eq!(generate::pattern_scale(s.pattern().unwrap()).as_deref(), Some("dorian"));
        assert_eq!(s.pattern().unwrap().tracks, lines);
        // DRUMS: new drum lines, once: no track goes into auto mode.
        let drums = g.parts[0];
        click(&mut s, drums.center().0, drums.center().1);
        s.mouse_up();
        assert_eq!(s.editor.history().next_undo(), Some("Generate drums"));
        assert!(s.pattern().unwrap().tracks.iter().all(|t| !t.auto_mode));
    }

    #[test]
    fn the_perform_led_shows_and_turns_perform_on_and_off() {
        let mut s = session();
        let bar = view::live_bar(SIZE.0, SIZE.1, Scale::ONE);
        let led = |s: &Session| {
            panel::find(&s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items, Id::Command(Command::PerformAuto))
                .map(|i| i.kind.clone())
        };
        assert_eq!(led(&s), Some(Kind::Led { on: false }));
        let perform = bar.perform;
        assert!(perform.right() < bar.title_x, "left of LIVE");
        click(&mut s, perform.center().0, perform.center().1);
        s.mouse_up();
        assert!(s.perform_auto());
        assert_eq!(led(&s), Some(Kind::Led { on: true }));
        s.run(Command::Undo);
        assert_eq!(led(&s), Some(Kind::Led { on: false }), "one undo step");
    }

    #[test]
    fn auto_and_lock_exclude_each_other_on_a_track() {
        let mut s = session();
        s.toggle_track_state(Some(0), TrackState::Auto);
        assert_eq!(TrackState::of(s.track(0).unwrap()), TrackState::Auto);
        // Locking takes the track out of auto mode, one undo step.
        s.toggle_track_state(Some(0), TrackState::Locked);
        let kick = s.track(0).unwrap();
        assert!(kick.compose_lock && !kick.auto_mode);
        assert_eq!(s.editor.history().next_undo(), Some("Lock on KICK"));
        // Again: back to manual.
        s.toggle_track_state(Some(0), TrackState::Locked);
        assert_eq!(TrackState::of(s.track(0).unwrap()), TrackState::Manual);
        s.run(Command::Undo);
        assert_eq!(TrackState::of(s.track(0).unwrap()), TrackState::Locked);
    }

    #[test]
    fn an_empty_style_in_the_file_regenerates_in_the_header_s_style() {
        let (library, _) =
            Library::parse(r#"{"patterns":[{"name":"p","autoGenre":"","tracks":[{"name":"KICK"},{"name":"SNARE"}]}]}"#)
                .unwrap();
        let mut s = Session::new(library, KitSet::empty(), Vec::new());
        s.generators.styles = factory_styles();
        s.generators.style = Some("reggae".to_owned());
        s.regenerate_pattern();
        assert_eq!(s.message, "generated in reggae", "not a style drawn at random");
    }

    #[test]
    fn a_pattern_in_the_chosen_style_and_its_drum_track_composed_from_the_gen_tab() {
        let mut s = session();
        s.generators.styles = factory_styles();
        s.update();
        // The header's style list keeps reggae, no note changed; ♫ makes the pattern in it.
        let before = s.pattern().unwrap().tracks.clone();
        s.select(Id::StyleList, "reggae");
        assert_eq!(s.pattern().unwrap().tracks, before);
        assert_eq!(s.editor.history().next_undo(), Some("Set style → reggae"));
        let (x, y) =
            panel::find(&s.panel_layout(SIZE.0, SIZE.1, Scale::ONE).items, Id::GeneratePattern).unwrap().rect.center();
        click(&mut s, x, y);
        assert_eq!(s.message, "generated in reggae");
        let pattern = s.pattern().unwrap();
        assert_eq!(pattern.extra.get(generate::STYLE_KEY).and_then(|g| g.as_str()), Some("reggae"));
        assert_eq!(pattern.tracks[0].name, "KICK");
        assert_eq!(pattern.tracks[0].notes.iter().map(|n| (n.beat, n.step)).collect::<Vec<_>>(), [(2, 0)]);
        assert!(pattern.tracks.iter().all(|t| t.name != "TOM"));

        // The Generate tab of the KICK: the style's hits, then the track's own.
        s.editors.tab = EditorTab::Generate;
        let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
        let hits = panel::find(&layout.items, Id::Compose("composeHitsPerMeasure")).unwrap();
        assert!(matches!(&hits.kind, Kind::Value { value, text, .. } if *value == 1.0 && text == "1*"));
        s.set_value(Id::Compose("composeHitsPerMeasure"), 3.0);
        assert_eq!(s.track(0).unwrap().compose_hits_per_measure, Some(3.0));
        assert_eq!(s.editor.history().next_undo(), Some("Measure Hits on KICK"));
        // ♫: a new line with three kicks, the third beat among them.
        let regenerate = panel::find(&s.panel_layout(SIZE.0, SIZE.1, Scale::ONE).items, Id::Regenerate).unwrap().rect;
        let (x, y) = regenerate.center();
        click(&mut s, x, y);
        let kick = s.track(0).unwrap();
        assert_eq!(kick.notes.len(), 3);
        assert!(kick.notes.iter().any(|n| (n.beat, n.step) == (2, 0)));
        assert!(kick.notes.iter().all(|n| (n.beat, n.step) != (0, 0)), "one drop: never the downbeat");
        // A double-click gives the setting back to the style.
        s.reset_value(Id::Compose("composeHitsPerMeasure"), None);
        assert_eq!(s.track(0).unwrap().compose_hits_per_measure, None);

        // The ENERGY knob changes no note: the next generation follows it,
        // the one-drop's single kick then played twice.
        let lines = s.pattern().unwrap().tracks.clone();
        s.set_value(Id::Macro(Macro::Energy), 60.0);
        s.set_value(Id::Macro(Macro::Energy), 100.0);
        assert_eq!(s.editor.history().next_undo(), Some("Set energy → 100"));
        assert_eq!(s.pattern().unwrap().tracks, lines);
        let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
        let hits = panel::find(&layout.items, Id::Compose("composeHitsPerMeasure")).unwrap();
        assert!(matches!(&hits.kind, Kind::Value { text, .. } if text == "1\u{2192}2*"), "{:?}", hits.kind);

        // A locked KICK stays through ♫; the other tracks get new lines.
        // Without a focused track, Lock has nothing to lock.
        s.run(Command::LockTrack);
        assert!(!s.track(0).unwrap().compose_lock);
        s.selection.put_cursor(ordrumbox_logic::block::StepAt::FIRST);
        s.run(Command::LockTrack);
        assert!(s.track(0).unwrap().compose_lock);
        let kick = s.track(0).unwrap().clone();
        let (x, y) =
            panel::find(&s.panel_layout(SIZE.0, SIZE.1, Scale::ONE).items, Id::GeneratePattern).unwrap().rect.center();
        click(&mut s, x, y);
        assert_eq!(s.pattern().unwrap().tracks.iter().find(|t| t.name == "KICK"), Some(&kick));
        assert_eq!(s.editor.history().next_undo(), Some("Generate \"p\""));
    }

    #[test]
    fn the_grid_names_what_each_track_plays() {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"tracks":[{"name":"KICK"},{"name":"BASS","useSynth":true,"synthPreset":"BASS5"},
                {"name":"X","autoAssign":false,"samplePath":"real/x.wav"}]}]}"#,
        )
        .unwrap();
        let s = Session::new(library, KitSet::empty(), Vec::new());
        // No samples loaded: nothing for the kick, the preset, the sample set by hand.
        let labels: Vec<String> = (0..3).map(|t| s.track_sound_label(t)).collect();
        assert_eq!(labels, ["no sound", "synth BASS5", "real/x.wav"]);
        let lines: Vec<(String, String)> = (0..3).map(|t| s.track_sound_lines(t)).map(|l| (l.source, l.name)).collect();
        let owned = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(lines, [owned("", "no sound"), owned("synth", "BASS5"), owned("real", "x")]);
    }

    #[test]
    fn the_pattern_menu_renames_and_describes() {
        let mut s = session();
        s.run(Command::RenamePattern);
        *s.chrome.widgets.entry_mut().unwrap().text_mut().unwrap() = " Verse ".into();
        s.panel_key(SIZE, PanelKey::Enter, false, false);
        assert_eq!(s.pattern().unwrap().name.as_deref(), Some("Verse"));
        s.run(Command::PatternDescription);
        assert_eq!(s.chrome.widgets.entry().map(|e| e.text()), Some(""));
        s.panel_text('x');
        s.panel_key(SIZE, PanelKey::Space, false, false);
        s.panel_text('y');
        s.panel_key(SIZE, PanelKey::Enter, false, false);
        assert_eq!(s.pattern().unwrap().description, "x y");
        s.undo();
        assert_eq!(s.pattern().unwrap().description, "");
    }

    #[test]
    fn the_track_editor_stays_with_every_main_editor() {
        let mut s = session();
        // The grid: its volume sliders and the track editor together; the
        // master now sits in the header, in every view.
        let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
        assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::TrackVolume(_)))));
        assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::Master("volume")))));
        assert!(layout.right > 0);
        // The song panel folds its own, closed until asked for.
        s.toggle_song_view();
        let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
        assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::SongButton(crate::song_button::SongButton::New)))));
        assert_eq!(layout.right, 0);
        s.toggle_track_editor();
        assert!(s.panel_layout(SIZE.0, SIZE.1, SIZE.2).right > 0);
        // The mixer too.
        s.toggle_song_view();
        s.toggle_mixer();
        let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
        assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::Master(_)))));
        assert!(layout.right > 0);
        // The kit editor opens over the main editor, the header's master stays.
        s.toggle_kit_editor();
        let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
        assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::Master("volume")))));
        assert!(layout.right > 0);
    }

    #[test]
    fn factory_reset_opens_a_confirmation_overlay() {
        let mut s = session();
        assert!(!s.overlay_open());
        s.run(Command::FactoryReset);
        assert!(s.overlay_open());
        // Esc cancels without touching anything.
        s.overlay_key(OverlayKey::Escape);
        assert!(!s.overlay_open());
    }
}
