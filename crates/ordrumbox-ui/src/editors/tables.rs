//! What the editors read: effects, settings, rows and labels, the lookups
//! on them, and the small constants; the big tables are in `data.rs`.

use super::note::note_default;
use super::values::{ArpChange, arp_direction, arp_octaves, arp_range, arp_value};
use crate::control::Format;
use crate::panel::LfoParam;
use ordrumbox_core::arp::ArpDirection;
use ordrumbox_core::json::Value;
use ordrumbox_core::note::MIN_EDIT_LENGTH_STEPS;
use ordrumbox_core::track::MAX_CHOKE_GROUPS;
use ordrumbox_core::{DelayType, FilterType, Groove, Note, ReverbType, SaturationType, Scales};
use ordrumbox_logic::generate;

mod data;

pub use data::{
    FX_DEFS, FX_KNOBS, GAIN_STEP_DB, GENERATION_COMPOSE, GENERATION_ENGINE, GENERATION_GROOVY, GENERATION_MANUAL,
    KIT_KNOBS, KNOB_BAR, LANE_PAIRS, LANES, LFO_TARGETS, LOCK_PROPS, LOOP_PROPS, NOTE_GROUPS, NOTE_KNOBS, SHAPE_KNOBS,
    SHAPE_SWITCHES, SWITCH_LABELS,
};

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

/// Whether the effect setting `key` is a knob, not a choice.
#[must_use]
pub fn is_fx_knob(key: &str) -> bool {
    FX_KNOBS.iter().any(|p| p.key == key)
}

/// How many effects the FX tab has.
pub const FX_COUNT: usize = 7;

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
pub(super) const FILTER_SLOPE_LABELS: [&str; 2] = ["12", "24"];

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
/// step), its LFO's key, the ends a new LFO swings between, and whether the
/// LFO is added to the setting (else it takes its place).
#[derive(Debug)]
pub struct LfoTarget {
    pub prop: Prop,
    pub lfo_key: &'static str,
    pub swing: (f64, f64),
    pub is_added: bool,
}

/// The LFO target of `prop`, which swings over its whole range in its place.
const fn lfo_of(prop: Prop, lfo_key: &'static str) -> LfoTarget {
    LfoTarget { swing: (prop.min, prop.max), prop, lfo_key, is_added: false }
}

/// The LFO target of `prop`, added to the track's own setting.
const fn lfo_added(prop: Prop, lfo_key: &'static str) -> LfoTarget {
    LfoTarget { is_added: true, ..lfo_of(prop, lfo_key) }
}

/// Target `i` of [`LFO_TARGETS`] (a widget's index).
#[must_use]
pub fn lfo_target(i: u8) -> Option<&'static LfoTarget> {
    LFO_TARGETS.get(usize::from(i))
}

/// The unit of knob `param` of the LFO of target `i`, its format's own apart:
/// the target's for its two ends.
#[must_use]
pub fn lfo_unit(i: u8, param: LfoParam) -> &'static str {
    match param {
        LfoParam::Phase => "",
        LfoParam::Min | LfoParam::Max => lfo_target(i)
            .and_then(|target| KNOB_BAR.iter().find(|(p, _)| p.key == target.prop.key))
            .map_or("", |(_, unit)| unit),
    }
}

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

/// The knob bar's decay: not a field of the track, but its sample's decay.
pub const DECAY_KEY: &str = "decay";

/// A row of the Groovy / Engine sub-tabs.
#[derive(Debug, Clone, Copy)]
pub enum GenerationRow {
    Slider(Prop),
    Toggle(&'static str, &'static str),
    Select(&'static str, &'static str),
}

/// The titles of the note editor's cards after the note's own, one a group of [`NOTE_GROUPS`].
pub const NOTE_CARDS: [&str; 5] = ["TRIGGER", "RETRIGGER", "EUCLIDEAN", "ARPEGGIO", "TIMING"];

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

/// The settings of lane `lane` of [`LANES`], from its top band to its bottom
/// one: one, or two for a lane of [`LANE_PAIRS`].
pub fn lane_props(lane: usize) -> impl Iterator<Item = &'static Prop> {
    let first = lane_prop(lane);
    let pair = first.and_then(|first| LANE_PAIRS.iter().find(|(top, _)| *top == first.key));
    first.into_iter().chain(pair.and_then(|(_, bottom)| note_prop(bottom)))
}

/// Whether the lane of `prop` counts things, its bars drawn in notches.
#[must_use]
pub fn is_lane_count(prop: &Prop) -> bool {
    prop.count && LANE_PAIRS.iter().any(|&(top, bottom)| prop.key == top || prop.key == bottom)
}

/// The value at the foot of the bars of `prop`: 0 for a count, whose first
/// notch is a 1, else the lowest it takes.
#[must_use]
pub fn lane_foot(prop: &Prop) -> f64 {
    if is_lane_count(prop) { 0.0 } else { prop.min }
}

/// Whether setting `prop` changes nothing on `note` as its other settings
/// stand: the rate or the fade of a note without a repeat, the offset of a
/// note played on each loop, the rotation of no pulse, the range of an
/// arpeggio that plays its first note alone.
#[must_use]
pub fn is_lane_idle(note: &Note, prop: &Prop) -> bool {
    let is_alone = note.retrigger_count <= 1 && note.euclidean_pulses <= 0;
    // Up, the first note is the note itself, whatever the arpeggio.
    let is_arp_unheard = is_alone && matches!(arp_direction(note), ArpDirection::Up | ArpDirection::UpDown);
    match prop.key {
        "retriggerRate" => note.retrigger_count <= 1,
        // An arpeggio does not fade.
        "retriggerFade" => note.retrigger_count <= 1 || !note.arp.is_null(),
        "retriggerProbability" => is_alone && note.arp.is_null(),
        "arpRange" => is_arp_unheard,
        "arpOctaves" => is_arp_unheard || arp_range(note) == 0,
        "cycleOffset" => note.cycle <= 1,
        "euclideanRotation" => note.euclidean_pulses <= 0,
        _ => false,
    }
}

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
    match prop.key {
        "arpRange" => return arp_range(note) as f64,
        "arpOctaves" => return arp_octaves(note) as f64,
        _ => {}
    }
    note.field(prop.key).and_then(|v| v.as_f64()).unwrap_or_else(|| note_default(prop.key, prop.min))
}

/// The note's field that holds lane setting `prop`: its own, or the arpeggio's.
#[must_use]
pub fn lane_field(prop: &Prop) -> &'static str {
    if matches!(prop.key, "arpRange" | "arpOctaves") { "arp" } else { prop.key }
}

/// What [`lane_field`] of `note` is once lane setting `prop` is `value`
/// (`None`: its default).
#[must_use]
pub fn lane_field_value(note: &Note, prop: &Prop, value: Option<f64>, scales: &Scales) -> Value {
    // Whole and small, from the lane: the casts are exact.
    let count = value.unwrap_or(prop.min) as usize;
    match prop.key {
        "arpRange" => arp_value(note, scales, ArpChange { range: Some(count), ..ArpChange::default() }),
        // No arpeggio to span octaves, or one written by its name alone: left as it is.
        "arpOctaves" if arp_range(note) == 0 => note.arp.clone(),
        "arpOctaves" => arp_value(note, scales, ArpChange { octaves: Some(count), ..ArpChange::default() }),
        _ => value.map_or(Value::Null, Value::Number),
    }
}

/// Knobs in a row of the playback knobs.
pub const SHAPE_SLOTS: usize = 4;
