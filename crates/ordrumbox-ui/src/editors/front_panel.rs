//! The Sound tab's front panel, named after the instrument of the track's
//! synth preset: the first oscillator's wave on a screen, then how the
//! preset is played (octave, glide, accent) on one row, its filter on the next.
//! Every control edits the preset, which every track that plays it hears.

use super::TrackView;
use super::layout::{Rows, grey_out, knob_row_h};
use crate::control::{Format, Spec};
use crate::panel::{Id, Item, Kind};
use crate::rect::Rect;
use crate::synth_strip::wave_spin;
use ordrumbox_core::json::Object;
use ordrumbox_engine::synth_model as model;
use ordrumbox_engine::synth_preset::tags::Facet;
use ordrumbox_engine::synth_preset::{DECAY_MAX_SECONDS, GLIDE_MAX_SECONDS, SynthPresets, WAVES};

/// The panel's title while the preset has no instrument.
const UNTAGGED_TITLE: &str = "SYNTH";

/// The wave the panel's screen shows and sets: the first oscillator's.
pub const FRONT_WAVE: &str = "vco1.wave";

/// What the front panel shows of a track.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrontPanelView {
    /// The instrument of the preset (`SYNTH` when it has none).
    pub title: String,
    /// The preset the track plays, if it plays one.
    pub preset: Option<String>,
    /// That preset, filled with the defaults; the defaults when it plays none.
    pub draft: Object,
}

impl FrontPanelView {
    /// The panel of a track whose cartridge shows preset `shown`, which it
    /// plays when `is_playing` (its synth on); without a preset shown (a
    /// sample track without one), named after the track's `instrument`.
    #[must_use]
    pub fn of(presets: &SynthPresets, shown: Option<&str>, is_playing: bool, instrument: &str) -> Self {
        let shown = shown.and_then(|key| presets.get(key).map(|preset| (key, preset)));
        let family = match shown {
            Some((_, preset)) => Facet::Instrument.of(preset),
            None => Some(instrument).filter(|id| !id.is_empty()),
        };
        let title = family.unwrap_or(UNTAGGED_TITLE).to_uppercase();
        let played = shown.filter(|_| is_playing);
        let Some((key, preset)) = played else {
            return Self { title, preset: None, draft: model::defaults() };
        };
        let mut draft = preset.as_object().cloned().unwrap_or_default();
        model::hydrate(&mut draft);
        Self { title, preset: Some(key.to_owned()), draft }
    }

    /// Whether the track plays a preset: the controls are live.
    #[must_use]
    pub fn is_lit(&self) -> bool {
        self.preset.is_some()
    }
}

/// A knob of the front panel: the preset setting it edits, its label, how it
/// reads, its range and what its tooltip says.
#[derive(Debug, Clone, Copy)]
pub struct FrontControl {
    pub path: &'static str,
    pub label: &'static str,
    pub format: Format,
    pub spec: Spec,
    pub unit: &'static str,
    pub help: &'static str,
}

const OCTAVE: FrontControl = FrontControl {
    path: model::PRESET_OCTAVE,
    label: "Octave",
    format: Format::SignedPlain,
    spec: Spec::knob(-2.0, 2.0, 1.0, 0.0),
    unit: "",
    help: "the preset's octave, -2 to +2: every oscillator moves with the first",
};

const GLIDE: FrontControl = FrontControl {
    path: "voice.glide",
    label: "Glide",
    format: Format::TwoDecimals,
    spec: Spec::knob(0.0, GLIDE_MAX_SECONDS, 0.001, 0.0),
    unit: "s",
    help: "how long a note takes to slide from the one before it (a mono or legato preset)",
};

const ACCENT: FrontControl = FrontControl {
    path: "voice.accent",
    label: "Accent",
    format: Format::Percent,
    spec: Spec::knob(0.0, 1.0, 0.01, 0.0).percent(),
    unit: "",
    help: "how much louder and brighter a loud note plays: the filter opens with the velocity",
};

const CUTOFF: FrontControl = FrontControl {
    path: "filter.freq",
    label: "Cutoff",
    format: Format::Freq,
    spec: Spec::knob(ordrumbox_dsp::MIN_FILTER_FREQ, ordrumbox_dsp::MAX_FILTER_FREQ, 1.0, 400.0).log_full_travel(),
    unit: "",
    help: "where the filter starts cutting, in Hz",
};

const RESONANCE: FrontControl = FrontControl {
    path: "filter.Q",
    label: "Q",
    format: Format::TwoDecimals,
    spec: Spec::knob(ordrumbox_dsp::MIN_SYNTH_Q, ordrumbox_dsp::MAX_SYNTH_Q, 0.1, 1.0),
    unit: "",
    help: "how much the filter rings at its cutoff",
};

const ENV: FrontControl = FrontControl {
    path: "filterEnv.filterEnvelopeAmount",
    label: "Env",
    format: Format::Percent,
    spec: Spec::knob(0.0, 1.0, 0.01, 0.0).percent(),
    unit: "",
    help: "how far the filter envelope opens the filter",
};

const DECAY: FrontControl = FrontControl {
    path: "filterEnv.decay",
    label: "Decay",
    format: Format::TwoDecimals,
    spec: Spec::knob(0.001, DECAY_MAX_SECONDS, 0.001, 0.2).log_full_travel(),
    unit: "s",
    help: "how fast the filter envelope closes the filter after the attack: short, a pluck",
};

const SAT: FrontControl = FrontControl {
    path: "filter.drive",
    label: "Sat",
    format: Format::Percent,
    spec: Spec::knob(0.0, 1.0, 0.01, 0.0).percent(),
    unit: "",
    help: "the filter's drive: how hard the sound is pushed into it",
};

/// The first row, after the wave: how the preset is played.
pub(super) const FRONT_ROW_1: [FrontControl; 3] = [OCTAVE, GLIDE, ACCENT];

/// The second row: the filter, its envelope and its drive.
pub(super) const FRONT_ROW_2: [FrontControl; 5] = [CUTOFF, RESONANCE, ENV, DECAY, SAT];

/// Knobs of a row of the front panel: the wave's screen takes two.
const FRONT_SLOTS: i32 = 5;

/// The control of `path`, if the panel has one.
#[must_use]
pub fn front_control(path: &str) -> Option<&'static FrontControl> {
    FRONT_ROW_1.iter().chain(FRONT_ROW_2.iter()).find(|control| control.path == path)
}

/// The front panel under the synth cartridge, named after its instrument:
/// the first oscillator's wave on a screen, then its two rows of knobs, all
/// greyed out while the track plays no synth preset.
pub(super) fn front_panel(rows: &mut Rows, view: &TrackView) {
    let s = rows.scale;
    rows.group(&view.front_panel.title, |rows| {
        // The controls stay in place when the track plays no preset.
        let controls = rows.items.len();
        // The wave's screen takes the first two slots; its label lines up
        // with the knobs' under it.
        let first = rows.slot(0, FRONT_SLOTS);
        let third = rows.slot(2, FRONT_SLOTS);
        let screen = Rect::new(first.x, first.y, third.x - first.x, first.h);
        let wave = wave_spin(&view.front_panel.draft, FRONT_WAVE, &WAVES);
        rows.slot_choice(screen, "Wave", None, Some(Id::FrontWave), wave);
        for (i, control) in FRONT_ROW_1.iter().enumerate() {
            let slot = rows.slot(2 + i as i32, FRONT_SLOTS);
            push_knob(rows, slot, view, control);
        }
        rows.y += knob_row_h(s) + 4 * s;
        let second_row =
            FRONT_ROW_2.iter().map(|control| (Id::FrontKnob(control.path), knob_kind(view, control))).collect();
        rows.knob_bar(second_row, FRONT_SLOTS);
        if !view.front_panel.is_lit() {
            grey_out(&mut rows.items[controls..]);
        }
    });
}

/// A knob of the first row, in `slot`.
fn push_knob(rows: &mut Rows, slot: Rect, view: &TrackView, control: &FrontControl) {
    rows.items.push(Item::new(Some(Id::FrontKnob(control.path)), slot, knob_kind(view, control)));
}

/// The knob of `control`, at its value in the preset of `view`.
fn knob_kind(view: &TrackView, control: &FrontControl) -> Kind {
    let draft = &view.front_panel.draft;
    let value = value_of(draft, control);
    let mut spec = control.spec;
    spec.default = model::default_value(draft, control.path).or(spec.default);
    Kind::labelled_value(spec, value, control.label, control.format.value(value, control.unit), false)
}

/// The value of `control` in the preset's `draft`, or what it plays without one.
fn value_of(draft: &Object, control: &FrontControl) -> f64 {
    model::number(draft, control.path)
        .or_else(|| model::extra_value(draft, control.path))
        .or(control.spec.default)
        .unwrap_or(control.spec.min)
}
