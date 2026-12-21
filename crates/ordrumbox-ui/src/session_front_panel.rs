//! The session's side of the Sound tab's front panel: its wave screen and
//! its knobs edit the synth preset the track plays, which every track that
//! plays it hears. A control turned is one undo step of the library.

use super::Session;
use crate::editors::{self, FRONT_WAVE};
use ordrumbox_core::json::{Object, Value};
use ordrumbox_engine::synth_model as model;

impl Session {
    /// The front panel's screen set to `wave`: the first oscillator's wave of
    /// the synth preset track `t` plays.
    pub(super) fn set_front_wave(&mut self, t: usize, wave: &str) {
        self.edit_front_preset(t, (FRONT_WAVE, "Wave"), |draft| {
            model::implicit_enable(draft, FRONT_WAVE);
            model::set(draft, FRONT_WAVE, Value::from(wave))
        });
    }

    /// A knob of the front panel set to `value`: the setting at `path` of the
    /// synth preset track `t` plays.
    pub(super) fn set_front_value(&mut self, t: usize, path: &'static str, value: f64) {
        let label = editors::front_control(path).map_or(path, |control| control.label);
        self.edit_front_preset(t, (path, label), |draft| {
            if path == model::PRESET_OCTAVE {
                return model::set_preset_octave(draft, value);
            }
            model::implicit_enable(draft, path);
            model::set(draft, path, Value::from(value))
        });
    }

    /// The synth preset track `t` plays, changed by `edit` (whether it changed
    /// it) at the setting `path` named `label`.
    fn edit_front_preset(&mut self, t: usize, (path, label): (&str, &str), edit: impl FnOnce(&mut Object) -> bool) {
        // The instrument only names the panel of a track that plays no preset, whose controls are out.
        let view = self.front_panel_view(t, "");
        let Some(key) = view.preset else {
            self.message = "the track plays no synth preset: pick one first.".into();
            return;
        };
        let mut draft = view.draft;
        if !edit(&mut draft) {
            return;
        }
        let description = format!("{label} on \"{key}\"");
        // A control's drag is one step; the next control starts another.
        self.put_synths(&[(&key, Some(Value::Object(draft)))], description, Some(format!("front:{key}:{path}")));
    }
}
