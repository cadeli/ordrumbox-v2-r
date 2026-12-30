//! The session's side of the synth editor: it opens on the track
//! editor's track's preset (else the first one, and a line above the cards
//! says what the track plays, with a button to put it on the preset shown)
//! and every change goes to
//! that preset at once — the player rebuilds what plays with it. The
//! presets the assets do not hold as they are belong to the library
//! (`Library::synths`): each change is an undo step, and they are saved with
//! it (`library.json`, the host's project). Revert puts back the preset as it
//! was when it was opened.

use crate::scale::Scale;
use crate::theme;
use std::time::Instant;

use ordrumbox_core::SoundChoice;
use ordrumbox_core::json::{Object, Value};
use ordrumbox_engine::synth_model as model;

use super::session_breed::Breed;
use super::session_files::NO_SYNTHS;
use super::session_synth_matrix::MatrixScroll;
use super::session_types::{MainEditor, Workspace};
use super::{Session, session_panel};
use crate::canvas::{Canvas, chars_width, fit};
use crate::control::Style;
use crate::file_request::{Export, Purpose};
use crate::frame;
use crate::panel::{Id, Item, Kind, Skin, SynthButton, hardware};
use crate::rect::Rect;
use crate::synth_bar::push_bar;
use crate::synth_fields;
use crate::synth_view::{self, Built, SynthLayout};
use crate::view::LABEL_CHARS;
use ordrumbox_engine::synth_preset::tags::{self, Facet};

/// The preset being edited.
#[derive(Debug, Clone)]
pub(super) struct SynthEdit {
    key: String,
    /// As it was when opened (Revert).
    original: Object,
    draft: Object,
}

/// The synth editor: the preset edited, when the session
/// started (the LFO clock), where the matrix list is scrolled to, and the
/// cards the user folded (by their key, `synth_fold.rs`), whatever the preset.
#[derive(Debug)]
pub(super) struct SynthEditor {
    edit: Option<SynthEdit>,
    started: Instant,
    pub(super) matrix: MatrixScroll,
    pub(super) folded: Vec<String>,
    /// The family shown in the place of the cards (`session_breed.rs`).
    pub(super) breed: Option<Breed>,
}

impl SynthEditor {
    pub(super) fn new() -> Self {
        Self { edit: None, started: Instant::now(), matrix: MatrixScroll::default(), folded: Vec::new(), breed: None }
    }

    /// Whether the card of `key` is folded.
    pub(super) fn is_folded(&self, key: &str) -> bool {
        self.folded.iter().any(|k| k == key)
    }

    /// The card of `key` folded if it was not, unfolded if it was.
    pub(super) fn toggle_fold(&mut self, key: &str) {
        match self.folded.iter().position(|k| k == key) {
            Some(at) => {
                self.folded.remove(at);
            }
            None => self.folded.push(key.to_owned()),
        }
    }

    /// Preset `key` is the one edited.
    pub(super) fn edits(&self, key: &str) -> bool {
        self.edit.as_ref().is_some_and(|edit| edit.key == key)
    }

    /// No preset edited any more.
    pub(super) fn close(&mut self) {
        self.edit = None;
    }

    /// The key and the draft of the preset edited.
    pub(super) fn draft(&self) -> Option<(&str, &Object)> {
        self.edit.as_ref().map(|edit| (edit.key.as_str(), &edit.draft))
    }

    /// The preset edited is now as `draft`.
    pub(super) fn set_draft(&mut self, draft: Object) {
        if let Some(edit) = &mut self.edit {
            edit.draft = draft;
        }
    }

    /// The key of the preset edited.
    pub(super) fn key(&self) -> Option<&str> {
        self.edit.as_ref().map(|edit| edit.key.as_str())
    }

    /// The tag of `facet` of the preset edited.
    pub(super) fn tag(&self, facet: Facet) -> Option<&str> {
        facet.in_object(&self.edit.as_ref()?.draft)
    }

    /// The draft's tag of `facet` set to `tag` (`None`: removed, also from
    /// what `factory` gives it); whether it changed.
    pub(super) fn set_tag(&mut self, facet: Facet, tag: Option<&str>, factory: Option<&Value>) -> bool {
        let Some(edit) = &mut self.edit else { return false };
        if facet.in_object(&edit.draft) == tag {
            return false;
        }
        tags::set_tag(&mut edit.draft, facet, tag, factory);
        true
    }
}

/// The label of the button that puts the track on the preset shown, before the track's name.
const USE_ON: &str = "USE ON ";

impl Session {
    /// The synth editor is shown (the kit editor opens over it).
    pub fn synth_open(&self) -> bool {
        self.main_editor() == MainEditor::Synth
    }

    /// F6, View > Synth: the synth editor in the place of the grid (on the
    /// track's preset, else the first), or back.
    pub fn toggle_synth(&mut self) {
        if self.workspace == Workspace::Synth {
            self.synth_editor.edit = None;
            self.synth_editor.breed = None;
            return self.set_workspace(Workspace::Grid);
        }
        self.set_workspace(Workspace::Synth);
        let track_key = self.editor_track().and_then(|t| self.track(t)).and_then(|t| t.synth_preset.clone());
        let key =
            track_key.filter(|k| self.synths.presets.get(k).is_some()).or_else(|| self.synth_keys().into_iter().next());
        match key {
            Some(key) => {
                self.load_synth(&key);
                if let Some((name, Some(plays))) = self.track_plays() {
                    self.message = format!("{name} {plays}: \"{key}\" shown, {USE_ON}{name} to play it");
                }
            }
            None => self.message = NO_SYNTHS.into(),
        }
    }

    /// The track editor's track's name, and what it plays when it is not
    /// the preset shown (`None`: it plays it).
    fn track_plays(&self) -> Option<(String, Option<String>)> {
        let track = self.track(self.editor_track()?)?;
        let key = self.synth_editor.edit.as_ref().map(|e| e.key.as_str());
        let plays = match SoundChoice::of(track) {
            SoundChoice::Synth(Some(preset)) if Some(preset.as_str()) == key => None,
            SoundChoice::Synth(Some(preset)) => Some(format!("plays synth \"{preset}\"")),
            _ => Some("plays a sample".to_owned()),
        };
        Some((track.name.clone(), plays))
    }

    /// The line under the preset bar: what the track plays, after a button
    /// that puts it on the preset shown. The button keeps its place, greyed
    /// out, when the track plays it, so the text never moves under the mouse.
    fn track_line(&self, layout: &SynthLayout, scale: Scale, items: &mut Vec<Item>) {
        let Some((name, plays)) = self.track_plays() else { return };
        let line = layout.track_line;
        let label = format!("{USE_ON}{}", fit(&name, chars_width(LABEL_CHARS, scale), scale));
        let width = chars_width(USE_ON.len() + LABEL_CHARS, scale) + 12 * scale;
        let rect = Rect::new(line.x, line.y, width, line.h);
        let (button, text) = match plays {
            None => {
                let kind = Kind::Disabled { label, style: Style::Stepper };
                (Item::new(None, rect, kind), format!("{name} plays this preset"))
            }
            Some(plays) => {
                let kind = Kind::Button { label, on: false };
                (Item::new(Some(Id::SynthButton(SynthButton::Use)), rect, kind), format!("{name} {plays}"))
            }
        };
        items.push(button.skinned(Skin::Metal));
        let x = rect.right() + 8 * scale;
        items.push(Item::text(x, line.y + 3 * scale, text, theme::muted(), scale).skinned(Skin::Metal));
    }

    /// The presets' keys, sorted.
    pub(super) fn synth_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.synths.presets.keys().into_iter().map(str::to_owned).collect();
        keys.sort_by(|a, b| crate::editors::name_cmp(a, b));
        keys
    }

    /// Hear the preset edited, as the draft is now, `semitones` above C3; its
    /// child under the mouse instead, when it is on one.
    pub(super) fn synth_audition(&mut self, semitones: f64) {
        let Some(edit) = &self.synth_editor.edit else { return };
        let preset = Value::Object(self.hovered_child().unwrap_or_else(|| edit.draft.clone()));
        if let Some(controller) = self.playback.controller_mut() {
            controller.audition_synth(&preset, semitones);
        }
    }

    /// Edit preset `key`; one that is not an object is not opened, and said.
    pub(super) fn load_synth(&mut self, key: &str) {
        let Some(preset) = self.synths.presets.get(key) else { return };
        let Some(original) = preset.as_object().cloned() else {
            self.message = format!("synth preset \"{key}\" is not an object: not opened");
            return;
        };
        let mut draft = original.clone();
        model::hydrate(&mut draft);
        self.synth_editor.edit = Some(SynthEdit { key: key.to_owned(), original, draft });
    }

    /// The draft into its preset (`commit`): a knob turned is one undo step.
    pub(super) fn commit_synth(&mut self) {
        let Some(edit) = &self.synth_editor.edit else { return };
        let (key, preset) = (edit.key.clone(), Value::Object(edit.draft.clone()));
        let description = format!("Edit synth preset \"{key}\"");
        self.put_synths(&[(&key, Some(preset))], description, Some(format!("synth:{key}")));
    }

    /// Set `path` of the draft (a group off by default is switched on when
    /// one of its controls is touched).
    fn edit_synth(&mut self, path: &str, value: Value) {
        let Some(edit) = &mut self.synth_editor.edit else { return };
        model::implicit_enable(&mut edit.draft, path);
        if model::set(&mut edit.draft, path, value) {
            self.commit_synth();
        }
    }

    // ─── What is shown ───────────────────────────────────────────────────────

    /// The synth editor's layout in a `size` window. It is as wide with the
    /// track editor folded as shown: its controls never move when it is toggled.
    fn synth_layout(&self, size: (i32, i32, Scale)) -> SynthLayout {
        let body = self.body(size);
        let width = (size.0 - session_panel::track_editor_room(size.0, size.2)).max(1);
        SynthLayout::new(width, body.editor_h, size.2, self.status.len())
    }

    /// The place of the cards in a `size` window.
    #[cfg(test)]
    pub(super) fn synth_area(&self, size: (i32, i32, Scale)) -> Rect {
        self.synth_layout(size).area
    }

    /// Seconds the LFOs are at, and the tempo they sync to.
    fn synth_clock(&self) -> (f64, f64) {
        (self.synth_editor.started.elapsed().as_secs_f64(), self.playing_bpm())
    }

    /// The editor as built for a `size` window, if it shows the cards of a preset.
    pub(super) fn synth_built(&self, size: (i32, i32, Scale)) -> Option<(Built, SynthLayout)> {
        let edit = self.synth_editor.edit.as_ref().filter(|_| self.synth_editor.breed.is_none())?;
        let layout = self.synth_layout(size);
        let (time, bpm) = self.synth_clock();
        let lfo = |path: &str| {
            let modulation = model::lfo_mod_on(&edit.draft, path, time, bpm);
            (modulation != 0.0).then(|| model::number(&edit.draft, path).unwrap_or(0.0) + modulation)
        };
        let keys = self.synth_keys();
        let first = self.synth_editor.matrix.first();
        let built =
            synth_view::build(&edit.draft, (&keys, &edit.key), &layout, (first, &self.synth_editor.folded), &lfo);
        Some((built, layout))
    }

    /// The synth editor's items and its track line, added to `layout`.
    pub(super) fn synth_items(&self, layout: &mut session_panel::PanelLayout, size: (i32, i32, Scale)) {
        let Some(key) = self.synth_editor.key() else { return };
        let synth_layout = self.synth_layout(size);
        if self.synth_editor.breed.is_some() {
            let first = layout.items.len();
            push_bar(&mut layout.items, (&self.synth_keys(), key), &synth_layout.bar, true);
            for item in &mut layout.items[first..] {
                item.skin = Skin::Metal;
            }
            layout.items.extend(self.breed_items(synth_layout.area, size.2));
        } else if let Some((built, _)) = self.synth_built(size) {
            layout.items.extend(built.items);
        }
        self.track_line(&synth_layout, size.2, &mut layout.items);
    }

    /// What the view paints under the items: the cards and the plots.
    pub(super) fn draw_synth(&self, canvas: &mut Canvas, scale: Scale) {
        if !self.synth_open() {
            return;
        }
        let Some(edit) = &self.synth_editor.edit else {
            let s = scale;
            canvas.text(16 * s, frame::body_top(scale), NO_SYNTHS, s, theme::muted());
            return;
        };
        let size = (canvas.width(), canvas.height(), scale);
        if self.synth_editor.breed.is_some() {
            let layout = self.synth_layout(size);
            hardware::draw_metal(canvas, layout.panel());
            return self.draw_breed(canvas, layout.area, scale);
        }
        let Some((built, layout)) = self.synth_built(size) else { return };
        let (time, bpm) = self.synth_clock();
        crate::synth_paint::draw(canvas, &edit.draft, &built, &layout, time, bpm);
    }

    /// An LFO moves a knob or the plots, a face of the family jumps: keep redrawing.
    pub fn synth_animating(&self) -> bool {
        if self.synth_editor.breed.is_some() {
            return self.synth_open() && self.is_breed_jumping();
        }
        self.synth_open() && self.synth_editor.edit.as_ref().is_some_and(|e| model::is_any_lfo_routed(&e.draft))
    }

    // ─── The controls ────────────────────────────────────────────────────────

    /// The path of field `fi` of the draft.
    fn synth_field(&self, fi: u16) -> Option<String> {
        synth_fields::all_fields(&self.synth_editor.edit.as_ref()?.draft).into_iter().nth(usize::from(fi))
    }

    /// The tooltip of field `fi`: what it is and its value (a fader or an
    /// oscillator's knob by its full name, the FM algorithm by its routing).
    pub(super) fn synth_field_tip(&self, fi: u16) -> Option<[String; 2]> {
        let path = self.synth_field(fi)?;
        let draft = &self.synth_editor.edit.as_ref()?.draft;
        let tip = crate::synth_faders::tip(draft, &path)
            .or_else(|| crate::synth_strip::tip(draft, &path))
            .or_else(|| synth_fields::fm_tip(draft, &path));
        Some(tip.unwrap_or_else(|| crate::synth_cells::field_tip(draft, &path)))
    }

    /// A knob, a fader or a slider of the editor moved (a value that is not
    /// a number changes nothing).
    pub(super) fn synth_value(&mut self, fi: u16, value: f64) {
        if !value.is_finite() {
            return;
        }
        let Some(path) = self.synth_field(fi) else { return };
        self.edit_synth(&path, Value::from(value));
    }

    /// A list of the editor set: the preset, or a field.
    pub(super) fn synth_select(&mut self, id: Id, value: &str) {
        match id {
            Id::SynthPreset => {
                if self.synth_editor.edit.as_ref().is_none_or(|e| e.key != value) {
                    self.load_synth(value);
                }
            }
            Id::SynthField(fi) => {
                if let Some(path) = self.synth_field(fi) {
                    self.edit_synth(&path, model::choice_value(&path, value));
                }
            }
            Id::SynthCards => self.fold_synth_card(value),
            _ => {}
        }
    }

    /// A power button, a switch or a preset button pressed.
    pub(super) fn synth_activate(&mut self, id: Id) {
        match id {
            Id::SynthButton(button) => self.synth_button(button),
            Id::SynthPower(gi) => {
                let Some(edit) = &mut self.synth_editor.edit else { return };
                let Some(group) = model::groups(&edit.draft).into_iter().nth(usize::from(gi)) else { return };
                model::toggle_card(&mut edit.draft, &group);
                self.commit_synth();
            }
            Id::SynthField(fi) => {
                let Some(path) = self.synth_field(fi) else { return };
                let Some(edit) = &self.synth_editor.edit else { return };
                let value = if path == model::OSC2_SYNC {
                    Some(model::osc2_sync_value(!model::is_osc2_synced(&edit.draft)))
                } else if model::SWITCHES.contains(&path.as_str()) {
                    // Off while the preset does not set it.
                    let on = model::get(&edit.draft, &path).and_then(Value::as_bool).unwrap_or(false);
                    Some(Value::Bool(!on))
                } else {
                    model::get(&edit.draft, &path).and_then(Value::as_bool).map(|on| Value::Bool(!on))
                };
                if let Some(value) = value {
                    self.edit_synth(&path, value);
                }
            }
            _ => {}
        }
    }

    /// The preset bar's buttons.
    pub(super) fn synth_button(&mut self, button: SynthButton) {
        match button {
            SynthButton::Delete => {
                let Some(key) = self.synth_editor.edit.as_ref().map(|e| e.key.clone()) else { return };
                let keys = self.synth_keys();
                if keys.len() <= 1 {
                    self.message = "cannot delete the last preset".into();
                    return;
                }
                // An undo step: done at once, as every edit of the library.
                self.undoable(|s| s.remove_synth(&key));
            }
            SynthButton::New => {
                let name = model::free_preset_name(model::NEW_PRESET, &self.synths.presets.keys());
                let description = format!("New synth preset \"{name}\"");
                self.put_synths(&[(&name, Some(Value::Object(model::defaults())))], description, None);
                self.load_synth(&name);
            }
            SynthButton::Duplicate => {
                let Some(copy_of) = self.synth_editor.edit.as_ref().map(|e| format!("{}_copy", e.key)) else { return };
                let key = model::free_preset_name(&copy_of, &self.synths.presets.keys());
                let Some(edit) = &mut self.synth_editor.edit else { return };
                edit.key = key.clone();
                edit.original = edit.draft.clone();
                let preset = Value::Object(edit.original.clone());
                self.put_synths(&[(&key, Some(preset))], format!("Duplicate synth preset as \"{key}\""), None);
            }
            SynthButton::Revert => {
                let Some(edit) = &mut self.synth_editor.edit else { return };
                edit.draft = edit.original.clone();
                model::hydrate(&mut edit.draft);
                let (key, original) = (edit.key.clone(), Value::Object(edit.original.clone()));
                self.put_synths(&[(&key, Some(original))], format!("Revert synth preset \"{key}\""), None);
            }
            SynthButton::Use => {
                let Some(key) = self.synth_editor.edit.as_ref().map(|e| e.key.clone()) else { return };
                let Some(t) = self.editor_track() else { return };
                self.assign_synth(t, &key);
                self.message = format!("{} plays \"{key}\"", self.track_name(t));
            }
            SynthButton::Tags => self.synth_tags_entry(),
            SynthButton::Cards => self.open_synth_cards(),
            SynthButton::Breed => self.toggle_breed(),
            SynthButton::Export => self.open_export(Export::Synths),
            SynthButton::Import => self.open_picker(Purpose::ImportSynth),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::session_synth_presets::merged_synths;
    use ordrumbox_core::Library;
    use ordrumbox_engine::SynthPresets;
    use ordrumbox_logic::block::StepAt;

    use crate::test_support::{SIZE, click};

    fn session() -> Session {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"b"}]}]}"#,
        )
        .unwrap();
        let mut s = Session::for_tests(library);
        s.set_asset_synths(
            SynthPresets::from_json(&ordrumbox_core::json::parse(r#"{"b":{"vco1":{"gain":0.5}},"a":{}}"#).unwrap())
                .unwrap(),
        );
        s.set_size(SIZE);
        s
    }

    fn item(s: &Session, pick: impl Fn(&Item) -> bool) -> Item {
        let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
        layout.items.into_iter().find(|i| pick(i)).expect("an item")
    }

    /// The draft of the preset open in the synth editor.
    fn draft(s: &Session) -> &Object {
        &s.synth_editor.edit.as_ref().expect("the synth editor is open").draft
    }

    /// Where `field` is among the synth editor's fields.
    fn field_index(s: &Session, field: &str) -> u16 {
        let fields = synth_fields::all_fields(draft(s));
        u16::try_from(fields.iter().position(|f| f == field).expect(field)).expect("few fields")
    }

    #[test]
    fn opens_on_the_track_preset_and_edits_it() {
        let mut s = session();
        s.toggle_synth();
        assert_eq!(s.synth_editor.edit.as_ref().map(|e| e.key.as_str()), Some("b"));
        // VCO2's wave, two clicks on its ▲: VCO2 switches on (gain 0.5), the preset follows.
        let wave = field_index(&s, "vco2.wave");
        let spin = item(&s, |i| i.id == Some(Id::SynthField(wave)));
        assert!(matches!(spin.kind, Kind::Spin { selected: 0, .. }), "{:?}", spin.kind);
        let up = crate::panel::spin_parts(spin.rect, Scale::ONE)[2];
        let (x, y) = up.center();
        click(&mut s, x, y);
        click(&mut s, x, y);
        let preset = s.synths.presets.get("b").unwrap();
        assert_eq!(model::get(preset.as_object().unwrap(), "vco2.wave"), Some(&Value::from("sawtooth")));
        assert_eq!(model::number(preset.as_object().unwrap(), "vco2.gain"), Some(0.5));
        assert!(s.saving.library.is_pending(), "saved with the library");
        // A knob: VCO1's gain, with the wheel.
        let fi = field_index(&s, "vco1.gain");
        let knob = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        let (x, y) = knob.rect.center();
        s.wheel(SIZE, x, y, 2, false, false);
        assert_eq!(model::number(s.synths.presets.get("b").unwrap().as_object().unwrap(), "vco1.gain"), Some(0.52));
        // Its right-click menu says which knob it is.
        s.mouse_down(SIZE, x, y, crate::ui_input::Button::Right, false);
        let title = s.chrome.widgets.dropdown().and_then(|menu| menu.title().map(str::to_owned));
        assert_eq!(title, Some(s.synth_field_tip(fi).unwrap()[0].clone()));
        s.chrome.close_popups();
        // Revert: as it was.
        s.synth_button(SynthButton::Revert);
        assert_eq!(s.synths.presets.get("b").unwrap().to_json(), r#"{"vco1":{"gain":0.5}}"#);
        assert_eq!(model::number(draft(&s), "vco2.gain"), Some(0.0));
    }

    #[test]
    fn a_preset_that_is_not_an_object_is_not_opened() {
        let mut s = session();
        s.set_asset_synths(
            SynthPresets::from_json(&ordrumbox_core::json::parse(r#"{"b":{"vco1":{"gain":0.5}},"x":5}"#).unwrap())
                .unwrap(),
        );
        s.load_synth("b");
        s.load_synth("x");
        assert_eq!(s.synth_editor.key(), Some("b"), "the preset open stays");
        assert_eq!(s.message, r#"synth preset "x" is not an object: not opened"#);
    }

    #[test]
    fn a_value_that_is_not_a_number_changes_nothing() {
        let mut s = session();
        s.toggle_synth();
        let fi = field_index(&s, "vco1.gain");
        s.synth_value(fi, f64::NAN);
        assert_eq!(model::number(draft(&s), "vco1.gain"), Some(0.5));
    }

    #[test]
    fn the_cards_stay_put_when_the_track_editor_is_toggled() {
        let mut s = session();
        s.toggle_synth();
        let rects = |s: &Session| {
            let (built, _) = s.synth_built(SIZE).expect("the editor");
            built.items.into_iter().map(|i| (i.id, i.rect)).collect::<Vec<_>>()
        };
        let before = rects(&s);
        let shown = s.is_track_editor_shown();
        s.toggle_track_editor();
        assert_ne!(s.is_track_editor_shown(), shown);
        assert_eq!(rects(&s), before);
    }

    #[test]
    fn every_card_fits_the_smallest_window() {
        let mut s = session();
        s.toggle_synth();
        for quarters in 4..=Scale::MAX.quarters() {
            let scale = Scale::from_quarters(quarters);
            let (w, h) = crate::view::min_window_size(scale, crate::view::Shown::all());
            s.set_size((w, h, scale));
            let (built, layout) = s.synth_built((w, h, scale)).expect("the editor");
            let (bottom, right) = (layout.area.bottom(), layout.area.right());
            for group in model::groups(draft(&s)) {
                assert!(built.cards.iter().any(|c| c.group == group), "scale {scale}: {group} shown");
            }
            for card in &built.cards {
                let (end, side) = (card.rect.bottom(), card.rect.right());
                let at = format!("scale {scale}: {} ends at {end}, {side}", card.group);
                assert!(end <= bottom && side <= right, "{at}");
            }
            let last = built.items.iter().rfind(|i| matches!(i.id, Some(Id::SynthButton(_)))).expect("the buttons");
            assert!(last.rect.right() <= w, "the bar fits");
        }
    }

    #[test]
    fn a_switch_absent_is_off() {
        let mut s = session();
        s.toggle_synth();
        let preset = |s: &Session| s.synths.presets.get("b").unwrap().as_object().unwrap().clone();
        let fi = field_index(&s, "lfo.retrigger");
        assert_eq!(model::get(&preset(&s), "lfo.retrigger"), None);
        s.synth_activate(Id::SynthField(fi));
        assert_eq!(model::get(&preset(&s), "lfo.retrigger"), Some(&Value::Bool(true)));
    }

    #[test]
    fn the_sub_card_sets_the_octave_and_sends_the_sub_past_the_filter() {
        let mut s = session();
        s.toggle_synth();
        let octave = field_index(&s, "sub.octave");
        let spin = item(&s, |i| i.id == Some(Id::SynthField(octave)));
        let Kind::Spin { values, selected, .. } = &spin.kind else { panic!("{:?}", spin.kind) };
        assert_eq!(values[*selected], "-1", "the octave it plays while unset");
        let (x, y) = crate::panel::spin_parts(spin.rect, Scale::ONE)[2].center();
        click(&mut s, x, y);
        let direct = field_index(&s, "sub.direct");
        s.synth_activate(Id::SynthField(direct));
        let preset = s.synths.presets.get("b").unwrap().as_object().unwrap().clone();
        assert_eq!(model::get(&preset, "sub.octave"), Some(&Value::from(0.0)), "a number, as a preset holds it");
        assert_eq!(model::get(&preset, "sub.direct"), Some(&Value::Bool(true)));
    }

    #[test]
    fn the_lfo_sync_is_a_spin_wide_enough_for_its_longest_option() {
        let mut s = session();
        s.toggle_synth();
        for lfo in ["lfo", "lfo2"] {
            let fi = field_index(&s, &format!("{lfo}.sync"));
            let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
            let Kind::Spin { labels, selected: 0, .. } = &spin.kind else { panic!("{lfo}: {:?}", spin.kind) };
            assert_eq!(labels[0], "free");
            let screen = crate::panel::spin_parts(spin.rect, Scale::ONE)[1];
            assert!(crate::canvas::text_width("1/16T", Scale::ONE) <= screen.w - 2, "{lfo}: {screen:?}");
        }
        // Three clicks up: the fourth option, as the preset writes it.
        let fi = field_index(&s, "lfo2.sync");
        let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        let (x, y) = crate::panel::spin_parts(spin.rect, Scale::ONE)[2].center();
        for _ in 0..3 {
            click(&mut s, x, y);
        }
        let preset = s.synths.presets.get("b").unwrap();
        assert_eq!(model::get(preset.as_object().unwrap(), "lfo2.sync"), Some(&Value::from("1/4")));
    }

    #[test]
    fn an_lfo_wave_is_a_spin_that_draws_it() {
        let mut s = session();
        s.toggle_synth();
        let fi = field_index(&s, "lfo.wave");
        let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        assert!(matches!(&spin.kind, Kind::Spin { selected: 0, curve, .. } if !curve.is_empty()), "{:?}", spin.kind);
        let up = crate::panel::spin_parts(spin.rect, Scale::ONE)[2];
        let (x, y) = up.center();
        click(&mut s, x, y);
        let preset = s.synths.presets.get("b").unwrap();
        assert_eq!(model::get(preset.as_object().unwrap(), "lfo.wave"), Some(&Value::from("triangle")));
    }

    #[test]
    fn the_filter_slope_is_a_spin() {
        let mut s = session();
        s.toggle_synth();
        let fi = field_index(&s, "filter.slope");
        let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        assert!(matches!(spin.kind, Kind::Spin { selected: 0, .. }), "{:?}", spin.kind);
        // Its ▲: 24 dB, written as a number; ▲ again goes no further.
        let up = crate::panel::spin_parts(spin.rect, Scale::ONE)[2];
        let (x, y) = up.center();
        click(&mut s, x, y);
        click(&mut s, x, y);
        let preset = s.synths.presets.get("b").unwrap();
        assert_eq!(model::number(preset.as_object().unwrap(), "filter.slope"), Some(24.0));
        let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        assert!(matches!(spin.kind, Kind::Spin { selected: 1, .. }));
    }

    #[test]
    fn a_sample_track_is_told_so_and_put_on_the_preset_shown() {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"},{"name":"BASS","useSynth":true,"synthPreset":"b"}]}]}"#,
        )
        .unwrap();
        let mut s = session();
        s.editor = ordrumbox_logic::editor::Editor::new(library);
        s.selection.cursor = Some(StepAt::FIRST);
        s.toggle_synth();
        assert_eq!(s.synth_editor.edit.as_ref().map(|e| e.key.as_str()), Some("a"), "the first preset");
        assert_eq!(s.message, "KICK plays a sample: \"a\" shown, USE ON KICK to play it");
        let text = |s: &Session| {
            let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
            layout.items.iter().find_map(|i| match &i.kind {
                Kind::Text { text, .. } if text.starts_with("KICK plays") => Some(text.clone()),
                _ => None,
            })
        };
        assert_eq!(text(&s).as_deref(), Some("KICK plays a sample"));
        let text_x = |s: &Session| {
            let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
            layout
                .items
                .iter()
                .find(|i| matches!(&i.kind, Kind::Text { text, .. } if text.starts_with("KICK plays")))
                .map(|i| i.rect.x)
        };
        let shown_x = text_x(&s);
        let button = item(&s, |i| i.id == Some(Id::SynthButton(SynthButton::Use)));
        let (x, y) = button.rect.center();
        click(&mut s, x, y);
        let track = s.track(0).unwrap();
        assert!(track.use_synth && track.synth_preset.as_deref() == Some("a"));
        assert_eq!(s.message, "KICK plays \"a\"");
        assert_eq!(text(&s).as_deref(), Some("KICK plays this preset"));
        let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
        assert!(!layout.items.iter().any(|i| i.id == Some(Id::SynthButton(SynthButton::Use))));
        // The button's place is kept, greyed out: the text stays under the mouse.
        assert!(layout.items.iter().any(|i| i.rect == button.rect && matches!(i.kind, Kind::Disabled { .. })));
        assert_eq!(text_x(&s), shown_x);
        // Another preset picked: the track still plays its own.
        s.synth_select(Id::SynthPreset, "b");
        assert_eq!(text(&s).as_deref(), Some("KICK plays synth \"a\""));
        // One undo step: back on its sample.
        s.undo();
        assert!(!s.track(0).unwrap().use_synth);
    }

    #[test]
    fn preset_bar() {
        let mut s = session();
        s.toggle_synth();
        s.synth_button(SynthButton::New);
        assert_eq!(s.synth_editor.edit.as_ref().unwrap().key, "new_preset");
        s.synth_button(SynthButton::Duplicate);
        assert_eq!(s.synth_keys(), ["a", "b", "new_preset", "new_preset_copy"]);
        // Deleted at once, as an undo step: no confirmation.
        s.synth_button(SynthButton::Delete);
        assert!(!s.overlay_open());
        assert_eq!(s.synth_keys(), ["a", "b", "new_preset"]);
        assert_eq!(s.synth_editor.edit.as_ref().unwrap().key, "new_preset");
        s.undo();
        assert_eq!(s.synth_keys(), ["a", "b", "new_preset", "new_preset_copy"]);
        // A second copy beside the first, never over it.
        s.load_synth("new_preset");
        s.synth_button(SynthButton::Duplicate);
        assert_eq!(s.synth_keys(), ["a", "b", "new_preset", "new_preset_copy", "new_preset_copy_1"]);
        // The power button of the envelope.
        let groups = model::groups(draft(&s));
        let env = u8::try_from(groups.iter().position(|g| g == "envelope").unwrap()).unwrap();
        s.synth_activate(Id::SynthPower(env));
        assert!(model::bypassed(draft(&s), "envelope"));
        s.toggle_synth();
        assert!(s.synth_editor.edit.is_none() && s.workspace == Workspace::Grid);
    }

    #[test]
    fn preset_edits_are_undone_and_saved_with_the_library() {
        let mut s = session();
        s.toggle_synth();
        let gain = |s: &Session| model::number(s.synths.presets.get("b").unwrap().as_object().unwrap(), "vco1.gain");
        let revision = s.library_revision();
        let fi = field_index(&s, "vco1.gain");
        s.synth_value(fi, 0.3);
        assert_eq!(gain(&s), Some(0.3));
        assert_ne!(s.library_revision(), revision, "a library edit, saved with it");
        assert!(s.library_text().contains("\"synthPresets\""));
        // Undo: as the assets hold it, the editor showing it.
        s.undo();
        assert_eq!(gain(&s), Some(0.5));
        assert_eq!(model::number(draft(&s), "vco1.gain"), Some(0.5));
        assert_eq!(s.editor.library().synths, None, "nothing of its own");
        s.redo();
        assert_eq!(gain(&s), Some(0.3));

        // An asset's preset deleted stays deleted: saved as null.
        s.remove_synth("a");
        assert_eq!(s.synth_keys(), ["b"]);
        let (library, _) = Library::parse(&s.library_text()).unwrap();
        let own = library.synths.clone().unwrap();
        assert!(own.get("a").is_some_and(Value::is_null));
        assert_eq!(merged_synths(Some(&own), &s.synths.assets).keys(), ["b"]);
        s.undo();
        assert_eq!(s.synth_keys(), ["a", "b"]);
    }
}
