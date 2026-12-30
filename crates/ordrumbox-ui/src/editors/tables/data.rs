//! The literal tables of the editors: the effects, the knobs and rows of
//! each tab, the note cards and lanes, the kit's knobs.

use super::{
    DECAY_KEY, FX_COUNT, FxDef, FxSwitch, FxType, GenerationRow, LENGTH_KEY, LfoTarget, NOTE_CARDS, NoteRow, Prop,
    count, lfo_added, lfo_of, note_chance, note_count, prop,
};
use crate::control::Format;
use ordrumbox_core::LineSeed;
use ordrumbox_core::arp::MAX_OCTAVES;
use ordrumbox_core::effect_types::{MAX_FILTER_FREQ, MIN_FILTER_FREQ};
use ordrumbox_core::groove::GROOVE_AMOUNT_RANGE;
use ordrumbox_core::note::{MAX_LENGTH_STEPS, MAX_SHIFT_STEPS, MIN_EDIT_LENGTH_STEPS};
use ordrumbox_core::track;
use ordrumbox_core::track::{
    COMP_ATTACK_MS_RANGE, COMP_RATIO_RANGE, COMP_RELEASE_MS_RANGE, COMP_THRESHOLD_DB_RANGE, DELAY_FEEDBACK_RANGE,
    DUCK_RELEASE_MS_RANGE, EQ_GAIN_DB_RANGE, EQ_MID_HZ_RANGE, MAX_FILTER_Q, MAX_STEPS_PER_BEAT, MIN_FILTER_Q,
    SATURATION_OUTPUT_DB_RANGE, SATURATION_SPLIT_HZ_RANGE,
};
use ordrumbox_engine::kit::DEFAULT_DECAY_MS;
use ordrumbox_engine::kit::edit::{DECAY_RANGE, GAIN_RANGE, SampleField, TRANSPOSE_RANGE};
use ordrumbox_logic::editor::FX_ON_AMOUNT;

/// The effects of the FX tab, in the order the sound goes through them.
pub static FX_DEFS: [FxDef; FX_COUNT] = [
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
    FxDef {
        key: "saturationMix",
        label: "Saturation",
        help: "drive and grit, lit when on",
        controls: &[
            &["saturationMix", "saturationBias", "saturationTone", "saturationSplitHz"],
            &["saturationBlend", "saturationOutputDb", "bitcrush", "hardClip", "saturationType"],
        ],
        fx_type: Some(FxType { key: "saturationType", default: "soft" }),
        switch: FxSwitch::Amount { on_value: FX_ON_AMOUNT },
    },
    FxDef {
        key: "reverbMix",
        label: "Room",
        help: "the track's own reverb, lit when on",
        controls: &[&["reverbMix", "reverbType"]],
        fx_type: Some(FxType { key: "reverbType", default: "room" }),
        switch: FxSwitch::Amount { on_value: FX_ON_AMOUNT },
    },
    FxDef {
        key: "delayMix",
        label: "Delay",
        help: "echoes of the sound, lit when on",
        controls: &[&["delayMix", "delayBeats", "delayFeedback", "delayType"]],
        fx_type: Some(FxType { key: "delayType", default: "tape" }),
        switch: FxSwitch::Amount { on_value: FX_ON_AMOUNT },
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
];

/// The settings that take an LFO, in the order of the LFO tab.
pub static LFO_TARGETS: [LfoTarget; 11] = [
    lfo_added(CUTOFF, "filterCutoffLfo"),
    lfo_added(RESONANCE, "filterQLfo"),
    lfo_of(VOLUME, "volumeLfo"),
    lfo_added(PAN, "panLfo"),
    lfo_added(TRANSPOSE, "transposeLfo"),
    lfo_of(PROBABILITY, "probabilityLfo"),
    // From a closed hat to an open one: its whole range would hardly close.
    LfoTarget { swing: (60.0, 600.0), ..lfo_of(DECAY, "decayLfo") },
    lfo_of(prop("echoSend", "Echo", 0.0, 1.0, 0.01, Format::Percent), "echoSendLfo"),
    lfo_of(prop("reverbSend", "Reverb", 0.0, 1.0, 0.01, Format::Percent), "reverbSendLfo"),
    lfo_of(prop("delayMix", "Delay mix", 0.0, 1.0, 0.01, Format::Percent), "delayMixLfo"),
    lfo_of(DELAY_FEEDBACK, "delayFeedbackLfo"),
];

/// The effect knobs.
pub const FX_KNOBS: [Prop; 24] = [
    prop("reverbMix", "Mix", 0.0, 1.0, 0.01, Format::Percent),
    prop("delayMix", "Mix", 0.0, 1.0, 0.01, Format::Percent),
    DELAY_FEEDBACK,
    prop("saturationMix", "Drive", 0.0, 1.0, 0.01, Format::Percent),
    prop("saturationBias", "Bias", 0.0, 1.0, 0.01, Format::Percent),
    prop("saturationTone", "Tone", -1.0, 1.0, 0.01, Format::Percent),
    prop("saturationSplitHz", "Split", SATURATION_SPLIT_HZ_RANGE.0, SATURATION_SPLIT_HZ_RANGE.1, 1.0, Format::Freq),
    prop("saturationBlend", "Mix", 0.0, 1.0, 0.01, Format::Percent),
    prop(
        "saturationOutputDb",
        "Output",
        SATURATION_OUTPUT_DB_RANGE.0,
        SATURATION_OUTPUT_DB_RANGE.1,
        GAIN_STEP_DB,
        Format::SignedDecibels,
    ),
    prop("bitcrush", "Crush", 0.0, 1.0, 0.01, Format::Percent),
    prop("hardClip", "Clip", 0.0, 1.0, 0.01, Format::Percent),
    prop("compMix", "Mix", 0.0, 1.0, 0.01, Format::Percent),
    prop("compThresholdDb", "Thresh", COMP_THRESHOLD_DB_RANGE.0, COMP_THRESHOLD_DB_RANGE.1, 0.5, Format::Decibels),
    prop("compRatio", "Ratio", COMP_RATIO_RANGE.0, COMP_RATIO_RANGE.1, 0.1, Format::Ratio),
    prop("compAttackMs", "Attack", COMP_ATTACK_MS_RANGE.0, COMP_ATTACK_MS_RANGE.1, 0.1, Format::FineMillis),
    prop("compReleaseMs", "Release", COMP_RELEASE_MS_RANGE.0, COMP_RELEASE_MS_RANGE.1, 1.0, Format::FineMillis),
    prop("duckAmount", "Duck", 0.0, 1.0, 0.01, Format::Percent),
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
const DELAY_FEEDBACK: Prop =
    prop("delayFeedback", "Feedback", DELAY_FEEDBACK_RANGE.0, DELAY_FEEDBACK_RANGE.1, 0.01, Format::Percent);
const PROBABILITY: Prop = prop("probability", "Probability", 0.0, 1.0, 0.01, Format::Percent);
const DECAY: Prop = prop(DECAY_KEY, "Decay", DECAY_RANGE.0, DECAY_RANGE.1, 10.0, Format::Millis);
const CUTOFF: Prop = prop("filterCutoff", "Cutoff", MIN_FILTER_FREQ, MAX_FILTER_FREQ, 1.0, Format::Freq);
const RESONANCE: Prop = prop("filterQ", "Q", MIN_FILTER_Q, MAX_FILTER_Q, 0.01, Format::Fixed2);
const VOLUME: Prop = prop("volume", "Volume", track::VOLUME_RANGE.0, track::VOLUME_RANGE.1, 0.01, Format::Percent);
const PAN: Prop = prop("pan", "Pan", track::PAN_RANGE.0, track::PAN_RANGE.1, 0.01, Format::Pan);
const TRANSPOSE: Prop =
    prop("transpose", "Transpose", track::TRANSPOSE_RANGE.0, track::TRANSPOSE_RANGE.1, 1.0, Format::SignedPlain);

/// The track's switches and selects that are no row of the generation
/// tables, and their labels.
pub const SWITCH_LABELS: [(&str, &str); 6] = [
    ("mono", "Mono"),
    ("legato", "Legato"),
    ("autoMode", "Evolve"),
    ("autoVariant", "Variant"),
    ("composeLock", "Lock"),
    ("groove", "Groove"),
];

/// The knob bar (volume, pan, pitch, decay) and its units.
pub const KNOB_BAR: [(Prop, &str); 4] = [(VOLUME, "%"), (PAN, ""), (TRANSPOSE, "st"), (DECAY, "")];

/// Generation tab, shown while auto is off.
pub const GENERATION_MANUAL: [Prop; 3] = [
    prop("hitVariation", "Hit Variation", 0.0, 100.0, 1.0, Format::Chance),
    prop("noteVariation", "Note Variation", 0.0, 100.0, 1.0, Format::Chance),
    PROBABILITY,
];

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

pub const GENERATION_ENGINE: [Prop; 6] = [
    prop("autoNoteVariation", "Note Variation", 0.0, 100.0, 1.0, Format::Chance),
    prop("autoRetriggerChance", "Retrigger", 0.0, 100.0, 1.0, Format::Chance),
    prop("autoEuclideanChance", "Euclidean", 0.0, 100.0, 1.0, Format::Chance),
    prop("autoNoteProbabilityChance", "Probability", 0.0, 100.0, 1.0, Format::Chance),
    prop("autoNoteProbabilityRange", "Depth", 0.0, 100.0, 1.0, Format::Chance),
    prop("autoArpChance", "Arpeggio", 0.0, 100.0, 1.0, Format::Chance),
];

/// A melodic track's density (the Generate tab's simple view).
pub const GENERATION_DENSITY: Prop = prop("autoDensity", "Density", -1.0, 1.0, 0.01, Format::Density);

/// The Compose sub-tab: how a drum track plays its style's part.
pub const GENERATION_COMPOSE: [Prop; 7] = [
    count("composeHitsPerMeasure", "Measure Hits", 0.0, track::MAX_HITS_PER_MEASURE, Format::Plain),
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
    // Its row stops at the track's length.
    count("loopLength", "Loop Length", 1.0, track::MAX_LOOP_STEPS, Format::Plain),
    prop("grooveAmount", "Amount", GROOVE_AMOUNT_RANGE.0, GROOVE_AMOUNT_RANGE.1, 0.01, Format::Percent),
];

/// The note editor's knobs and their units.
pub const NOTE_KNOBS: [(Prop, &str); 4] = [
    (prop("velocity", "Velocity", 0.0, 1.0, 0.01, Format::Percent), "%"),
    (prop("pitch", "Pitch", -24.0, 24.0, 1.0, Format::SignedPlain), "st"),
    (prop("pan", "Pan", -1.0, 1.0, 0.01, Format::Pan), ""),
    // In steps of the track, as far as a note may last: a logarithmic knob (`note.rs`).
    (prop(LENGTH_KEY, "Length", MIN_EDIT_LENGTH_STEPS, MAX_LENGTH_STEPS, 0.25, Format::TwoDecimals), ""),
];

/// The controls of each note card, under its title of [`NOTE_CARDS`].
pub const NOTE_GROUPS: [&[NoteRow]; NOTE_CARDS.len()] = [
    &[
        note_count("cycle", "Cycle", 1.0, 16.0),
        note_count("cycleOffset", "Offset", 0.0, 15.0),
        note_chance("probability", "Probability"),
    ],
    &[
        note_count("retriggerCount", "Hits", 1.0, 16.0),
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

/// The note settings the grid's lane shows, one bar per step: their keys
/// (settings of the note editor) and the labels of their tabs.
pub const LANES: [(&str, &str); 14] = [
    ("velocity", "VELOCITY"),
    ("probability", "PROB"),
    ("retriggerCount", "RETRIG"),
    ("retriggerFade", "FADE"),
    ("cycle", "CYCLE"),
    ("euclideanPulses", "EUCLID"),
    ("arpRange", "ARP"),
    ("pan", "PAN"),
    ("pitch", "PITCH"),
    (LENGTH_KEY, "LENGTH"),
    ("shiftSteps", "SHIFT"),
    ("filterLock", "FILTER"),
    ("reverbLock", "ROOM"),
    ("delayLock", "DELAY"),
];

/// The lanes cut in two bands, one over the other: the setting of the top one
/// ([`LANES`]) and that of the bottom one, which shapes what the first does.
/// or goes with it.
pub const LANE_PAIRS: [(&str, &str); 5] = [
    ("retriggerCount", "retriggerRate"),
    ("retriggerFade", "retriggerProbability"),
    ("cycle", "cycleOffset"),
    ("euclideanPulses", "euclideanRotation"),
    ("arpRange", "arpOctaves"),
];

/// The parameter locks of a note: set in the lane only, each bar a lock, no
/// bar none. Painting a bar to the bottom clears the lock.
pub const LOCK_PROPS: [Prop; 3] = [
    prop("filterLock", "Filter", 0.0, 1.0, 0.01, Format::Percent),
    prop("reverbLock", "Room", 0.0, 1.0, 0.01, Format::Percent),
    prop("delayLock", "Delay", 0.0, 1.0, 0.01, Format::Percent),
];

/// Kit editor knobs: field, label, range, step, format, unit, default, and
/// whether its travel is logarithmic.
pub const KIT_KNOBS: [(SampleField, Prop, &str, f64, bool); 3] = [
    (SampleField::Gain, prop("gain", "Gain", GAIN_RANGE.0, GAIN_RANGE.1, 0.1, Format::Fixed1), "dB", 0.0, false),
    (
        SampleField::Transpose,
        prop("transpose", "Tune", TRANSPOSE_RANGE.0, TRANSPOSE_RANGE.1, 0.1, Format::SignedFixed1),
        "st",
        0.0,
        false,
    ),
    (SampleField::Decay, DECAY, "", DEFAULT_DECAY_MS, true),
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

/// The playback switches of a sample: field, label.
pub const SHAPE_SWITCHES: [(SampleField, &str); 3] =
    [(SampleField::Reverse, "Reverse"), (SampleField::Loop, "Loop"), (SampleField::Gate, "Gate")];
