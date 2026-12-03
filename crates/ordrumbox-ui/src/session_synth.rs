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
use std::time::Instant;

use ordrumbox_core::json::{Object, Value};
use ordrumbox_engine::synth_model as model;

use super::session_files::NO_SYNTHS;
use super::session_synth_matrix::MatrixScroll;
use super::session_types::Workspace;
use super::{Session, session_panel};
use crate::canvas::{Canvas, text_width};
use crate::frame;
use crate::panel::Id;
use crate::panel::{Item, Kind, Rect, Skin, dim};
use crate::picker::{Export, Purpose};
use crate::store;
use crate::synth_bar::SynthButton;
use crate::synth_view::{self, Built, SynthLayout};
use ordrumbox_engine::SynthPresets;
use ordrumbox_engine::synth_preset::tags::{self, Facet, inherit_tags};
use std::path::{Path, PathBuf};

/// The preset being edited.
#[derive(Debug, Clone)]
pub(super) struct SynthEdit {
    pub(super) key: String,
    /// As it was when opened (Revert).
    original: Value,
    draft: Object,
}

/// The synth presets of a session.
#[derive(Debug, Default)]
pub(super) struct Synths {
    /// Those played and shown: the library's own over the assets'.
    pub(super) presets: SynthPresets,
    /// The assets' presets.
    pub(super) assets: SynthPresets,
    /// The editor revision `presets` was made at.
    pub(super) revision: Option<u64>,
}

/// The synth editor: the preset edited, when the session
/// started (the LFO clock), and where the matrix list is scrolled to.
#[derive(Debug)]
pub(super) struct SynthEditor {
    edit: Option<SynthEdit>,
    started: Instant,
    pub(super) matrix: MatrixScroll,
}

impl SynthEditor {
    pub(super) fn new() -> Self {
        Self { edit: None, started: Instant::now(), matrix: MatrixScroll::default() }
    }

    /// Preset `key` is the one edited.
    pub(super) fn edits(&self, key: &str) -> bool {
        self.edit.as_ref().is_some_and(|edit| edit.key == key)
    }

    /// No preset edited any more.
    pub(super) fn close(&mut self) {
        self.edit = None;
    }

    /// The key of the preset edited.
    pub(super) fn key(&self) -> Option<&str> {
        self.edit.as_ref().map(|edit| edit.key.as_str())
    }

    /// The tag of `facet` of the preset edited.
    pub(super) fn tag(&self, facet: Facet) -> Option<&str> {
        facet.in_object(&self.edit.as_ref()?.draft)
    }

    /// The draft's tag of `facet` set to `tag` (`None`: removed); whether it changed.
    pub(super) fn set_tag(&mut self, facet: Facet, tag: Option<&str>) -> bool {
        let Some(edit) = &mut self.edit else { return false };
        if facet.in_object(&edit.draft) == tag {
            return false;
        }
        tags::set_tag(&mut edit.draft, facet, tag);
        true
    }
}

impl Session {
    /// The synth editor is shown (the kit editor opens over it).
    pub fn synth_open(&self) -> bool {
        self.workspace == Workspace::Synth && !self.kit_editor.is_open()
    }

    /// F6, View > Synth: the synth editor in the place of the grid (on the
    /// track's preset, else the first), or back.
    pub fn toggle_synth(&mut self) {
        if self.workspace == Workspace::Synth {
            self.synth_editor.edit = None;
            return self.set_workspace(Workspace::Grid);
        }
        self.set_workspace(Workspace::Synth);
        let track_key = self.editor_track().and_then(|t| self.track(t)).and_then(|t| t.synth_preset.clone());
        let key =
            track_key.filter(|k| self.synths.presets.get(k).is_some()).or_else(|| self.synth_keys().into_iter().next());
        match key {
            Some(key) => {
                self.load_synth(&key);
                if let Some((name, plays)) = self.track_plays().filter(|(_, plays)| plays.is_some()) {
                    self.message =
                        format!("{name} {}: \"{key}\" shown, USE ON {name} to play it", plays.unwrap_or_default());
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
        let plays = match &track.synth_preset {
            Some(preset) if track.use_synth && Some(preset.as_str()) == key => None,
            Some(preset) if track.use_synth => Some(format!("plays synth \"{preset}\"")),
            _ => Some("plays a sample".to_owned()),
        };
        Some((track.name.clone(), plays))
    }

    /// The line under the preset bar: what the track
    /// plays, and when it is not the preset shown, a button that puts it on it.
    fn track_line(&self, layout: &SynthLayout, scale: Scale, items: &mut Vec<Item>) {
        let Some((name, plays)) = self.track_plays() else { return };
        let line = layout.track_line;
        let mut x = line.x;
        let text = match plays {
            None => format!("{name} plays this preset"),
            Some(plays) => {
                let label = format!("USE ON {name}");
                let w = text_width(&label, scale) + 12 * scale;
                let rect = Rect::new(x, line.y, w, line.h);
                let button =
                    Item::new(Some(Id::SynthButton(SynthButton::Use)), rect, Kind::Button { label, on: false });
                items.push(button.skinned(Skin::Metal));
                x += w + 8 * scale;
                format!("{name} {plays}")
            }
        };
        items.push(Item::text(x, line.y + 3 * scale, text, dim(), scale).skinned(Skin::Metal));
    }

    /// The presets' keys, sorted.
    pub(super) fn synth_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.synths.presets.keys().into_iter().map(str::to_owned).collect();
        keys.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)));
        keys
    }

    /// Hear the preset edited, as the draft is now, `semitones` above C3.
    pub(super) fn synth_audition(&mut self, semitones: f64) {
        let Some(edit) = &self.synth_editor.edit else { return };
        let preset = Value::Object(edit.draft.clone());
        if let Some(controller) = self.playback.controller_mut() {
            controller.audition_synth(&preset, semitones);
        }
    }

    /// Edit preset `key`.
    pub(super) fn load_synth(&mut self, key: &str) {
        let Some(preset) = self.synths.presets.get(key).cloned() else { return };
        let mut draft = preset.as_object().cloned().unwrap_or_default();
        model::hydrate(&mut draft);
        self.synth_editor.edit = Some(SynthEdit { key: key.to_owned(), original: preset, draft });
    }

    /// For a library saved without presets of its own (before they were
    /// saved with it): those of the presets file `path` earlier versions
    /// saved that `assets` does not hold as they are. Saved with the library
    /// from then on; a file that cannot be read is said, left as it is, and
    /// read again at the next start (`None`).
    pub(super) fn read_user_synths(
        path: Option<PathBuf>,
        assets: &SynthPresets,
        status: &mut Vec<String>,
    ) -> Option<Object> {
        let Some(path) = path else { return Some(Object::new()) };
        match store::load_synths(&path) {
            Ok(saved) => {
                let mut own = Object::new();
                for (key, preset) in saved.iter().flat_map(|saved| saved.iter()) {
                    if assets.get(key) != Some(preset) {
                        own.insert(key, preset.clone());
                    }
                }
                Some(own)
            }
            Err(e) => {
                status.push(format!(
                    "synth presets not loaded: {e} (once repaired, import it from the synth editor's preset bar)"
                ));
                None
            }
        }
    }

    /// The presets played and shown follow the library's own, when the
    /// library changed since they were made (an edit, an undo, a library
    /// replaced): to the player, to exports, to the preset edited.
    pub(super) fn refresh_synths(&mut self) {
        let revision = self.editor.revision();
        if self.synths.revision == Some(revision) {
            return;
        }
        self.synths.revision = Some(revision);
        let synths = merged_synths(self.editor.library().synths.as_ref(), &self.synths.assets);
        if synths == self.synths.presets {
            return;
        }
        self.synths.presets = synths;
        if let Some(controller) = self.playback.controller_mut() {
            controller.set_synths(self.editor.library(), self.synths.presets.clone());
        }
        if let Some(render) = &mut self.render {
            render.synths = self.synths.presets.clone();
        }
        // The preset edited changed from elsewhere (an undo, an import):
        // opened again, Revert goes back to it; gone, the first one.
        let Some(edit) = &self.synth_editor.edit else { return };
        let key = edit.key.clone();
        match self.synths.presets.get(&key) {
            Some(preset) if preset.as_object() != Some(&edit.draft) => self.load_synth(&key),
            Some(_) => {}
            None => match self.synth_keys().into_iter().next() {
                Some(first) => self.load_synth(&first),
                None => self.synth_editor.edit = None,
            },
        }
    }

    /// The assets' presets are `synths` (tests): the presets played follow.
    #[cfg(test)]
    pub(super) fn set_asset_synths(&mut self, synths: SynthPresets) {
        self.synths.assets = synths;
        self.synths.revision = None;
        self.refresh_synths();
    }

    /// Preset `key` becomes `preset` (`None`: deleted), one undo step `desc`
    /// (with `coalesce`, one with the edits of that key just before). One
    /// the assets hold as it is goes back to being theirs. Whether it changed.
    pub(super) fn put_synth(
        &mut self,
        key: &str,
        preset: Option<Value>,
        desc: String,
        coalesce: Option<String>,
    ) -> bool {
        self.put_synths(&[(key, preset)], desc, coalesce)
    }

    /// [`Self::put_synth`] for several presets, one undo step.
    fn put_synths(&mut self, presets: &[(&str, Option<Value>)], desc: String, coalesce: Option<String>) -> bool {
        let assets = &self.synths.assets;
        let changed = self.editor.edit_synths(desc, coalesce, |own| {
            for (key, preset) in presets {
                match (preset, assets.get(key)) {
                    (Some(preset), Some(asset)) if preset == asset => own.remove(key),
                    (Some(preset), _) => own.insert(*key, preset.clone()),
                    (None, Some(_)) => own.insert(*key, Value::Null),
                    (None, None) => own.remove(key),
                };
            }
        });
        if changed {
            self.edited();
        }
        changed
    }

    /// The draft into its preset (`commit`): a knob turned is one undo step.
    pub(super) fn commit_synth(&mut self) {
        let Some(edit) = &self.synth_editor.edit else { return };
        let (key, preset) = (edit.key.clone(), Value::Object(edit.draft.clone()));
        let desc = format!("Edit synth preset \"{key}\"");
        self.put_synth(&key, Some(preset), desc, Some(format!("synth:{key}")));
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

    fn synth_layout(&self, size: (i32, i32, Scale)) -> SynthLayout {
        let body = self.body(size);
        SynthLayout::new(body.main_w, body.editor_h, size.2, self.status.len())
    }

    /// Seconds the LFOs are at, and the tempo they sync to.
    fn synth_clock(&self) -> (f64, f64) {
        (self.synth_editor.started.elapsed().as_secs_f64(), self.playing_bpm())
    }

    /// The editor as built for a `size` window, if it shows a preset.
    pub(super) fn synth_built(&self, size: (i32, i32, Scale)) -> Option<(Built, SynthLayout)> {
        let edit = self.synth_editor.edit.as_ref()?;
        let layout = self.synth_layout(size);
        let (time, bpm) = self.synth_clock();
        let lfo = |path: &str| {
            let modulation = model::lfo_mod_on(&edit.draft, path, time, bpm);
            (modulation != 0.0).then(|| model::number(&edit.draft, path).unwrap_or(0.0) + modulation)
        };
        let keys = self.synth_keys();
        let first = self.synth_editor.matrix.first;
        let built = synth_view::build(&edit.draft, (&keys, &edit.key), &layout, first, &lfo);
        Some((built, layout))
    }

    pub(super) fn synth_items(&self, layout: &mut session_panel::PanelLayout, size: (i32, i32, Scale)) {
        if let Some((built, synth_layout)) = self.synth_built(size) {
            layout.items.extend(built.items);
            self.track_line(&synth_layout, size.2, &mut layout.items);
        }
    }

    /// What the view paints under the items: the cards and the plots.
    pub(super) fn draw_synth(&self, canvas: &mut Canvas, scale: Scale) {
        if !self.synth_open() {
            return;
        }
        let Some(edit) = &self.synth_editor.edit else {
            let s = scale;
            canvas.text(16 * s, frame::body_top(scale), NO_SYNTHS, s, crate::panel::dim());
            return;
        };
        let Some((built, layout)) = self.synth_built((canvas.width(), canvas.height(), scale)) else { return };
        let (time, bpm) = self.synth_clock();
        crate::synth_paint::draw(canvas, &edit.draft, &built, &layout, time, bpm);
    }

    /// An LFO moves a knob or the plots: keep redrawing.
    pub fn synth_animating(&self) -> bool {
        self.synth_open() && self.synth_editor.edit.as_ref().is_some_and(|e| model::is_any_lfo_routed(&e.draft))
    }

    // ─── The controls ────────────────────────────────────────────────────────

    /// The path of field `fi` of the draft.
    fn synth_field(&self, fi: u16) -> Option<String> {
        synth_view::all_fields(&self.synth_editor.edit.as_ref()?.draft).into_iter().nth(usize::from(fi))
    }

    /// The tooltip of field `fi`: what it is and its value (a fader or an
    /// oscillator's knob by its full name, the FM algorithm by its routing).
    pub(super) fn synth_field_tip(&self, fi: u16) -> Option<[String; 2]> {
        let path = self.synth_field(fi)?;
        let draft = &self.synth_editor.edit.as_ref()?.draft;
        crate::synth_faders::tip(draft, &path)
            .or_else(|| crate::synth_strip::tip(draft, &path))
            .or_else(|| synth_view::fm_tip(draft, &path))
            .or_else(|| crate::synth_cells::field_tip(draft, &path))
    }

    /// A knob, a fader or a slider of the editor moved.
    pub(super) fn synth_value(&mut self, fi: u16, value: f64) {
        let Some(path) = self.synth_field(fi) else { return };
        let value = if value.is_nan() { 0.0 } else { value };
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

    /// Delete preset `key`; the next one is shown.
    pub(super) fn remove_synth(&mut self, key: &str) {
        let keys = self.synth_keys();
        let list: Vec<&str> = keys.iter().map(String::as_str).collect();
        let next = model::after_delete(&list, key).map(str::to_owned);
        if let Some(next) = next {
            self.load_synth(&next);
        }
        self.put_synth(key, None, format!("Delete synth preset \"{key}\""), None);
    }

    /// The preset bar's buttons.
    pub(super) fn synth_button(&mut self, button: SynthButton) {
        match button {
            SynthButton::Delete => {
                let Some(key) = self.synth_editor.edit.as_ref().map(|e| e.key.clone()) else { return };
                let keys = self.synth_keys();
                if keys.len() <= 1 {
                    self.message = "Cannot delete the last preset".into();
                    return;
                }
                // An undo step: done at once, as every edit of the library.
                self.undoable(|s| s.remove_synth(&key));
            }
            SynthButton::New => {
                let name = model::free_preset_name(model::NEW_PRESET, &self.synths.presets.keys());
                let desc = format!("New synth preset \"{name}\"");
                self.put_synth(&name, Some(Value::Object(model::defaults())), desc, None);
                self.load_synth(&name);
            }
            SynthButton::Duplicate => {
                let Some(copy_of) = self.synth_editor.edit.as_ref().map(|e| format!("{}_copy", e.key)) else { return };
                let key = model::free_preset_name(&copy_of, &self.synths.presets.keys());
                let Some(edit) = &mut self.synth_editor.edit else { return };
                edit.key = key.clone();
                edit.original = Value::Object(edit.draft.clone());
                let preset = edit.original.clone();
                self.put_synth(&key, Some(preset), format!("Duplicate synth preset as \"{key}\""), None);
            }
            SynthButton::Revert => {
                let Some(edit) = &mut self.synth_editor.edit else { return };
                edit.draft = edit.original.as_object().cloned().unwrap_or_default();
                model::hydrate(&mut edit.draft);
                let (key, original) = (edit.key.clone(), edit.original.clone());
                self.put_synth(&key, Some(original), format!("Revert synth preset \"{key}\""), None);
            }
            SynthButton::Use => {
                let Some(key) = self.synth_editor.edit.as_ref().map(|e| e.key.clone()) else { return };
                let Some(t) = self.editor_track() else { return };
                self.assign_synth(t, &key);
                self.message = format!("{} plays \"{key}\"", self.track_name(t));
            }
            SynthButton::Tags => self.synth_tags_entry(),
            SynthButton::Export => self.open_export(Export::Synths),
            SynthButton::Import => self.open_picker(Purpose::ImportSynth),
        }
    }

    /// Export: every preset to `path`.
    pub(super) fn export_synths(&mut self, path: &Path) {
        if self.synths.presets.is_empty() {
            self.message = NO_SYNTHS.into();
            return;
        }
        self.message = match store::save_synths(path, &self.synths.presets) {
            Ok(()) => format!("Synth presets exported to {}", path.display()),
            Err(e) => format!("Export failed: {}: {e}", path.display()),
        };
    }

    /// Import: the presets of a JSON object join (or replace) the presets.
    /// What is not a preset is left out, and said with what the presets kept
    /// cannot read.
    pub(super) fn import_synths(&mut self, path: &Path) {
        let file = match store::load_synths(path) {
            Ok(Some(file)) => file,
            Ok(None) => {
                self.message = format!("Import failed: {}: no such file", path.display());
                return;
            }
            Err(e) => {
                self.message = format!("Import failed: {e}");
                return;
            }
        };
        let presets: Vec<(&str, Option<Value>)> =
            file.iter().filter(|(_, preset)| preset.as_object().is_some()).map(|(k, p)| (k, Some(p.clone()))).collect();
        let left_out = file.len() - presets.len();
        // The issues of the presets kept: those left out are said above.
        let issues: Vec<_> =
            file.issues().into_iter().filter(|i| file.get(&i.at).is_none_or(|p| p.as_object().is_some())).collect();
        let desc = format!("Import {} synth preset(s)", presets.len());
        let mut message = if self.put_synths(&presets, desc, None) {
            format!("Imported {} synth preset(s)", presets.len())
        } else {
            "No synth preset changed: the presets are the same".to_owned()
        };
        if left_out > 0 {
            message += &format!("; {left_out} entr(ies) not a preset, left out");
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Some(line) = ordrumbox_core::issues_line(&name, &issues) {
            message += &format!("; {line}");
        }
        self.message = message;
    }
}

/// The presets played: `own`, a library's (`null`: one of the assets'
/// deleted), with the tags it lacks taken from the asset of its key, then
/// the assets' ones it does not name, so a new version's presets appear.
pub(super) fn merged_synths(own: Option<&Object>, assets: &SynthPresets) -> SynthPresets {
    let mut merged = SynthPresets::default();
    for (key, preset) in own.into_iter().flat_map(Object::iter) {
        if !preset.is_null() {
            let mut preset = preset.clone();
            if let Some(factory) = assets.get(key) {
                inherit_tags(&mut preset, factory);
            }
            merged.set(key, preset);
        }
    }
    for key in assets.keys() {
        if own.is_none_or(|own| own.get(key).is_none())
            && let Some(preset) = assets.get(key)
        {
            merged.set(key, preset.clone());
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kits::KitSet;
    use crate::view::Cursor;
    use ordrumbox_core::Library;

    use crate::test_support::{SIZE, click};

    fn session() -> Session {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"b"}]}]}"#,
        )
        .unwrap();
        let mut s = Session::new(library, KitSet::empty(), Vec::new());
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

    fn center(r: Rect) -> (i32, i32) {
        (r.x + r.w / 2, r.y + r.h / 2)
    }

    #[test]
    fn opens_on_the_track_preset_and_edits_it() {
        let mut s = session();
        s.toggle_synth();
        assert_eq!(s.synth_editor.edit.as_ref().map(|e| e.key.as_str()), Some("b"));
        // VCO2's wave, two clicks on its ▲: VCO2 switches on (gain 0.5), the preset follows.
        let fields = synth_view::all_fields(&s.synth_editor.edit.as_ref().unwrap().draft);
        let wave = fields.iter().position(|f| f == "vco2.wave").unwrap() as u16;
        let spin = item(&s, |i| i.id == Some(Id::SynthField(wave)));
        assert!(matches!(spin.kind, Kind::Spin { selected: 0, .. }), "{:?}", spin.kind);
        let up = crate::panel::spin_parts(spin.rect, Scale::ONE)[2];
        let (x, y) = center(up);
        click(&mut s, x, y);
        click(&mut s, x, y);
        let preset = s.synths.presets.get("b").unwrap();
        assert_eq!(model::get(preset.as_object().unwrap(), "vco2.wave"), Some(&Value::from("sawtooth")));
        assert_eq!(model::number(preset.as_object().unwrap(), "vco2.gain"), Some(0.5));
        assert!(s.saving.library.pending(), "saved with the library");
        // A knob: VCO1's gain, with the wheel.
        let fi = fields.iter().position(|f| f == "vco1.gain").unwrap() as u16;
        let knob = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        let (x, y) = center(knob.rect);
        s.wheel(SIZE, x, y, 2, false, false);
        assert_eq!(model::number(s.synths.presets.get("b").unwrap().as_object().unwrap(), "vco1.gain"), Some(0.52));
        // Revert: as it was.
        s.synth_button(SynthButton::Revert);
        assert_eq!(s.synths.presets.get("b").unwrap().to_json(), r#"{"vco1":{"gain":0.5}}"#);
        assert_eq!(model::number(&s.synth_editor.edit.as_ref().unwrap().draft, "vco2.gain"), Some(0.0));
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
            let (bottom, right) = (layout.area.y + layout.area.h, layout.area.x + layout.area.w);
            for group in model::groups(&s.synth_editor.edit.as_ref().unwrap().draft) {
                assert!(built.cards.iter().any(|c| c.group == group), "scale {scale}: {group} shown");
            }
            for card in &built.cards {
                let (end, side) = (card.rect.y + card.rect.h, card.rect.x + card.rect.w);
                let at = format!("scale {scale}: {} ends at {end}, {side}", card.group);
                assert!(end <= bottom && side <= right, "{at}");
            }
            let last = built.items.iter().rfind(|i| matches!(i.id, Some(Id::SynthButton(_)))).expect("the buttons");
            assert!(last.rect.x + last.rect.w <= w, "the bar fits");
        }
    }

    #[test]
    fn a_switch_absent_is_off() {
        let mut s = session();
        s.toggle_synth();
        let preset = |s: &Session| s.synths.presets.get("b").unwrap().as_object().unwrap().clone();
        let fields = synth_view::all_fields(&s.synth_editor.edit.as_ref().unwrap().draft);
        let fi = fields.iter().position(|f| f == "lfo.retrigger").unwrap() as u16;
        assert_eq!(model::get(&preset(&s), "lfo.retrigger"), None);
        s.synth_activate(Id::SynthField(fi));
        assert_eq!(model::get(&preset(&s), "lfo.retrigger"), Some(&Value::Bool(true)));
    }

    #[test]
    fn the_lfo_sync_is_a_spin_wide_enough_for_its_longest_option() {
        let mut s = session();
        s.toggle_synth();
        let fields = synth_view::all_fields(&s.synth_editor.edit.as_ref().unwrap().draft);
        for lfo in ["lfo", "lfo2"] {
            let fi = fields.iter().position(|f| *f == format!("{lfo}.sync")).unwrap() as u16;
            let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
            let Kind::Spin { labels, selected: 0, .. } = &spin.kind else { panic!("{lfo}: {:?}", spin.kind) };
            assert_eq!(labels[0], "free");
            let screen = crate::panel::spin_parts(spin.rect, Scale::ONE)[1];
            assert!(crate::canvas::text_width("1/16T", Scale::ONE) <= screen.w - 2, "{lfo}: {screen:?}");
        }
        // Three clicks up: the fourth option, as the preset writes it.
        let fi = fields.iter().position(|f| f == "lfo2.sync").unwrap() as u16;
        let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        let (x, y) = center(crate::panel::spin_parts(spin.rect, Scale::ONE)[2]);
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
        let fields = synth_view::all_fields(&s.synth_editor.edit.as_ref().unwrap().draft);
        let fi = fields.iter().position(|f| f == "lfo.wave").unwrap() as u16;
        let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        assert!(matches!(&spin.kind, Kind::Spin { selected: 0, curve, .. } if !curve.is_empty()), "{:?}", spin.kind);
        let up = crate::panel::spin_parts(spin.rect, Scale::ONE)[2];
        let (x, y) = center(up);
        click(&mut s, x, y);
        let preset = s.synths.presets.get("b").unwrap();
        assert_eq!(model::get(preset.as_object().unwrap(), "lfo.wave"), Some(&Value::from("triangle")));
    }

    #[test]
    fn the_filter_slope_is_a_spin() {
        let mut s = session();
        s.toggle_synth();
        let fields = synth_view::all_fields(&s.synth_editor.edit.as_ref().unwrap().draft);
        let fi = fields.iter().position(|f| f == "filter.slope").unwrap() as u16;
        let spin = item(&s, |i| i.id == Some(Id::SynthField(fi)));
        assert!(matches!(spin.kind, Kind::Spin { selected: 0, .. }), "{:?}", spin.kind);
        // Its ▲: 24 dB, written as a number; ▲ again goes no further.
        let up = crate::panel::spin_parts(spin.rect, Scale::ONE)[2];
        let (x, y) = center(up);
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
        s.selection.cursor = Some(Cursor { track: 0, beat: 0, step: 0 });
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
        let button = item(&s, |i| i.id == Some(Id::SynthButton(SynthButton::Use)));
        let (x, y) = center(button.rect);
        click(&mut s, x, y);
        let track = s.track(0).unwrap();
        assert!(track.use_synth && track.synth_preset.as_deref() == Some("a"));
        assert_eq!(s.message, "KICK plays \"a\"");
        assert_eq!(text(&s).as_deref(), Some("KICK plays this preset"));
        let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
        assert!(!layout.items.iter().any(|i| i.id == Some(Id::SynthButton(SynthButton::Use))));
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
        let groups = model::groups(&s.synth_editor.edit.as_ref().unwrap().draft);
        let env = groups.iter().position(|g| g == "envelope").unwrap() as u8;
        s.synth_activate(Id::SynthPower(env));
        assert!(model::bypassed(&s.synth_editor.edit.as_ref().unwrap().draft, "envelope"));
        s.toggle_synth();
        assert!(s.synth_editor.edit.is_none() && s.workspace == Workspace::Grid);
    }

    #[test]
    fn preset_edits_are_undone_and_saved_with_the_library() {
        let mut s = session();
        s.toggle_synth();
        let gain = |s: &Session| model::number(s.synths.presets.get("b").unwrap().as_object().unwrap(), "vco1.gain");
        let revision = s.library_revision();
        let fi = synth_view::all_fields(&s.synth_editor.edit.as_ref().unwrap().draft)
            .iter()
            .position(|f| f == "vco1.gain")
            .unwrap() as u16;
        s.synth_value(fi, 0.3);
        assert_eq!(gain(&s), Some(0.3));
        assert_ne!(s.library_revision(), revision, "a library edit, saved with it");
        assert!(s.library_text().contains("\"synthPresets\""));
        // Undo: as the assets hold it, the editor showing it.
        s.undo();
        assert_eq!(gain(&s), Some(0.5));
        assert_eq!(model::number(&s.synth_editor.edit.as_ref().unwrap().draft, "vco1.gain"), Some(0.5));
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
