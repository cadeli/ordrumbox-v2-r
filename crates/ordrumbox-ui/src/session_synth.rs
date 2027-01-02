//! The session's side of the synth editor: it opens on the track
//! editor's track's preset (else the first one, and a line above the cards
//! says what the track plays, with a button to put it on the preset shown)
//! and every change goes to
//! that preset at once — the player rebuilds what plays with it. The
//! presets the assets do not hold as they are belong to the library
//! (`Library::synths`): each change is an undo step, and they are saved with
//! it (`library.json`, the host's project). Revert puts back the preset as it
//! was when it was opened.

use crate::render_caches::RenderCaches;
use crate::scale::Scale;
use crate::theme;

use ordrumbox_core::SoundChoice;
use ordrumbox_core::json::Value;
use ordrumbox_engine::synth_model as model;

use super::session_files::NO_SYNTHS;
use super::session_types::{MainEditor, Workspace};
use super::{Session, session_panel};
use crate::canvas::{Canvas, chars_width, fit};
use crate::control::Style;
use crate::file_request::{Export, Purpose};
use crate::frame;
use crate::panel::{Id, Item, Kind, Skin, SynthButton, hardware};
use crate::rect::Rect;
use crate::synth_bar::push_bar;
use crate::synth_view::{Built, SynthLayout};
use crate::view::LABEL_CHARS;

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
        self.toggle_workspace(Workspace::Synth);
        if self.workspace != Workspace::Synth {
            return;
        }
        let track_key = self.editor_track().and_then(|t| self.track(t)).and_then(|t| t.synth_preset.clone());
        let key = track_key
            .filter(|k| self.synths.presets().get(k).is_some())
            .or_else(|| self.synth_keys().into_iter().next());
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
        let key = self.synth_editor.key();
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
        self.synths.sorted_keys()
    }

    /// Hear the preset edited, as the draft is now, `semitones` above C3; its
    /// child under the mouse instead, when it is on one.
    pub(super) fn synth_audition(&mut self, semitones: f64) {
        let Some((_, draft)) = self.synth_editor.draft() else { return };
        let preset = Value::Object(self.hovered_child().unwrap_or_else(|| draft.clone()));
        if let Some(controller) = self.playback.controller_mut() {
            controller.audition_synth(&preset, semitones);
        }
    }

    /// Edit preset `key`; one that is not an object is not opened, and said.
    pub(super) fn load_synth(&mut self, key: &str) {
        let Some(preset) = self.synths.presets().get(key) else { return };
        let Some(original) = preset.as_object().cloned() else {
            self.message = format!("synth preset \"{key}\" is not an object: not opened");
            return;
        };
        self.synth_editor.open(key, original);
    }

    /// The draft into its preset (`commit`): a knob turned is one undo step.
    pub(super) fn commit_synth(&mut self) {
        let Some((key, draft)) = self.synth_editor.draft() else { return };
        let (key, preset) = (key.to_owned(), Value::Object(draft.clone()));
        let description = format!("Edit synth preset \"{key}\"");
        self.put_synths(&[(&key, Some(preset))], description, Some(format!("synth:{key}")));
    }

    /// Set `path` of the draft (a group off by default is switched on when
    /// one of its controls is touched).
    fn edit_synth(&mut self, path: &str, value: Value) {
        if self.synth_editor.set_value(path, value) {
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

    /// The editor as built for a `size` window, if it shows the cards of a preset.
    pub(super) fn synth_built(&self, size: (i32, i32, Scale)) -> Option<(Built, SynthLayout)> {
        let layout = self.synth_layout(size);
        let built = self.synth_editor.built(&self.synth_keys(), &layout, self.playing_bpm())?;
        Some((built, layout))
    }

    /// The synth editor's items and its track line, added to `layout`.
    pub(super) fn synth_items(&self, layout: &mut session_panel::PanelLayout, size: (i32, i32, Scale)) {
        let Some(key) = self.synth_editor.key() else { return };
        let synth_layout = self.synth_layout(size);
        if self.synth_editor.breed().is_some() {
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
    pub(super) fn draw_synth(&self, canvas: &mut Canvas, caches: &mut RenderCaches, scale: Scale) {
        if !self.synth_open() {
            return;
        }
        let Some((_, draft)) = self.synth_editor.draft() else {
            let s = scale;
            canvas.text(16 * s, frame::body_top(scale), NO_SYNTHS, s, theme::muted());
            return;
        };
        let size = (canvas.width(), canvas.height(), scale);
        if self.synth_editor.breed().is_some() {
            let layout = self.synth_layout(size);
            hardware::draw_metal(canvas, layout.panel());
            return self.draw_breed(canvas, caches, layout.area, scale);
        }
        let Some((built, layout)) = self.synth_built(size) else { return };
        let (time, bpm) = (self.synth_editor.lfo_seconds(), self.playing_bpm());
        crate::synth_paint::draw(canvas, draft, &built, &layout, time, bpm);
    }

    /// An LFO moves a knob or the plots, a face of the family jumps: keep redrawing.
    pub fn synth_animating(&self) -> bool {
        if self.synth_editor.breed().is_some() {
            return self.synth_open() && self.is_breed_jumping();
        }
        self.synth_open() && self.synth_editor.has_moving_lfo()
    }

    // ─── The controls ────────────────────────────────────────────────────────

    /// The tooltip of field `fi`: what it is and its value.
    pub(super) fn synth_field_tip(&self, fi: u16) -> Option<[String; 2]> {
        self.synth_editor.field_tip(fi)
    }

    /// A knob, a fader or a slider of the editor moved (a value that is not
    /// a number changes nothing).
    pub(super) fn synth_value(&mut self, fi: u16, value: f64) {
        if !value.is_finite() {
            return;
        }
        let Some(path) = self.synth_editor.field(fi) else { return };
        self.edit_synth(&path, Value::from(value));
    }

    /// A list of the editor set: the preset, or a field.
    pub(super) fn synth_select(&mut self, id: Id, value: &str) {
        match id {
            Id::SynthPreset => {
                if !self.synth_editor.edits(value) {
                    self.load_synth(value);
                }
            }
            Id::SynthField(fi) => {
                if let Some(path) = self.synth_editor.field(fi) {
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
                if self.synth_editor.toggle_power(gi) {
                    self.commit_synth();
                }
            }
            Id::SynthField(fi) => {
                let Some(path) = self.synth_editor.field(fi) else { return };
                if let Some(value) = self.synth_editor.switched_value(&path) {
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
                let Some(key) = self.synth_editor.key().map(str::to_owned) else { return };
                let keys = self.synth_keys();
                if keys.len() <= 1 {
                    self.message = "cannot delete the last preset".into();
                    return;
                }
                // An undo step: done at once, as every edit of the library.
                self.undoable(|s| s.remove_synth(&key));
            }
            SynthButton::New => {
                let name = model::free_preset_name(model::NEW_PRESET, &self.synths.presets().keys());
                let description = format!("New synth preset \"{name}\"");
                self.put_synths(&[(&name, Some(Value::Object(model::defaults())))], description, None);
                self.load_synth(&name);
            }
            SynthButton::Duplicate => {
                let Some(copy_of) = self.synth_editor.key().map(|key| format!("{key}_copy")) else { return };
                let key = model::free_preset_name(&copy_of, &self.synths.presets().keys());
                let Some(preset) = self.synth_editor.duplicate_as(&key) else { return };
                self.put_synths(&[(&key, Some(preset))], format!("Duplicate synth preset as \"{key}\""), None);
            }
            SynthButton::Revert => {
                let Some((key, original)) = self.synth_editor.revert() else { return };
                self.put_synths(&[(&key, Some(original))], format!("Revert synth preset \"{key}\""), None);
            }
            SynthButton::Use => {
                let Some(key) = self.synth_editor.key().map(str::to_owned) else { return };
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
#[path = "session_synth/tests.rs"]
mod tests;
