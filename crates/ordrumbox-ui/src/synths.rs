//! The synth presets of a session: the assets' ones, and the library's own
//! over them, which the session edits in the library.

use std::path::PathBuf;

use ordrumbox_core::json::{Object, Value};
use ordrumbox_engine::SynthPresets;
use ordrumbox_engine::synth_preset::tags::inherit_tags;

use ordrumbox_system::store;

/// The synth presets of a session.
#[derive(Debug, Default)]
pub(crate) struct Synths {
    /// Those played and shown: the library's own over the assets'.
    presets: SynthPresets,
    /// The assets' presets.
    assets: SynthPresets,
    /// The editor revision `presets` was made at.
    revision: Option<u64>,
}

impl Synths {
    /// The presets played, a library's `own` over the assets' presets
    /// `assets`, at editor revision `revision`.
    pub(crate) fn new(own: Option<&Object>, assets: SynthPresets, revision: u64) -> Self {
        Self { presets: merged_synths(own, &assets), assets, revision: Some(revision) }
    }

    /// Those played and shown.
    pub(crate) fn presets(&self) -> &SynthPresets {
        &self.presets
    }

    /// The assets' presets.
    pub(crate) fn assets(&self) -> &SynthPresets {
        &self.assets
    }

    /// The keys of those played, sorted as shown.
    pub(crate) fn sorted_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.presets.keys().into_iter().map(str::to_owned).collect();
        keys.sort_by(|a, b| crate::editors::name_cmp(a, b));
        keys
    }

    /// The presets played follow `own`, the library's at editor revision
    /// `revision`; whether they changed.
    pub(crate) fn refresh(&mut self, own: Option<&Object>, revision: u64) -> bool {
        if self.revision == Some(revision) {
            return false;
        }
        self.revision = Some(revision);
        let presets = merged_synths(own, &self.assets);
        let changed = presets != self.presets;
        self.presets = presets;
        changed
    }
}

#[cfg(test)]
impl Synths {
    /// The assets' presets are `assets`: the next refresh takes them in.
    pub(crate) fn set_assets(&mut self, assets: SynthPresets) {
        self.assets = assets;
        self.revision = None;
    }

    /// Preset `key` played as `preset`, whatever the library holds.
    pub(crate) fn set_played(&mut self, key: &str, preset: Value) {
        self.presets.set(key, preset);
    }
}

/// For a library saved without presets of its own (before they were
/// saved with it): those of the presets file `path` earlier versions
/// saved that `assets` does not hold as they are. Saved with the library
/// from then on; a file that cannot be read is said, left as it is, and
/// read again at the next start (`None`).
pub(crate) fn read_user_synths(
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

/// Each preset `key` becomes its `preset` (`None`: deleted) in `own`, a
/// library's; one that `assets` holds as it is goes back to being theirs.
pub(crate) fn place_synths(own: &mut Object, presets: &[(&str, Option<Value>)], assets: &SynthPresets) {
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
pub(crate) fn merged_synths(own: Option<&Object>, assets: &SynthPresets) -> SynthPresets {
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
