//! What a track or a note holds, read for the editors: values, arpeggio, tooltips, ordering.

use super::Choice;
use super::tables::{FX_COUNT, FX_DEFS, FxDef, FxSwitch, LfoTarget, fx_of_type, lfo_key, track_select_options};
use crate::chord_view::ChordSettings;
use crate::control::{Format, two_decimals};
use crate::panel::{EditorTab, GenerationTab};
use ordrumbox_core::SoundChoice;
use ordrumbox_core::arp::{self, ArpDirection, MAX_OCTAVES};
use ordrumbox_core::automation::percent_label;
use ordrumbox_core::json::Value;
use ordrumbox_core::lfo::WAVE_NAMES;
use ordrumbox_core::midi_keys::{MIDDLE_C, pitch_class_name};
use ordrumbox_core::note::DEFAULT_VELOCITY;
use ordrumbox_core::{FilterType, JsonField, Note, RetriggerSpacing, Scales, Track, num};

// ─── State ───────────────────────────────────────────────────────────────────

/// What the editors remember between frames: the tabs, the selected
/// setting, the filter type an effect button turns back on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditorState {
    pub(crate) tab: EditorTab,
    pub(crate) generation_tab: GenerationTab,
    /// How the Chords tab makes its chords.
    pub(crate) chords: ChordSettings,
    /// The lane under the grid: an index in [`LANES`].
    pub(crate) lane: u8,
    /// The Generate tab shows its Advanced settings.
    pub(crate) generation_advanced: bool,
    /// The row last clicked.
    pub(crate) selected_prop: Option<&'static str>,
    /// The filter type the Filter button turns back on.
    pub(crate) prev_filter_type: Option<FilterType>,
}

// ─── Values of a track ───────────────────────────────────────────────────────

/// The number of setting `key` of `track`; 0 without one, as a setting
/// absent from a track's file plays.
pub fn number(track: &Track, key: &str) -> f64 {
    track.field(key).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

pub(super) fn flag(track: &Track, key: &str) -> bool {
    track.field(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

/// The text of setting `key`, as a select compares it (empty without one).
pub(crate) fn text_of(track: &Track, key: &str) -> String {
    if key == "groove" {
        return track.groove.as_ref().map_or(super::tables::PATTERN_GROOVE, super::tables::groove_name).to_owned();
    }
    match track.field(key) {
        Some(Value::String(s)) => s,
        Some(Value::Number(n)) => ordrumbox_core::num::text(n),
        _ => String::new(),
    }
}

/// The value `moved` (an LFO's, or a song lane's, now) gives the setting
/// `key`, if it gives one.
pub(super) fn moved_value(moved: &[(&'static str, f64)], key: &str) -> Option<f64> {
    moved.iter().find(|(k, _)| *k == key).map(|&(_, value)| value)
}

pub(super) fn has_lfo(track: &Track, key: &str) -> bool {
    lfo_key(key).is_some_and(|k| track.field(k).is_some_and(|v| !v.is_null()))
}

/// An effect is on: its amount set, and a type (`none` plays nothing).
pub fn fx_on(track: &Track, fx: &FxDef) -> bool {
    match fx.switch {
        FxSwitch::FilterBypass => track.filter_type != FilterType::Allpass,
        FxSwitch::Flag => track.is_eq_heard(),
        FxSwitch::Amount { .. } => {
            number(track, fx.key) > 0.0 && fx.type_key().is_none_or(|key| text_of(track, key) != "none")
        }
    }
}

/// Which effects of [`FX_DEFS`] are on for `track`, in their order: what the
/// mixer's strips and the grid's rows show, as the FX tab's LEDs do.
#[must_use]
pub fn fx_lit(track: &Track) -> [bool; FX_COUNT] {
    FX_DEFS.each_ref().map(|fx| fx_on(track, fx))
}

/// The wave of an LFO that does not say: `Wave::default()`, the first of [`WAVE_NAMES`].
const DEFAULT_WAVE: &str = WAVE_NAMES[0];

/// The scale the arpeggio editor shows without a scale list.
const DEFAULT_ARP_SCALE: &str = "major";

/// The wave of `target`'s LFO on `track` (`sine` without one: the wave its LED turns on).
pub fn lfo_wave(track: &Track, target: &LfoTarget) -> String {
    let lfo = track.field(target.lfo_key);
    let wave = lfo.as_ref().and_then(Value::as_object).and_then(|o| o.get("type")).and_then(Value::as_str);
    wave.unwrap_or(DEFAULT_WAVE).to_owned()
}

/// The waves of `target`'s LFO on `track`, the one it plays (or its LED turns on) shown.
#[must_use]
pub fn lfo_wave_choice(track: &Track, target: &LfoTarget) -> Choice {
    let values: Vec<String> = WAVE_NAMES.iter().map(|w| (*w).to_owned()).collect();
    Choice::select(values, &lfo_wave(track, target))
}

/// The options of the select of setting `key` on `track`, the one it shows selected.
#[must_use]
pub fn select_choice(track: &Track, key: &str, state: &EditorState) -> Choice {
    let (values, labels) = track_select_options(key);
    Choice::labelled(values, labels, &shown_value(track, key, state))
}

/// The value a select of setting `key` shows: the track's, or for an
/// effect's type its list does not hold (`none`, the filter's `allpass`),
/// the one its LED turns on: the filter's last, else its default.
pub fn shown_value(track: &Track, key: &str, state: &EditorState) -> String {
    let value = text_of(track, key);
    let values = track_select_options(key).0;
    if values.contains(&value) {
        return value;
    }
    let last = state.prev_filter_type.filter(|last| key == "filterType" && values.iter().any(|v| v == last.name()));
    let default = fx_of_type(key).and_then(|fx| fx.fx_type).map(|t| t.default);
    match (last, default) {
        (Some(last), _) => last.name().to_owned(),
        (None, Some(default)) => default.to_owned(),
        (None, None) => value,
    }
}

/// The index of `current` in `values`, else 0 (a select with no match shows its first option).
pub fn index_of(values: &[String], current: &str) -> usize {
    values.iter().position(|v| v == current).unwrap_or(0)
}

// ─── Arpeggio ───────────────────────────────────────────────────────────────

/// What a note's arpeggio is: scale, direction, notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpState {
    pub scale: String,
    pub direction: ArpDirection,
    pub range: usize,
    /// Octaves the arpeggio spans, 1 when it does not say.
    pub octaves: usize,
}

/// What the arpeggio of `note` is: its intervals (a list, or an object's),
/// the scale they start, an object's direction and octaves.
pub fn arp_state(note: &Note, scales: &Scales) -> ArpState {
    let default_scale = || scales.names().next().unwrap_or(DEFAULT_ARP_SCALE).to_owned();
    let Some(intervals) = arp::intervals(&note.arp) else {
        return ArpState { scale: default_scale(), direction: ArpDirection::default(), range: 0, octaves: 1 };
    };
    let object = note.arp.as_object();
    let direction = object.and_then(|o| o.get("direction")).and_then(ArpDirection::from_json).unwrap_or_default();
    // An interval that is not a number matches no scale.
    let written: Vec<Option<f64>> = intervals.iter().map(Value::as_f64).collect();
    let scale = scales
        .readable()
        .filter(|_| !written.is_empty())
        .find(|(name, _)| {
            scales.intervals(name, written.len()).into_iter().map(|i| Some(f64::from(i))).eq(written.iter().copied())
        })
        .map_or_else(default_scale, |(name, _)| name.to_owned());
    let octaves = object
        .and_then(|o| o.get("octaves"))
        .and_then(Value::as_f64)
        .map_or(1, |o| o.round().clamp(1.0, MAX_OCTAVES as f64) as usize);
    ArpState { scale, direction, range: written.len(), octaves }
}

/// What an edit of a note's arpeggio changes; `None` keeps what it is.
#[derive(Debug, Clone, Copy, Default)]
pub struct ArpChange<'a> {
    pub(crate) scale: Option<&'a str>,
    pub(crate) direction: Option<ArpDirection>,
    pub(crate) range: Option<usize>,
    pub(crate) octaves: Option<usize>,
}

/// The note's `arp` with `change` made.
pub fn arp_value(note: &Note, scales: &Scales, change: ArpChange<'_>) -> Value {
    let ArpChange { scale, direction, range, octaves } = change;
    let state = arp_state(note, scales);
    // The scale the arpeggio already plays, so that a change of range or octaves keeps it.
    let scale = scale.or(note.arp_scale.as_deref()).unwrap_or(&state.scale);
    let direction = direction.or(note.arp_direction).unwrap_or(state.direction);
    let range = range.unwrap_or(state.range);
    let octaves = octaves.unwrap_or(state.octaves);
    if range == 0 {
        return Value::Null;
    }
    let mut object = ordrumbox_core::json::Object::new();
    let intervals = scales.intervals(scale, range).into_iter().map(|i| Value::Number(f64::from(i))).collect();
    object.insert("intervals", Value::Array(intervals));
    object.insert("direction", direction.to_json());
    if octaves > 1 {
        object.insert("octaves", Value::Number(octaves as f64));
    }
    Value::Object(object)
}

// ─── Note tooltip ────────────────────────────────────────────────────────────

/// The note at `pitch` semitones from C4 (plus the track's pitch).
pub(super) fn pitch_to_note_name(pitch: f64, track_pitch: f64) -> String {
    let midi = MIDDLE_C + track_pitch + pitch;
    // A fractional pitch has no name; a whole one converts exactly.
    let name = if midi.fract() == 0.0 { pitch_class_name(midi as i32) } else { "?" };
    format!("{name}{}", num::text((midi / 12.0).floor() - 1.0))
}

/// A note's pitch and MIDI number, then what differs from the defaults.
pub fn note_tooltip(note: &Note, track_pitch: f64) -> String {
    let midi = MIDDLE_C + track_pitch + note.pitch;
    let mut parts = vec![format!("{}  MIDI {}", pitch_to_note_name(note.pitch, track_pitch), num::text(midi))];
    if note.velocity != DEFAULT_VELOCITY {
        parts.push(format!("vel:{}", percent_label(note.velocity)));
    }
    if note.probability != 1.0 {
        parts.push(format!("prob:{}", percent_label(note.probability)));
    }
    if note.cycle != 1 {
        parts.push(format!("every:{}", note.cycle));
    }
    if note.retrigger_count != 1 {
        parts.push(format!("retrig:{}", note.retrigger_count));
    }
    if let Some(a) = arp::intervals(&note.arp).filter(|a| a.len() >= 2) {
        parts.push(format!(
            "arp:[{}]",
            a.iter().map(|v| v.to_text().unwrap_or_else(|| v.to_json())).collect::<Vec<_>>().join(",")
        ));
    }
    if note.retrigger_probability != 1.0 {
        parts.push(format!("retrigProb:{}", percent_label(note.retrigger_probability)));
    }
    if note.euclidean_pulses > 0 {
        parts.push(if note.euclidean_rotation != 0 {
            format!("eucl:{}@{}", note.euclidean_pulses, note.euclidean_rotation)
        } else {
            format!("eucl:{}", note.euclidean_pulses)
        });
    }
    if note.retrigger_spacing != RetriggerSpacing::default() {
        parts.push(format!("rate:{}", two_decimals(note.retrigger_spacing.code())));
    }
    if note.retrigger_fade != Note::default().retrigger_fade {
        parts.push(format!("fade:{}", percent_label(note.retrigger_fade)));
    }
    if note.pan != 0.0 {
        parts.push(format!("pan:{}", Format::Pan.text(note.pan)));
    }
    if note.length_steps != Note::default().length_steps {
        parts.push(format!("length:{}", two_decimals(note.length_steps)));
    }
    if note.shift_steps != 0.0 {
        parts.push(format!("shift:{}", percent_label(note.shift_steps)));
    }
    for (label, lock) in [("filter", note.filter_lock), ("reverb", note.reverb_lock), ("delay", note.delay_lock)] {
        if let Some(value) = lock {
            parts.push(format!("{label}:{}", percent_label(value)));
        }
    }
    parts.join("  ")
}

// ─── Track tooltip ───────────────────────────────────────────────────────────

/// The lines of the bubble over a track's name: the name and its states, the
/// sound it plays (`sound`, whole), then its mix (transpose and probability
/// when set) and its length (loop and groove when set).
pub fn track_tooltip(track: &Track, sound: &str) -> Vec<String> {
    let states = [
        (track.mute, "mute"),
        (track.solo, "solo"),
        (track.auto_mode, "evolve"),
        (track.mono, "mono"),
        (track.legato, "legato"),
        (SoundChoice::of(track) == SoundChoice::AutoSample, "auto sample"),
    ];
    let mut title = track.name.clone();
    for (_, state) in states.iter().filter(|(on, _)| *on) {
        title.push_str("  ");
        title.push_str(state);
    }
    let mut mix = vec![format!("vol:{}", percent_label(track.volume)), format!("pan:{}", Format::Pan.text(track.pan))];
    if track.transpose != 0.0 {
        mix.push(format!("transpose:{}", two_decimals(track.transpose)));
    }
    if track.probability != 1.0 {
        mix.push(format!("prob:{}", percent_label(track.probability)));
    }
    let mut length = vec![
        format!("notes:{}", track.notes.len()),
        format!("beats:{}", track.beat_count()),
        format!("steps/beat:{}", track.steps_per_beat()),
    ];
    if let Some(steps) = track.loop_steps {
        length.push(format!("loop:{steps}"));
    }
    if track.groove_amount != 0.0 && track.groove.as_ref().is_some_and(|groove| !groove.is_straight()) {
        length.push(format!("groove:{}", percent_label(track.groove_amount)));
    }
    let mut lines = vec![title];
    if !sound.is_empty() {
        lines.push(sound.to_owned());
    }
    lines.push(mix.join("  "));
    lines.push(length.join("  "));
    lines
}

// ─── Name order ──────────────────────────────────────────────────────────────

/// The order of names in a list: punctuation, then digits,
/// then letters (case-insensitive), lower case first on a tie.
pub fn name_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    // Compared character by character, as they come: nothing allocated (a list sorts at every frame).
    let key = |c: char| {
        let class = if c.is_alphabetic() {
            2
        } else if c.is_numeric() {
            1
        } else {
            0
        };
        (class, c.to_lowercase().next().unwrap_or(c))
    };
    let tertiary = |a: &str, b: &str| a.chars().map(char::is_uppercase).cmp(b.chars().map(char::is_uppercase));
    a.chars().map(key).cmp(b.chars().map(key)).then_with(|| tertiary(a, b))
}
