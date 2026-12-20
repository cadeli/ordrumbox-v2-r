//! The tables the editors read: tabs, effects, settings, ranges and labels.

use super::note::note_default;
use crate::control::Format;
use ordrumbox_engine::kit::edit::SampleField;

use ordrumbox_core::arp::MAX_OCTAVES;
use ordrumbox_core::note::{MAX_LENGTH_STEPS, MAX_SHIFT_STEPS, MIN_EDIT_LENGTH_STEPS};
use ordrumbox_core::pattern::GROOVE_AMOUNT_RANGE;
use ordrumbox_core::track;
use ordrumbox_core::track::{
    COMP_ATTACK_MS_RANGE, COMP_RATIO_RANGE, COMP_RELEASE_MS_RANGE, COMP_THRESHOLD_DB_RANGE, DELAY_FEEDBACK_RANGE,
    DUCK_RELEASE_MS_RANGE, EQ_GAIN_DB_RANGE, EQ_MID_HZ_RANGE, MAX_CHOKE_GROUPS, MAX_FILTER_FREQ, MAX_FILTER_Q,
    MAX_STEPS_PER_BEAT, MIN_FILTER_FREQ, MIN_FILTER_Q, SATURATION_OUTPUT_DB_RANGE, SATURATION_SPLIT_HZ_RANGE,
};
use ordrumbox_core::{DelayType, FilterType, Groove, LineSeed, Note, ReverbType, SaturationType};
use ordrumbox_engine::kit::DEFAULT_DECAY_MS;
use ordrumbox_engine::kit::edit::{DECAY_RANGE, GAIN_RANGE, TRANSPOSE_RANGE};
use ordrumbox_logic::generate;

/// An effect: the setting its on / off button reads and writes, its name,
/// its controls row by row, its type, and how its button switches it.
#[derive(Debug)]
pub struct FxDef {
    pub key: &'static str,
    pub label: &'static str,
    /// What its LED does, for the hover help.
    pub help: &'static str,
    pub controls: &'static [&'static [&'static str]],
    /// The setting of the effect's type, shown on its cartridge's screen
    /// (the filter's is the one its LED reads).
    pub fx_type: Option<FxType>,
    pub switch: FxSwitch,
}

/// How an effect's on / off button reads and writes its setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FxSwitch {
    /// On while its amount is above 0 (and its type, if any, is not `none`);
    /// the button turns it on at `on_value`.
    Amount { on_value: f64 },
    /// The filter: on while its type is not the allpass bypass.
    FilterBypass,
    /// The equalizer: a switch of its own, its gains kept while it is off.
    Flag,
}

/// An effect's type: its setting, and the type its LED turns it on at when
/// it has none (`none`, or the filter's `allpass`, which its list does not
/// offer: the LED switches the effect, not its type).
#[derive(Debug, Clone, Copy)]
pub struct FxType {
    pub key: &'static str,
    pub default: &'static str,
}

impl FxDef {
    /// Whether `key` is one of the effect's controls.
    #[must_use]
    pub fn has_control(&self, key: &str) -> bool {
        self.controls.iter().any(|row| row.contains(&key))
    }

    /// The setting of the effect's type.
    #[must_use]
    pub fn type_key(&self) -> Option<&'static str> {
        self.fx_type.map(|t| t.key)
    }
}

/// Effect `i` of [`FX_DEFS`] (a widget's index).
#[must_use]
pub fn fx_def(i: u8) -> Option<&'static FxDef> {
    FX_DEFS.get(usize::from(i))
}

/// The effect whose type is setting `key`.
#[must_use]
pub fn fx_of_type(key: &str) -> Option<&'static FxDef> {
    FX_DEFS.iter().find(|fx| fx.type_key() == Some(key))
}

/// How many effects the FX tab has.
pub const FX_COUNT: usize = 7;

pub static FX_DEFS: [FxDef; FX_COUNT] = [
    FxDef {
        key: "reverbMix",
        label: "Reverb",
        help: "the room around the sound, lit when on",
        controls: &[&["reverbMix", "reverbType"]],
        fx_type: Some(FxType { key: "reverbType", default: "room" }),
        switch: FxSwitch::Amount { on_value: 0.5 },
    },
    FxDef {
        key: "delayMix",
        label: "Delay",
        help: "echoes of the sound, lit when on",
        controls: &[&["delayMix", "delayBeats", "delayFeedback", "delayType"]],
        fx_type: Some(FxType { key: "delayType", default: "tape" }),
        switch: FxSwitch::Amount { on_value: 0.5 },
    },
    FxDef {
        key: "saturationMix",
        label: "Saturation",
        help: "drive and grit, lit when on",
        controls: &[
            &["saturationMix", "saturationBias", "saturationTone", "saturationSplitHz"],
            &["saturationBlend", "saturationOutputDb", "bitcrush", "hardClip", "saturationType"],
        ],
        fx_type: Some(FxType { key: "saturationType", default: "soft" }),
        switch: FxSwitch::Amount { on_value: 0.5 },
    },
    // On at full mix: a plain compressor; less mixes it in parallel. Two rows,
    // its levels then its times, so the strips need four slots, not five.
    FxDef {
        key: "compMix",
        label: "Compressor",
        help: "turns loud parts down, lit when on",
        controls: &[&["compMix", "compThresholdDb", "compRatio"], &["compAttackMs", "compReleaseMs"]],
        fx_type: None,
        switch: FxSwitch::Amount { on_value: 1.0 },
    },
    // Another track's sound ducks this one's volume and keys its compressor.
    FxDef {
        key: "duckAmount",
        label: "Sidechain",
        help: "another track's sound turns this one down, lit when on",
        controls: &[&["duckAmount", "duckReleaseMs", "sidechainSource"]],
        fx_type: None,
        switch: FxSwitch::Amount { on_value: 0.5 },
    },
    FxDef {
        key: "filterType",
        label: "Filter",
        help: "cuts lows or highs, lit when on",
        controls: &[&["filterType", "filterSlope", "filterCutoff", "filterQ"]],
        fx_type: Some(FxType { key: "filterType", default: "lowpass" }),
        switch: FxSwitch::FilterBypass,
    },
    // On when it is switched on and a band is off 0 dB.
    FxDef {
        key: "eqOn",
        label: "EQ",
        help: "turns lows, mids and highs up or down, lit when on",
        controls: &[&["eqLowDb", "eqMidDb", "eqMidHz", "eqHighDb"]],
        fx_type: None,
        switch: FxSwitch::Flag,
    },
];

/// The filter types as their buttons are labelled (the font has no curves).
pub const FILTER_ICONS: [&str; 4] = ["LP", "HP", "BP", "NT"];
/// Cutoff a filter gets when switched on from its 20 Hz default, Hz (a
/// lowpass at 20 Hz is silence).
pub const FILTER_ON_CUTOFF: f64 = 1_000.0;

/// Delay time multipliers, in beats, and their labels.
pub(super) const DELAY_TIME_VALUES: [&str; 7] = ["0.0625", "0.125", "0.25", "0.5", "1", "2", "4"];
pub(super) const DELAY_TIME_LABELS: [&str; 7] = ["1/16", "1/8", "1/4", "1/2", "1", "2", "4"];

/// Filter slopes, dB per octave, and their labels.
pub(super) const FILTER_SLOPE_VALUES: [&str; 2] = ["12", "24"];
pub(super) const FILTER_SLOPE_LABELS: [&str; 2] = ["12 dB", "24 dB"];

/// Selects of a track setting whose values are numbers (written as numbers;
/// an empty value is none).
pub const NUMERIC_SELECTS: [&str; 3] = ["delayBeats", "filterSlope", "chokeGroup"];

/// What the groove select shows for a groove that is none of the presets.
pub const CUSTOM_GROOVE: &str = "Custom";
/// What a track's groove select shows when the track plays its pattern's groove.
pub const PATTERN_GROOVE: &str = "Pattern";

/// The groove presets, then `Custom`: what the pattern's groove select offers.
#[must_use]
pub fn groove_names() -> Vec<String> {
    Groove::preset_names().chain(std::iter::once(CUSTOM_GROOVE)).map(str::to_owned).collect()
}

/// What groove select shows for `groove`: its preset, else `Custom`.
#[must_use]
pub fn groove_name(groove: &Groove) -> &'static str {
    groove.preset_name().unwrap_or(CUSTOM_GROOVE)
}

/// The names of `types` but `off`, the one the panel's switch stands for.
fn names<T: Copy + PartialEq>(types: &[T], off: T, name: fn(T) -> &'static str) -> Vec<String> {
    types.iter().filter(|t| **t != off).map(|t| name(*t).to_owned()).collect()
}

/// What a select of a track setting offers: values and labels.
pub fn track_select_options(key: &str) -> (Vec<String>, Vec<String>) {
    let list = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    match key {
        "reverbType" => (names(ReverbType::ALL, ReverbType::None, ReverbType::name), Vec::new()),
        "delayBeats" => (list(&DELAY_TIME_VALUES), list(&DELAY_TIME_LABELS)),
        "filterSlope" => (list(&FILTER_SLOPE_VALUES), list(&FILTER_SLOPE_LABELS)),
        // Allpass and none are the panel's switch, not a type.
        "filterType" => (names(FilterType::ALL, FilterType::Allpass, FilterType::name), Vec::new()),
        "delayType" => (names(DelayType::ALL, DelayType::None, DelayType::name), Vec::new()),
        "saturationType" => (SaturationType::ALL.iter().map(|t| t.name().to_owned()).collect(), Vec::new()),
        "chokeGroup" => {
            let groups = (1..=MAX_CHOKE_GROUPS).map(|g| g.to_string());
            let values = std::iter::once(String::new()).chain(groups.clone()).collect();
            (values, std::iter::once("off".to_owned()).chain(groups).collect())
        }
        // The pattern's groove first: what a track plays without one of its own.
        "groove" => (std::iter::once(PATTERN_GROOVE.to_owned()).chain(groove_names()).collect(), Vec::new()),
        "autoVariant" => {
            // Every melodic variant (a bass track plays the bass ones, a chord track the others).
            let mut names = vec![String::new()];
            for name in ["bass", "melody"].into_iter().flat_map(generate::variant_names) {
                if !names.iter().any(|n| n == name) {
                    names.push(name.to_owned());
                }
            }
            (names, Vec::new())
        }
        _ => (Vec::new(), Vec::new()),
    }
}

/// A target of the modulation tab: the setting (its key, label, range and
/// step) and its LFO's key.
#[derive(Debug)]
pub struct LfoTarget {
    pub prop: Prop,
    pub lfo_key: &'static str,
}

/// Target `i` of [`LFO_TARGETS`] (a widget's index).
#[must_use]
pub fn lfo_target(i: u8) -> Option<&'static LfoTarget> {
    LFO_TARGETS.get(usize::from(i))
}

/// The settings that take an LFO (track props, then the knob bar's).
pub static LFO_TARGETS: [LfoTarget; 5] = [
    LfoTarget { prop: CUTOFF, lfo_key: "filterCutoffLfo" },
    LfoTarget { prop: RESONANCE, lfo_key: "filterQLfo" },
    LfoTarget { prop: VOLUME, lfo_key: "volumeLfo" },
    LfoTarget { prop: PAN, lfo_key: "panLfo" },
    LfoTarget { prop: TRANSPOSE, lfo_key: "transposeLfo" },
];

/// The LFO key of a setting, if it takes one.
pub fn lfo_key(key: &str) -> Option<&'static str> {
    LFO_TARGETS.iter().find(|t| t.prop.key == key).map(|t| t.lfo_key)
}

/// A value setting of the track editor: key, label, range, step, format,
/// and whether it is a count (a whole number of things: a stepper in a row).
#[derive(Debug, Clone, Copy)]
pub struct Prop {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub format: Format,
    pub count: bool,
}

pub(super) const fn prop(
    key: &'static str,
    label: &'static str,
    min: f64,
    max: f64,
    step: f64,
    format: Format,
) -> Prop {
    Prop { key, label, min, max, step, format, count: false }
}

/// A count, one by one: shown as a stepper in a row.
pub(super) const fn count(key: &'static str, label: &'static str, min: f64, max: f64, format: Format) -> Prop {
    Prop { key, label, min, max, step: 1.0, format, count: true }
}

/// The effect knobs.
pub const FX_KNOBS: [Prop; 24] = [
    prop("reverbMix", "Mix", 0.0, 1.0, 0.01, Format::Plain),
    prop("delayMix", "Mix", 0.0, 1.0, 0.01, Format::Plain),
    prop("delayFeedback", "Feedback", DELAY_FEEDBACK_RANGE.0, DELAY_FEEDBACK_RANGE.1, 0.01, Format::Plain),
    prop("saturationMix", "Drive", 0.0, 1.0, 0.01, Format::Plain),
    prop("saturationBias", "Bias", 0.0, 1.0, 0.01, Format::Plain),
    prop("saturationTone", "Tone", -1.0, 1.0, 0.01, Format::TwoDecimals),
    prop("saturationSplitHz", "Split", SATURATION_SPLIT_HZ_RANGE.0, SATURATION_SPLIT_HZ_RANGE.1, 1.0, Format::Freq),
    prop("saturationBlend", "Mix", 0.0, 1.0, 0.01, Format::Plain),
    prop(
        "saturationOutputDb",
        "Output",
        SATURATION_OUTPUT_DB_RANGE.0,
        SATURATION_OUTPUT_DB_RANGE.1,
        GAIN_STEP_DB,
        Format::SignedDecibels,
    ),
    prop("bitcrush", "Crush", 0.0, 1.0, 0.01, Format::Plain),
    prop("hardClip", "Clip", 0.0, 1.0, 0.01, Format::Plain),
    prop("compMix", "Mix", 0.0, 1.0, 0.01, Format::Plain),
    prop("compThresholdDb", "Thresh", COMP_THRESHOLD_DB_RANGE.0, COMP_THRESHOLD_DB_RANGE.1, 0.5, Format::Decibels),
    prop("compRatio", "Ratio", COMP_RATIO_RANGE.0, COMP_RATIO_RANGE.1, 0.1, Format::Ratio),
    prop("compAttackMs", "Attack", COMP_ATTACK_MS_RANGE.0, COMP_ATTACK_MS_RANGE.1, 0.1, Format::FineMillis),
    prop("compReleaseMs", "Release", COMP_RELEASE_MS_RANGE.0, COMP_RELEASE_MS_RANGE.1, 1.0, Format::FineMillis),
    prop("duckAmount", "Duck", 0.0, 1.0, 0.01, Format::Plain),
    prop("duckReleaseMs", "Release", DUCK_RELEASE_MS_RANGE.0, DUCK_RELEASE_MS_RANGE.1, 1.0, Format::FineMillis),
    CUTOFF,
    RESONANCE,
    eq_gain("eqLowDb", "Low"),
    eq_gain("eqMidDb", "Mid"),
    prop("eqMidHz", "Mid Freq", EQ_MID_HZ_RANGE.0, EQ_MID_HZ_RANGE.1, 1.0, Format::Freq),
    eq_gain("eqHighDb", "High"),
];

/// The gain of a band of the equalizer.
const fn eq_gain(key: &'static str, label: &'static str) -> Prop {
    prop(key, label, EQ_GAIN_DB_RANGE.0, EQ_GAIN_DB_RANGE.1, GAIN_STEP_DB, Format::SignedDecibels)
}

/// The step of an equalizer gain and of the saturation's output, dB.
pub const GAIN_STEP_DB: f64 = 0.5;

/// The settings an LFO also moves, in their tables: the filter's, then the knob bar's.
const CUTOFF: Prop = prop("filterCutoff", "Cutoff", MIN_FILTER_FREQ, MAX_FILTER_FREQ, 1.0, Format::Freq);
const RESONANCE: Prop = prop("filterQ", "Q", MIN_FILTER_Q, MAX_FILTER_Q, 0.01, Format::Fixed2);
const VOLUME: Prop = prop("volume", "Volume", track::VOLUME_RANGE.0, track::VOLUME_RANGE.1, 0.01, Format::Percent);
const PAN: Prop = prop("pan", "Pan", track::PAN_RANGE.0, track::PAN_RANGE.1, 0.01, Format::TwoDecimals);
const TRANSPOSE: Prop =
    prop("transpose", "Transpose", track::TRANSPOSE_RANGE.0, track::TRANSPOSE_RANGE.1, 1.0, Format::SignedPlain);

/// Labels of the effect rows that are not knobs: an effect's type is
/// "Type"; a switch or a select shows its [`switch_label`]; a key with no
/// label shows itself.
pub fn fx_label(key: &'static str) -> &'static str {
    match key {
        "delayBeats" => "Beats",
        "filterSlope" => "Slope",
        "sidechainSource" => "Key",
        "chokeGroup" => "Choke",
        _ if fx_of_type(key).is_some() => "Type",
        _ => switch_label(key).unwrap_or(key),
    }
}

/// The track's switches and selects that are no row of the generation
/// tables, and their labels.
pub const SWITCH_LABELS: [(&str, &str); 5] =
    [("mono", "Mono"), ("legato", "Legato"), ("autoMode", "Evolve"), ("composeLock", "Lock"), ("groove", "Groove")];

/// The label of the track's switch or select `key`, of [`SWITCH_LABELS`] or
/// of the generation tables: what its row, its entry's title and the
/// history say.
#[must_use]
pub fn switch_label(key: &str) -> Option<&'static str> {
    let rows = GENERATION_GROOVY.iter().chain(&GENERATION_ENGINE).filter_map(|row| match row {
        GenerationRow::Toggle(k, label) | GenerationRow::Select(k, label) => Some((*k, *label)),
        GenerationRow::Slider(_) => None,
    });
    SWITCH_LABELS.into_iter().chain(rows).find_map(|(k, label)| (k == key).then_some(label))
}

/// The knob bar (volume, pan, pitch, decay) and its units.
pub const KNOB_BAR: [(Prop, &str); 4] = [
    (VOLUME, "%"),
    (PAN, ""),
    (TRANSPOSE, "st"),
    (prop(DECAY_KEY, "Decay", DECAY_RANGE.0, DECAY_RANGE.1, 10.0, Format::Millis), ""),
];

/// The knob bar's decay: not a field of the track, but its sample's decay.
pub const DECAY_KEY: &str = "decay";

/// Generation tab, shown while auto is off.
pub const GENERATION_MANUAL: [Prop; 3] = [
    prop("hitVariation", "Hit Variation", 0.0, 100.0, 1.0, Format::Chance),
    prop("noteVariation", "Note Variation", 0.0, 100.0, 1.0, Format::Chance),
    prop("probability", "Probability", 0.0, 1.0, 0.01, Format::Percent),
];

/// A row of the Groovy / Engine sub-tabs.
#[derive(Debug, Clone, Copy)]
pub enum GenerationRow {
    Slider(Prop),
    Toggle(&'static str, &'static str),
    Select(&'static str, &'static str),
}

pub const GENERATION_GROOVY: [GenerationRow; 8] = [
    GenerationRow::Slider(prop("autoHitVariation", "Hit Variation", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoPitchChance", "Pitch", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoVelocityChance", "Velocity", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoSilenceChance", "Silence", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoFillChance", "Fill", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoGhostChance", "Ghost", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(count("pitchRange", "Pitch Range", 1.0, 24.0, Format::Plain)),
    GenerationRow::Toggle("pitchScaleLock", "Scale Lock"),
];

pub const GENERATION_ENGINE: [GenerationRow; 8] = [
    GenerationRow::Slider(prop("autoNoteVariation", "Note Variation", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoRetriggerChance", "Retrigger", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoEuclideanChance", "Euclidean", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoNoteProbabilityChance", "Probability", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoNoteProbabilityRange", "Depth", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Slider(prop("autoArpChance", "Arpeggio", 0.0, 100.0, 1.0, Format::Chance)),
    GenerationRow::Select("autoVariant", "Variant"),
    GenerationRow::Slider(prop("autoDensity", "Density", -1.0, 1.0, 0.01, Format::Density)),
];

/// The Compose sub-tab: how a drum track plays its style's part.
pub const GENERATION_COMPOSE: [Prop; 7] = [
    count("composeHitsPerMeasure", "Measure Hits", 0.0, 32.0, Format::Plain),
    prop("composeComplexity", "Complexity", 0.0, 100.0, 1.0, Format::Plain),
    prop("composeSyncopation", "Syncopation", 0.0, 100.0, 1.0, Format::Plain),
    prop("composeCoupling", "Coupling", -100.0, 100.0, 1.0, Format::Plain),
    prop("composeVariation", "Drift", 0.0, 100.0, 1.0, Format::Plain),
    prop("composeStyleWeight", "Style Weight", 0.0, 100.0, 1.0, Format::Plain),
    count("composeSeed", "Seed", 0.0, LineSeed::MAX as f64, Format::Seed),
];

/// The loop tab.
pub const LOOP_PROPS: [Prop; 3] = [
    count("stepsPerBeat", "Steps per Beat", 1.0, MAX_STEPS_PER_BEAT as f64, Format::Plain),
    // The knob stops at 128 steps; a file or a tool may set a loop up to
    // `track::MAX_LOOP_STEPS`.
    count("loopLength", "Loop Length", 1.0, 128.0, Format::Plain),
    prop("grooveAmount", "Amount", GROOVE_AMOUNT_RANGE.0, GROOVE_AMOUNT_RANGE.1, 0.01, Format::Plain),
];

/// The titles of the note editor's cards after the note's own, one a group of [`NOTE_GROUPS`].
pub const NOTE_CARDS: [&str; 5] = ["TRIGGER", "RETRIGGER", "EUCLIDEAN", "ARPEGGIO", "TIMING"];

/// The note editor's knobs and their units.
pub const NOTE_KNOBS: [(Prop, &str); 4] = [
    (prop("velocity", "Velocity", 0.0, 1.0, 0.01, Format::Percent), "%"),
    (prop("pitch", "Pitch", -24.0, 24.0, 1.0, Format::SignedPlain), "st"),
    (prop("pan", "Pan", -1.0, 1.0, 0.01, Format::TwoDecimals), ""),
    // In steps of the track, as far as a note may last: a logarithmic knob (`note.rs`).
    (prop(LENGTH_KEY, "Length", MIN_EDIT_LENGTH_STEPS, MAX_LENGTH_STEPS, 0.25, Format::TwoDecimals), ""),
];

/// A control of a note editor card: a fader for a value that runs on, a
/// spin for a whole number or a choice (the arpeggio's scale and direction).
#[derive(Debug, Clone, Copy)]
pub enum NoteRow {
    Fader(Prop),
    Count(Prop),
    Select(&'static str, &'static str),
}

impl NoteRow {
    /// The setting's key.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        match self {
            Self::Fader(p) | Self::Count(p) => p.key,
            Self::Select(key, _) => key,
        }
    }

    /// The setting's label.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Fader(p) | Self::Count(p) => p.label,
            Self::Select(_, label) => label,
        }
    }

    /// The setting's range, when it is a number.
    #[must_use]
    pub const fn prop(&self) -> Option<&Prop> {
        match self {
            Self::Fader(p) | Self::Count(p) => Some(p),
            Self::Select(..) => None,
        }
    }
}

/// A note's chance, 0–1, shown as a percentage.
pub(super) const fn note_chance(key: &'static str, label: &'static str) -> NoteRow {
    NoteRow::Fader(prop(key, label, 0.0, 1.0, 0.01, Format::Percent))
}

pub(super) const fn note_count(key: &'static str, label: &'static str, min: f64, max: f64) -> NoteRow {
    NoteRow::Count(count(key, label, min, max, Format::TwoDecimals))
}

/// The controls of each note card, under its title of [`NOTE_CARDS`].
pub const NOTE_GROUPS: [&[NoteRow]; NOTE_CARDS.len()] = [
    &[
        note_count("cycle", "Cycle", 1.0, 16.0),
        note_count("cycleOffset", "Offset", 0.0, 15.0),
        note_chance("probability", "Probability"),
    ],
    &[
        note_count("retriggerCount", "Retrigger", 1.0, 16.0),
        note_count("retriggerRate", "Rate", 1.0, 16.0),
        note_chance("retriggerProbability", "Probability"),
        NoteRow::Fader(prop("retriggerFade", "Fade", 0.0, 1.0, 0.01, Format::Percent)),
    ],
    &[note_count("euclideanPulses", "Pulses", 0.0, 16.0), note_count("euclideanRotation", "Rotation", 0.0, 15.0)],
    &[
        NoteRow::Select("arpScale", "Scale"),
        NoteRow::Select("arpDirection", "Direction"),
        note_count("arpRange", "Range", 0.0, 12.0),
        note_count("arpOctaves", "Octaves", 1.0, MAX_OCTAVES as f64),
    ],
    &[NoteRow::Fader(prop("shiftSteps", "Shift", -MAX_SHIFT_STEPS, MAX_SHIFT_STEPS, 0.01, Format::Percent))],
];

/// The key of a note's length, in steps.
pub const LENGTH_KEY: &str = "lengthSteps";

/// The longest note the lane sets, in steps: its bars are linear, and a
/// longer note fills its bar (the knob and the piano roll set it).
pub const MAX_LENGTH_LANE_STEPS: f64 = 16.0;

/// The lane's length: the knob's, on a shorter linear range.
const LENGTH_LANE: Prop =
    prop(LENGTH_KEY, "Length", MIN_EDIT_LENGTH_STEPS, MAX_LENGTH_LANE_STEPS, 0.25, Format::TwoDecimals);

/// Whether the knob of `prop` turns on a logarithmic scale: the length's,
/// whose range spans twelve octaves.
#[must_use]
pub fn is_log_knob(prop: &Prop) -> bool {
    prop.key == LENGTH_KEY
}

/// The note editor's setting of key `key`: a knob's, a fader's or a spin's.
#[must_use]
pub fn note_prop(key: &str) -> Option<&'static Prop> {
    let knobs = NOTE_KNOBS.iter().map(|(prop, _)| prop);
    let rows = NOTE_GROUPS.iter().flat_map(|rows| rows.iter()).filter_map(NoteRow::prop);
    knobs.chain(rows).chain(LOCK_PROPS.iter()).find(|prop| prop.key == key)
}

/// The setting of lane `lane` of [`LANES`], with the range its bars span.
#[must_use]
pub fn lane_prop(lane: usize) -> Option<&'static Prop> {
    let (key, _) = LANES.get(lane)?;
    if *key == LENGTH_KEY { Some(&LENGTH_LANE) } else { note_prop(key) }
}

/// The note settings the grid's lane shows, one bar per step: their keys
/// (settings of the note editor) and the labels of their tabs.
pub const LANES: [(&str, &str); 10] = [
    ("velocity", "VELOCITY"),
    ("probability", "CHANCE"),
    ("retriggerCount", "RETRIG"),
    ("pan", "PAN"),
    ("pitch", "PITCH"),
    (LENGTH_KEY, "LENGTH"),
    ("shiftSteps", "SHIFT"),
    ("filterLock", "FILTER"),
    ("reverbLock", "REVERB"),
    ("delayLock", "DELAY"),
];

/// The parameter locks of a note: set in the lane only, each bar a lock, no
/// bar none. Painting a bar to the bottom clears the lock.
pub const LOCK_PROPS: [Prop; 3] = [
    prop("filterLock", "Filter", 0.0, 1.0, 0.01, Format::Percent),
    prop("reverbLock", "Reverb", 0.0, 1.0, 0.01, Format::Percent),
    prop("delayLock", "Delay", 0.0, 1.0, 0.01, Format::Percent),
];

/// Whether `prop` is a parameter lock, which a note may not have.
#[must_use]
pub fn is_lock(prop: &Prop) -> bool {
    LOCK_PROPS.iter().any(|lock| lock.key == prop.key)
}

/// The value of lane setting `prop` of `note`; `None` for a lock it has not set.
#[must_use]
pub fn note_lane_value(note: &Note, prop: &Prop) -> Option<f64> {
    if is_lock(prop) { note.field(prop.key).and_then(|v| v.as_f64()) } else { Some(note_value(note, prop)) }
}

/// The value of note setting `prop` of `note`, else its default.
#[must_use]
pub fn note_value(note: &Note, prop: &Prop) -> f64 {
    note.field(prop.key).and_then(|v| v.as_f64()).unwrap_or_else(|| note_default(prop.key, prop.min))
}

/// Kit editor knobs: field, label, range, step, format, unit, default, and
/// whether its travel is logarithmic.
pub const KIT_KNOBS: [(SampleField, Prop, &str, f64, bool); 3] = [
    (SampleField::Gain, prop("gain", "Gain", GAIN_RANGE.0, GAIN_RANGE.1, 0.1, Format::Fixed1), "dB", 0.0, false),
    (
        SampleField::Transpose,
        prop("transpose", "Transpose", TRANSPOSE_RANGE.0, TRANSPOSE_RANGE.1, 0.1, Format::SignedFixed1),
        "st",
        0.0,
        false,
    ),
    (
        SampleField::Decay,
        prop(DECAY_KEY, "Decay", DECAY_RANGE.0, DECAY_RANGE.1, 10.0, Format::Millis),
        "",
        DEFAULT_DECAY_MS,
        true,
    ),
];

/// The playback knobs of a sample, in rows of [`SHAPE_SLOTS`]: field, label, step (the
/// sample's length is the range of the start, the end and the loop's points).
pub const SHAPE_KNOBS: [(SampleField, &str, f64); 6] = [
    (SampleField::Start, "Start", 1.0),
    (SampleField::End, "End", 1.0),
    (SampleField::Attack, "Attack", 1.0),
    (SampleField::Hold, "Hold", 5.0),
    (SampleField::LoopStart, "Loop in", 1.0),
    (SampleField::LoopEnd, "Loop out", 1.0),
];

/// Knobs in a row of the playback knobs.
pub const SHAPE_SLOTS: usize = 4;

/// The playback switches of a sample: field, label.
pub const SHAPE_SWITCHES: [(SampleField, &str); 3] =
    [(SampleField::Reverse, "Reverse"), (SampleField::Loop, "Loop"), (SampleField::Gate, "Gate")];
