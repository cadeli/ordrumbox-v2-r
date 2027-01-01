//! The master bus and the shared returns' settings (the mixer shows them),
//! whether the tracks are placed for headphones (the stage's button), and
//! whether playback spares the processor (Play > Low CPU):
//! sent to the player and to the offline renders as they change, and saved
//! to `settings.json` half a second after the last change. A change of the
//! master or of the returns is an undo step, in the library's history.

use std::sync::Arc;
use std::time::Instant;

use ordrumbox_core::json::{Object, Value};
use ordrumbox_dsp::{MasterSettings, ReturnSettings};
use ordrumbox_engine::SampleBank;
use ordrumbox_engine::offline::{self, RenderSetup};

use super::Session;
use crate::store;
use crate::{master, output, returns};

/// The seed of the exports' random draws: the same library exports the same file.
pub(super) const EXPORT_SEED: u64 = 1;
/// The key of `settings.json` that says whether the tracks are placed for headphones.
const BINAURAL_KEY: &str = "binaural";
/// The key of `settings.json` that says whether playback spares the processor.
const LOW_CPU_KEY: &str = "lowCpu";

/// The master bus and the returns' settings in use.
#[derive(Debug, Default)]
pub(super) struct OutputPanel {
    master: MasterSettings,
    returns: ReturnSettings,
    /// The tracks are placed round a listener on headphones, not panned.
    is_binaural: bool,
    /// Playback spares the processor; the exports never do.
    is_low_cpu: bool,
}

impl OutputPanel {
    /// The master bus settings in use.
    pub(super) fn master(&self) -> MasterSettings {
        self.master
    }

    /// The returns' settings in use.
    pub(super) fn returns(&self) -> ReturnSettings {
        self.returns
    }

    /// Whether the tracks are placed for headphones.
    pub(super) const fn is_binaural(&self) -> bool {
        self.is_binaural
    }

    /// Whether playback spares the processor.
    pub(super) const fn is_low_cpu(&self) -> bool {
        self.is_low_cpu
    }
}

impl Session {
    /// The master bus and the returns' settings from `settings.json`, if it has some.
    pub(super) fn load_master(&mut self) {
        if let Some(value) = self.saving.setting(master::SECTION.name()) {
            let (master, issues) = master::SECTION.read_json(&value);
            self.status.extend(issues.into_iter().map(|issue| format!("settings.json: {issue}")));
            self.use_master(master);
        }
        if let Some(value) = self.saving.setting(returns::SECTION.name()) {
            let (returns, issues) = returns::SECTION.read_json(&value);
            self.status.extend(issues.into_iter().map(|issue| format!("settings.json: {issue}")));
            self.use_returns(returns);
        }
        if let Some(is_on) = self.load_switch(BINAURAL_KEY) {
            self.use_binaural(is_on);
        }
        if let Some(is_on) = self.load_switch(LOW_CPU_KEY) {
            self.use_low_cpu(is_on);
        }
    }

    /// The switch `key` of `settings.json`, if it has it; one that is neither true nor false is told.
    fn load_switch(&mut self, key: &str) -> Option<bool> {
        match self.saving.setting(key)? {
            Value::Bool(is_on) => Some(is_on),
            _ => {
                self.status.push(format!("settings.json: {key}: not true or false, off"));
                None
            }
        }
    }

    /// Spare the processor in playback, or not; the renders are not played live, and keep their quality.
    fn use_low_cpu(&mut self, is_on: bool) {
        self.output_panel.is_low_cpu = is_on;
        if let Some(controller) = self.playback.controller_mut() {
            controller.set_low_cpu(is_on);
        }
    }

    /// Play > Low CPU: written to `settings.json` soon.
    pub(super) fn toggle_low_cpu(&mut self) {
        let is_on = !self.output_panel.is_low_cpu;
        self.use_low_cpu(is_on);
        self.saving.output.touch();
        let message =
            if is_on { "low CPU on: the synth's drive is a little rougher, not in the exports" } else { "low CPU off" };
        self.message = message.into();
    }

    /// Place the tracks round a listener on headphones, or pan them, for
    /// playback and the renders.
    fn use_binaural(&mut self, is_on: bool) {
        self.output_panel.is_binaural = is_on;
        if let Some(controller) = self.playback.controller_mut() {
            controller.set_binaural(is_on);
        }
        if let Some(render) = &mut self.render {
            render.is_binaural = is_on;
        }
    }

    /// Play > Binaural, and the stage's button: written to `settings.json` soon.
    pub(super) fn toggle_binaural(&mut self) {
        let is_on = !self.output_panel.is_binaural;
        self.use_binaural(is_on);
        self.saving.output.touch();
        let message = if is_on { "binaural on: for headphones, exports too" } else { "binaural off" };
        self.message = message.into();
    }

    /// Use `master` (clamped), for playback and the renders, as `settings.json` has it.
    pub(super) fn use_master(&mut self, master: MasterSettings) {
        self.output_panel.master = master.clamped();
        if let Some(controller) = self.playback.controller_mut() {
            controller.set_master(self.output_panel.master);
        }
        if let Some(render) = &mut self.render {
            render.master = self.output_panel.master;
        }
    }

    /// Use `master` (clamped), written to `settings.json` soon: an undo step
    /// named `description`, joined to those of the same `key`.
    pub(super) fn set_master(&mut self, master: MasterSettings, description: String, key: &str) {
        self.edit_output(description, key, |s| s.use_master(master));
    }

    /// Run `edit`, a change of the master or of the returns, as an undo step.
    fn edit_output(&mut self, description: String, key: &str, edit: impl FnOnce(&mut Self)) {
        let before = self.output_record();
        edit(self);
        self.editor.record_output(description, before, self.output_record(), key);
        self.saving.output.touch();
    }

    /// The master and the returns' settings, as an undo step keeps them.
    fn output_record(&self) -> Value {
        let mut record = Object::new();
        record.insert(master::SECTION.name(), master::SECTION.to_json(&self.output_panel.master));
        record.insert(returns::SECTION.name(), returns::SECTION.to_json(&self.output_panel.returns));
        Value::from(record)
    }

    /// After an undo or a redo: the master and the returns' settings it gave back, if it did.
    pub(super) fn restore_output(&mut self) {
        let Some(record) = self.editor.take_output() else { return };
        if let Some(value) = record.get(master::SECTION.name()) {
            self.use_master(master::SECTION.read_json(value).0);
        }
        if let Some(value) = record.get(returns::SECTION.name()) {
            self.use_returns(returns::SECTION.read_json(value).0);
        }
        self.saving.output.touch();
    }

    /// Setting `key` of the master bus at `value`.
    pub(super) fn set_master_value(&mut self, key: &str, value: f64) {
        let param = output::find(key);
        let stage = output::stage(key);
        // A setting that is no knob is a stage's switch.
        let name = match (param, stage) {
            (Some(param), _) => param.label.to_owned(),
            (None, Some(stage)) => stage.title.to_lowercase(),
            (None, None) => key.to_owned(),
        };
        let master = master::SECTION.set(self.output_panel.master, key, value);
        self.set_master(master, format!("Set master {name}"), key);
        let shown = master::SECTION.get(&self.output_panel.master, key);
        let shown = match param {
            Some(param) => param.format.value(shown, param.unit),
            None if stage.is_some_and(|stage| stage.is_on(&self.output_panel.master)) => "on".to_owned(),
            None => "off".to_owned(),
        };
        self.message = format!("master: {name} {shown}");
    }

    /// The shared returns at `returns` (clamped), for playback and the
    /// renders, as `settings.json` has them.
    pub(super) fn use_returns(&mut self, returns: ReturnSettings) {
        self.output_panel.returns = returns.clamped();
        if let Some(controller) = self.playback.controller_mut() {
            controller.set_returns(self.output_panel.returns);
        }
        if let Some(render) = &mut self.render {
            render.returns = self.output_panel.returns;
        }
    }

    /// The shared returns at `returns` (clamped), written to `settings.json`
    /// soon: an undo step named `description`, joined to those of the same `key`.
    pub(super) fn set_returns(&mut self, returns: ReturnSettings, description: String, key: &str) {
        self.edit_output(description, key, |s| s.use_returns(returns));
    }

    /// The offline renders' setup on `bank` and `kit`, with the master and the
    /// returns the player has; none without a sample.
    pub(super) fn render_setup(&self, bank: &Arc<SampleBank>, kit: String) -> Option<RenderSetup> {
        (!bank.samples().is_empty()).then(|| RenderSetup {
            bank: bank.clone(),
            scales: self.generators.scales.clone(),
            synths: self.synths.presets.clone(),
            kit,
            sample_rate: offline::EXPORT_RATE,
            seed: EXPORT_SEED,
            master: self.output_panel.master,
            returns: self.output_panel.returns,
            is_binaural: self.output_panel.is_binaural,
        })
    }

    /// Setting `key` of the returns at `value`.
    pub(super) fn set_returns_value(&mut self, key: &str, value: f64) {
        let returns = returns::SECTION.set(self.output_panel.returns, key, value);
        let param = output::find_return(key);
        let name = param.map_or(key, |param| param.help[0]);
        self.set_returns(returns, format!("Set {name}"), key);
        if let Some(param) = param {
            let shown = returns::SECTION.get(&self.output_panel.returns, key);
            self.message = format!("{name} {}", param.format.value(shown, param.unit));
        }
    }

    /// Write the master and the returns' settings when they have settled; when to call again.
    pub(super) fn flush_output(&mut self) -> Option<Instant> {
        if let Err(next) = self.saving.output.ready() {
            return next;
        }
        let path = self.saving.settings_file.clone()?;
        let panel = &self.output_panel;
        let settings = [
            (master::SECTION.name(), master::SECTION.to_json(&panel.master)),
            (returns::SECTION.name(), returns::SECTION.to_json(&panel.returns)),
            (BINAURAL_KEY, Value::Bool(panel.is_binaural)),
            (LOW_CPU_KEY, Value::Bool(panel.is_low_cpu)),
        ];
        if let Err(e) = store::save_settings(&path, settings) {
            self.saving.output.retry_later();
            self.save_failed(store::failed("settings not saved", &path, e));
        }
        self.saving.output.due_at()
    }
}
