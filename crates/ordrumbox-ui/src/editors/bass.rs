//! The Sound tab's BASS panel: the track's bass preset on a screen, then how
//! it is played (octave, glide, accent) on one row, its filter on the next. Every
//! control edits the preset, which every track that plays it hears.

use super::layout::{Rows, grey_out, knob_row_h};
use super::{Choice, TrackView};
use crate::control::{Format, Spec};
use crate::panel::{Id, Item, Kind, Rect};
use ordrumbox_core::json::Object;
use ordrumbox_engine::synth_model as model;
use ordrumbox_engine::synth_preset::SynthPresets;
use ordrumbox_engine::synth_preset::tags::Facet;
use ordrumbox_engine::synth_preset::{DECAY_MAX, GLIDE_MAX};

/// The instrument tag of the presets the panel offers.
pub const BASS_TAG: &str = "BASS";

/// The value and label the preset list shows while the track plays no BASS preset.
const NO_BASS: (&str, &str) = ("", "—");

/// What the BASS panel shows of a track.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BassView {
    /// The BASS presets, the one the track plays selected (else `—`, first).
    pub presets: Choice,
    /// The preset the track plays, filled with the defaults; the defaults
    /// when it plays no BASS preset.
    pub draft: Object,
    /// Whether the track plays a BASS preset: the knobs are live.
    pub lit: bool,
}

impl BassView {
    /// The panel of a track that plays preset `played` (`None`: its sample).
    #[must_use]
    pub fn of(presets: &SynthPresets, played: Option<&str>) -> Self {
        let mut values: Vec<String> = presets
            .iter()
            .filter(|(_, preset)| Facet::Instrument.of(preset) == Some(BASS_TAG))
            .map(|(key, _)| key.to_owned())
            .collect();
        let bass = played.and_then(|key| values.iter().position(|value| value == key).map(|at| (key, at)));
        let Some((key, selected)) = bass else {
            values.insert(0, NO_BASS.0.to_owned());
            let mut labels = values.clone();
            labels[0] = NO_BASS.1.to_owned();
            return Self { presets: Choice { values, labels, selected: 0 }, draft: model::defaults(), lit: false };
        };
        let mut draft = presets.get(key).and_then(|preset| preset.as_object().cloned()).unwrap_or_default();
        model::hydrate(&mut draft);
        Self { presets: Choice { values, labels: Vec::new(), selected }, draft, lit: true }
    }
}

/// A knob of the BASS panel: the preset setting it edits, its label, how it
/// reads, its range and what its tooltip says.
#[derive(Debug, Clone, Copy)]
pub struct BassControl {
    pub path: &'static str,
    pub label: &'static str,
    pub format: Format,
    pub spec: Spec,
    pub unit: &'static str,
    pub help: &'static str,
}

const OCTAVE: BassControl = BassControl {
    path: model::PRESET_OCTAVE,
    label: "Octave",
    format: Format::SignedPlain,
    spec: Spec::knob(-2.0, 2.0, 1.0, 0.0),
    unit: "",
    help: "the preset's octave, -2 to +2: every oscillator moves with the first",
};

const GLIDE: BassControl = BassControl {
    path: "voice.glide",
    label: "Glide",
    format: Format::Fmt,
    spec: Spec::knob(0.0, GLIDE_MAX, 0.001, 0.0),
    unit: "s",
    help: "how long a note takes to slide from the one before it (a mono or legato preset)",
};

const ACCENT: BassControl = BassControl {
    path: "voice.accent",
    label: "Accent",
    format: Format::Fmt,
    spec: Spec::knob(0.0, 1.0, 0.01, 0.0),
    unit: "",
    help: "how much louder and brighter a loud note plays: the filter opens with the velocity",
};

const CUTOFF: BassControl = BassControl {
    path: "filter.freq",
    label: "Cutoff",
    format: Format::Freq,
    spec: Spec::knob(ordrumbox_dsp::MIN_FILTER_FREQ, ordrumbox_dsp::MAX_FILTER_FREQ, 1.0, 400.0).log_full_travel(),
    unit: "",
    help: "where the filter starts cutting, in Hz",
};

const RESONANCE: BassControl = BassControl {
    path: "filter.Q",
    label: "Q",
    format: Format::Fmt,
    spec: Spec::knob(ordrumbox_dsp::SYNTH_MIN_Q, ordrumbox_dsp::SYNTH_MAX_Q, 0.1, 1.0),
    unit: "",
    help: "how much the filter rings at its cutoff",
};

const ENV: BassControl = BassControl {
    path: "filterEnv.filterEnvelopeAmount",
    label: "Env",
    format: Format::Fmt,
    spec: Spec::knob(0.0, 1.0, 0.01, 0.0),
    unit: "",
    help: "how far the filter envelope opens the filter",
};

const DECAY: BassControl = BassControl {
    path: "filterEnv.decay",
    label: "Decay",
    format: Format::Fmt,
    spec: Spec::knob(0.001, DECAY_MAX, 0.001, 0.2).log_full_travel(),
    unit: "s",
    help: "how fast the filter envelope closes the filter after the attack: short, a pluck",
};

const SAT: BassControl = BassControl {
    path: "filter.drive",
    label: "Sat",
    format: Format::Fmt,
    spec: Spec::knob(0.0, 1.0, 0.01, 0.0),
    unit: "",
    help: "the filter's drive: how hard the sound is pushed into it",
};

/// The first row, after the preset: how the preset is played.
pub(super) const BASS_ROW_1: [BassControl; 3] = [OCTAVE, GLIDE, ACCENT];

/// The second row: the filter, its envelope and its drive.
pub(super) const BASS_ROW_2: [BassControl; 5] = [CUTOFF, RESONANCE, ENV, DECAY, SAT];

/// Knobs of a row of the BASS panel: the preset's screen takes two.
const BASS_SLOTS: i32 = 5;

/// The control of `path`, if the panel has one.
#[must_use]
pub fn bass_control(path: &str) -> Option<&'static BassControl> {
    BASS_ROW_1.iter().chain(BASS_ROW_2.iter()).find(|control| control.path == path)
}

/// The BASS panel under the synth cartridge: the preset on a screen, then
/// its two rows of knobs, greyed out while the track does not play a BASS
/// preset. The preset screen stays live: picking one plays it on the track.
pub(super) fn bass_panel(rows: &mut Rows, view: &TrackView) {
    let s = rows.scale;
    rows.group("BASS", |rows| {
        // The preset screen takes the first two slots; its label lines up
        // with the knobs' under it.
        let first = rows.slot(0, BASS_SLOTS);
        let third = rows.slot(2, BASS_SLOTS);
        let screen = Rect::new(first.x, first.y, third.x - first.x, first.h);
        let preset = view.bass.presets.kind();
        rows.slot_choice(screen, "Preset", None, Some(Id::BassPreset), preset);

        // The knobs stay in place when the track plays no BASS preset.
        let knobs = rows.items.len();
        for (i, control) in BASS_ROW_1.iter().enumerate() {
            let slot = rows.slot(2 + i as i32, BASS_SLOTS);
            push_knob(rows, slot, view, control);
        }
        rows.y += knob_row_h(s) + 4 * s;
        let second_row: Vec<_> = BASS_ROW_2
            .iter()
            .map(|control| {
                let value = value_of(&view.bass.draft, control);
                let text = control.format.value(value, control.unit);
                (Id::BassKnob(control.path), control.spec, value, control.label, text, false)
            })
            .collect();
        rows.knob_bar(second_row, BASS_SLOTS);
        if !view.bass.lit {
            grey_out(&mut rows.items[knobs..]);
        }
    });
}

/// A knob of the first row, in `slot`.
fn push_knob(rows: &mut Rows, slot: Rect, view: &TrackView, control: &BassControl) {
    let value = value_of(&view.bass.draft, control);
    let text = control.format.value(value, control.unit);
    let kind = Kind::Value { spec: control.spec, value, label: Some(control.label.to_owned()), text, lfo: false };
    rows.items.push(Item::new(Some(Id::BassKnob(control.path)), slot, kind));
}

/// The value of `control` in the preset's `draft`, or what it plays without one.
fn value_of(draft: &Object, control: &BassControl) -> f64 {
    model::number(draft, control.path)
        .or_else(|| model::extra_value(draft, control.path))
        .or(control.spec.default)
        .unwrap_or(control.spec.min)
}
