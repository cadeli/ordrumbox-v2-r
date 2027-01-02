//! The synth editor's state: the preset edited, as a draft and as it was when
//! opened, the cards folded, the matrix list's scroll
//! (`synth_editor/matrix_scroll.rs`) and the family bred from the preset
//! (`synth_editor/breed.rs`). It knows nothing of the session, which puts
//! each draft in the library (`session_synth.rs`).

mod breed;
mod matrix_scroll;

use std::time::Instant;

use ordrumbox_core::json::{Object, Value};
use ordrumbox_engine::synth_model as model;
use ordrumbox_engine::synth_preset::tags::{self, Facet};

use crate::synth_view::{self, Built, SynthLayout};
use crate::{synth_cells, synth_faders, synth_fields, synth_strip};
pub(crate) use breed::Breed;
pub(crate) use matrix_scroll::MatrixScroll;

/// The preset being edited.
#[derive(Debug, Clone)]
struct SynthEdit {
    key: String,
    /// As it was when opened (Revert).
    original: Object,
    draft: Object,
}

/// The synth editor: the preset edited, when the session
/// started (the LFO clock), where the matrix list is scrolled to, and the
/// cards the user folded (by their key, `synth_fold.rs`), whatever the preset.
#[derive(Debug)]
pub(crate) struct SynthEditor {
    edit: Option<SynthEdit>,
    started: Instant,
    matrix: MatrixScroll,
    folded: Vec<String>,
    /// The family shown in the place of the cards.
    breed: Option<Breed>,
}

impl SynthEditor {
    pub(crate) fn new() -> Self {
        Self { edit: None, started: Instant::now(), matrix: MatrixScroll::default(), folded: Vec::new(), breed: None }
    }

    // ─── The preset edited ───────────────────────────────────────────────────

    /// Edit preset `key`, which is `original`: Revert goes back to it.
    pub(crate) fn open(&mut self, key: &str, original: Object) {
        let mut draft = original.clone();
        model::hydrate(&mut draft);
        self.edit = Some(SynthEdit { key: key.to_owned(), original, draft });
    }

    /// No preset edited any more, nor its family shown.
    pub(crate) fn close(&mut self) {
        self.edit = None;
        self.breed = None;
    }

    /// The key of the preset edited.
    pub(crate) fn key(&self) -> Option<&str> {
        self.edit.as_ref().map(|edit| edit.key.as_str())
    }

    /// Preset `key` is the one edited.
    pub(crate) fn edits(&self, key: &str) -> bool {
        self.key() == Some(key)
    }

    /// The key and the draft of the preset edited.
    pub(crate) fn draft(&self) -> Option<(&str, &Object)> {
        self.edit.as_ref().map(|edit| (edit.key.as_str(), &edit.draft))
    }

    /// The preset edited is now as `draft`.
    pub(crate) fn set_draft(&mut self, draft: Object) {
        if let Some(edit) = &mut self.edit {
            edit.draft = draft;
        }
    }

    /// The draft goes on as a new preset `key`, which Revert goes back to; the preset.
    pub(crate) fn duplicate_as(&mut self, key: &str) -> Option<Value> {
        let edit = self.edit.as_mut()?;
        key.clone_into(&mut edit.key);
        edit.original = edit.draft.clone();
        Some(Value::Object(edit.original.clone()))
    }

    /// The draft as the preset was when opened; its key, and the preset.
    pub(crate) fn revert(&mut self) -> Option<(String, Value)> {
        let edit = self.edit.as_mut()?;
        edit.draft = edit.original.clone();
        model::hydrate(&mut edit.draft);
        Some((edit.key.clone(), Value::Object(edit.original.clone())))
    }

    // ─── Its controls ────────────────────────────────────────────────────────

    /// The path of field `fi` of the draft.
    pub(crate) fn field(&self, fi: u16) -> Option<String> {
        synth_fields::all_fields(self.draft()?.1).into_iter().nth(usize::from(fi))
    }

    /// The tooltip of field `fi`: what it is and its value (a fader or an
    /// oscillator's knob by its full name, the FM algorithm by its routing).
    pub(crate) fn field_tip(&self, fi: u16) -> Option<[String; 2]> {
        let path = self.field(fi)?;
        let (_, draft) = self.draft()?;
        let tip = synth_faders::tip(draft, &path)
            .or_else(|| synth_strip::tip(draft, &path))
            .or_else(|| synth_fields::fm_tip(draft, &path));
        Some(tip.unwrap_or_else(|| synth_cells::field_tip(draft, &path)))
    }

    /// Set `path` of the draft (a group off by default is switched on when
    /// one of its controls is touched); whether it was set.
    pub(crate) fn set_value(&mut self, path: &str, value: Value) -> bool {
        let Some(edit) = &mut self.edit else { return false };
        model::implicit_enable(&mut edit.draft, path);
        model::set(&mut edit.draft, path, value)
    }

    /// The value the switch of `path` has once pressed; `None` when it is no switch.
    pub(crate) fn switched_value(&self, path: &str) -> Option<Value> {
        let (_, draft) = self.draft()?;
        if path == model::OSC2_SYNC {
            return Some(model::osc2_sync_value(!model::is_osc2_synced(draft)));
        }
        let on = model::get(draft, path).and_then(Value::as_bool);
        // Off while the preset does not set it.
        let on = if model::SWITCHES.contains(&path) { Some(on.unwrap_or(false)) } else { on };
        on.map(|on| Value::Bool(!on))
    }

    /// The power button of card `gi` pressed; whether there is one.
    pub(crate) fn toggle_power(&mut self, gi: u8) -> bool {
        let Some(edit) = &mut self.edit else { return false };
        let Some(group) = model::groups(&edit.draft).into_iter().nth(usize::from(gi)) else { return false };
        model::toggle_card(&mut edit.draft, &group);
        true
    }

    /// The tag of `facet` of the preset edited.
    pub(crate) fn tag(&self, facet: Facet) -> Option<&str> {
        facet.in_object(self.draft()?.1)
    }

    /// The draft's tag of `facet` set to `tag` (`None`: removed, also from
    /// what `factory` gives it); whether it changed.
    pub(crate) fn set_tag(&mut self, facet: Facet, tag: Option<&str>, factory: Option<&Value>) -> bool {
        let Some(edit) = &mut self.edit else { return false };
        if facet.in_object(&edit.draft) == tag {
            return false;
        }
        tags::set_tag(&mut edit.draft, facet, tag, factory);
        true
    }

    // ─── What is shown ───────────────────────────────────────────────────────

    /// Seconds the LFOs are at.
    pub(crate) fn lfo_seconds(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// An LFO of the draft moves a knob or a plot.
    pub(crate) fn has_moving_lfo(&self) -> bool {
        self.draft().is_some_and(|(_, draft)| model::is_any_lfo_routed(draft))
    }

    /// The cards of the preset edited in `layout`, in a list of the presets
    /// `keys`, its LFOs at tempo `bpm`; `None` while its family is shown.
    pub(crate) fn built(&self, keys: &[String], layout: &SynthLayout, bpm: f64) -> Option<Built> {
        let (key, draft) = self.draft().filter(|_| self.breed.is_none())?;
        let time = self.lfo_seconds();
        let lfo = |path: &str| {
            let modulation = model::lfo_mod_on(draft, path, time, bpm);
            (modulation != 0.0).then(|| model::number(draft, path).unwrap_or(0.0) + modulation)
        };
        Some(synth_view::build(draft, (keys, key), layout, (self.matrix.first(), &self.folded), &lfo))
    }

    /// The matrix list's scroll.
    pub(crate) fn matrix(&self) -> &MatrixScroll {
        &self.matrix
    }

    /// The matrix list's scroll, to move it.
    pub(crate) fn matrix_mut(&mut self) -> &mut MatrixScroll {
        &mut self.matrix
    }

    /// The cards folded, by their key.
    pub(crate) fn folded(&self) -> &[String] {
        &self.folded
    }

    /// These cards folded, and no other.
    pub(crate) fn set_folded(&mut self, keys: Vec<String>) {
        self.folded = keys;
    }

    /// Whether the card of `key` is folded.
    pub(crate) fn is_folded(&self, key: &str) -> bool {
        self.folded.iter().any(|k| k == key)
    }

    /// The card of `key` folded if it was not, unfolded if it was.
    pub(crate) fn toggle_fold(&mut self, key: &str) {
        match self.folded.iter().position(|k| k == key) {
            Some(at) => {
                self.folded.remove(at);
            }
            None => self.folded.push(key.to_owned()),
        }
    }

    // ─── The family ──────────────────────────────────────────────────────────

    /// The family shown in the place of the cards, if it is.
    pub(crate) fn breed(&self) -> Option<&Breed> {
        self.breed.as_ref()
    }

    /// The family shown, to change it.
    pub(crate) fn breed_mut(&mut self) -> Option<&mut Breed> {
        self.breed.as_mut()
    }

    /// The family in the place of the cards, drawn from `seed`, or the cards again.
    pub(crate) fn toggle_breed(&mut self, seed: u64) {
        self.breed = if self.breed.is_none() { Some(Breed::new(seed)) } else { None };
    }
}
