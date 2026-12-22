//! Where the synth presets live: the assets' ones, the library's own over
//! them (an edit is an undo step of the library), those of the presets file
//! of earlier versions, and the files they are exported to and imported from.

use std::path::{Path, PathBuf};

use ordrumbox_core::issues_line;
use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::wording::count_label;
use ordrumbox_engine::SynthPresets;
use ordrumbox_engine::synth_model as model;
use ordrumbox_engine::synth_preset::tags::inherit_tags;

use super::Session;
use super::session_files::NO_SYNTHS;
use crate::store;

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

impl Synths {
    /// The presets played, `presets`, made at editor revision `revision`
    /// from the assets' presets, `assets`.
    pub(super) const fn new(presets: SynthPresets, assets: SynthPresets, revision: u64) -> Self {
        Self { presets, assets, revision: Some(revision) }
    }
}

impl Session {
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
        let Some((key, draft)) = self.synth_editor.draft() else { return };
        let is_same = self.synths.presets.get(key).map(|preset| preset.as_object() == Some(draft));
        let key = key.to_owned();
        match is_same {
            Some(false) => self.load_synth(&key),
            Some(true) => {}
            None => match self.synth_keys().into_iter().next() {
                Some(first) => self.load_synth(&first),
                None => self.synth_editor.close(),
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

    /// Each preset `key` becomes its `preset` (`None`: deleted), one undo step
    /// `description` (with `coalesce`, one with the edits of that key just before).
    /// One the assets hold as it is goes back to being theirs. Whether it changed.
    pub(super) fn put_synths(
        &mut self,
        presets: &[(&str, Option<Value>)],
        description: String,
        coalesce: Option<String>,
    ) -> bool {
        let assets = &self.synths.assets;
        let changed = self.editor.edit_synths(description, coalesce, |own| {
            place_synths(own, presets, assets);
        });
        if changed {
            self.edited();
        }
        changed
    }

    /// Delete preset `key`; the next one is shown.
    pub(super) fn remove_synth(&mut self, key: &str) {
        let keys = self.synth_keys();
        let list: Vec<&str> = keys.iter().map(String::as_str).collect();
        let next = model::after_delete(&list, key).map(str::to_owned);
        if let Some(next) = next {
            self.load_synth(&next);
        }
        self.put_synths(&[(key, None)], format!("Delete synth preset \"{key}\""), None);
    }

    /// Export: every preset to `path`.
    pub(super) fn export_synths(&mut self, path: &Path) {
        if self.synths.presets.is_empty() {
            self.message = NO_SYNTHS.into();
            return;
        }
        self.message = match store::save_synths(path, &self.synths.presets) {
            Ok(()) => format!("synth presets exported to {}", path.display()),
            Err(e) => store::failed("Export failed", path, e),
        };
    }

    /// Import: the presets of a JSON object join (or replace) the presets.
    /// What is not a preset is left out, and said with what the presets kept
    /// cannot read.
    pub(super) fn import_synths(&mut self, path: &Path) {
        let file = match store::load_synths(path) {
            Ok(Some(file)) => file,
            Ok(None) => {
                self.message = format!("import failed: {}: no such file", path.display());
                return;
            }
            Err(e) => {
                self.message = format!("import failed: {e}");
                return;
            }
        };
        let presets: Vec<(&str, Option<Value>)> =
            file.iter().filter(|(_, preset)| preset.as_object().is_some()).map(|(k, p)| (k, Some(p.clone()))).collect();
        let left_out = file.len() - presets.len();
        // The issues of the presets kept: those left out are said above.
        let issues: Vec<_> =
            file.issues().into_iter().filter(|i| file.get(&i.at).is_none_or(|p| p.as_object().is_some())).collect();
        let description = format!("Import {}", count_label(presets.len(), "synth preset"));
        let mut message = if self.put_synths(&presets, description, None) {
            format!("imported {}", count_label(presets.len(), "synth preset"))
        } else {
            "no synth preset changed: the presets are the same".to_owned()
        };
        match left_out {
            0 => {}
            1 => message += "; 1 entry not a preset, left out",
            count => message += &format!("; {count} entries not presets, left out"),
        }
        let name = store::shown_file_name(path);
        if let Some(line) = issues_line(&name, &issues) {
            message += &format!("; {line}");
        }
        self.message = message;
    }
}

/// Each preset `key` becomes its `preset` (`None`: deleted) in `own`, a
/// library's; one that `assets` holds as it is goes back to being theirs.
pub(super) fn place_synths(own: &mut Object, presets: &[(&str, Option<Value>)], assets: &SynthPresets) {
    for (key, preset) in presets {
        match (preset, assets.get(key)) {
            (Some(preset), Some(asset)) if preset == asset => own.remove(key),
            (Some(preset), _) => own.insert(*key, preset.clone()),
            (None, Some(_)) => own.insert(*key, Value::Null),
            (None, None) => own.remove(key),
        };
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
    for (key, preset) in assets.iter() {
        if own.is_none_or(|own| own.get(key).is_none()) {
            merged.set(key, preset.clone());
        }
    }
    merged
}
