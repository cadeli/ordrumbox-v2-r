//! The session's side of the Sound tab's BASS panel: its preset list puts a
//! BASS preset on the track, and its knobs edit that preset, which every
//! track that plays it hears. A knob turned is one undo step of the library.

use super::Session;
use super::session_panel_views::bass_view;
use crate::editors;
use ordrumbox_core::json::Value;
use ordrumbox_engine::synth_model as model;

impl Session {
    /// The BASS panel's list set to preset `key` (empty: the `—` shown while
    /// the track plays no BASS preset, nothing to do).
    pub(super) fn pick_bass(&mut self, t: usize, key: &str) {
        if !key.is_empty() {
            self.assign_synth(t, key);
        }
    }

    /// A knob of the BASS panel set to `value`: the setting at `path` of the
    /// BASS preset track `t` plays.
    pub(super) fn set_bass_value(&mut self, t: usize, path: &'static str, value: f64) {
        let Some(track) = self.track(t) else { return };
        let view = bass_view(&self.synths.presets, track);
        if !view.lit {
            self.message = "The track plays no BASS preset: pick one first.".into();
            return;
        }
        let Some(key) = view.presets.values.get(view.presets.selected).cloned() else { return };
        let mut draft = view.draft;
        let changed = if path == model::PRESET_OCTAVE {
            model::set_preset_octave(&mut draft, value)
        } else {
            model::implicit_enable(&mut draft, path);
            model::set(&mut draft, path, Value::from(value))
        };
        if !changed {
            return;
        }
        let label = editors::bass_control(path).map_or(path, |control| control.label);
        let desc = format!("Bass {label} on \"{key}\"");
        // A knob's drag is one step; the next knob starts another.
        self.put_synths(&[(&key, Some(Value::Object(draft)))], desc, Some(format!("bass:{key}:{path}")));
    }
}
