//! Track LFOs: an object
//! `{sync, freq, min, max, phase, type}` (`waveform` for `type` in the web
//! version's files) read leniently (numbers or numeric strings,
//! defaults), evaluated on the transport tick. `sync` is one of
//! [`SYNC_RATES`]; without it the LFO runs at `freq`. The engine samples it once per tick.
// audit: allow(duplicates): `Wave` and `wave` are also in `ordrumbox_dsp::lfo`, under the same
// names: `core` and `dsp` share no crate (AGENTS.md, "Reuse").

use crate::json::{Object, Value};
use crate::record::Issue;
use crate::steps::TICK;

/// Beats in one LFO cycle at `freq` 1.
const BEATS_PER_CYCLE: f64 = 4.0;
/// Highest `freq`, cycles per 4 beats. The faster rates are [`SYNC_RATES`]' only:
/// files hold a higher `freq`, which has always played at this one.
const MAX_FREQ: f64 = 2.0;
/// The rates locked to the tempo, slowest first: the length of one cycle, in
/// measures or as a note value (named as the synth's LFO syncs are), and the
/// cycles it makes in a measure (4 beats).
pub const SYNC_RATES: [(&str, f64); 9] = [
    ("16/1", 1.0 / 16.0),
    ("8/1", 1.0 / 8.0),
    ("4/1", 1.0 / 4.0),
    ("2/1", 1.0 / 2.0),
    ("1/1", 1.0),
    ("1/2", 2.0),
    ("1/4", 4.0),
    ("1/8", 8.0),
    ("1/16", 16.0),
];
/// The names of the waveforms, in the order of [`Wave::ALL`].
pub const WAVE_NAMES: [&str; 5] = ["sine", "triangle", "sawtooth", "square", "random"];

/// A waveform of a track LFO (`ordrumbox_dsp::lfo::Wave` for the synth's:
/// the same shapes, under the same names).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Wave {
    #[default]
    Sine,
    Triangle,
    Sawtooth,
    Square,
    /// One random value per cycle.
    Random,
}

impl Wave {
    /// Every waveform, each at its code.
    pub const ALL: [Self; 5] = [Self::Sine, Self::Triangle, Self::Sawtooth, Self::Square, Self::Random];

    /// The waveform named `name` ([`WAVE_NAMES`]).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        WAVE_NAMES.iter().zip(Self::ALL).find_map(|(n, wave)| (*n == name).then_some(wave))
    }

    /// The waveform of the code nearest `code` (a file may write it as a
    /// number); past the last, and NaN, the last.
    #[must_use]
    pub fn from_code(code: f64) -> Self {
        Self::ALL.into_iter().zip(0..).find(|&(_, at)| code < f64::from(at) + 0.5).map_or(Self::Random, |(w, _)| w)
    }
}

/// The number `value` holds (a number or a numeric string), `fallback` without one.
fn lenient(value: Option<&Value>, fallback: f64) -> f64 {
    value.and_then(Value::to_number).unwrap_or(fallback)
}

/// The numeric settings of an LFO.
const SETTINGS: [&str; 4] = ["freq", "min", "max", "phase"];

/// The default of setting `key`: 1 for `freq` and `max`, else 0.
fn default_of(key: &str) -> f64 {
    if matches!(key, "freq" | "max") { 1.0 } else { 0.0 }
}

/// Setting `key` of `lfo` (`freq`, `min`, `max`, `phase`) as it plays: its
/// number, else its default (1 for `freq` and `max`, else 0).
#[must_use]
pub fn setting(lfo: &Object, key: &str) -> f64 {
    lenient(lfo.get(key), default_of(key))
}

/// The cycles `lfo` makes in a measure (4 beats): its `sync`'s, else its
/// `freq`, up to [`MAX_FREQ`].
#[must_use]
pub fn cycles_per_measure(lfo: &Object) -> f64 {
    let sync = lfo.get("sync").and_then(Value::as_str);
    let synced = SYNC_RATES.iter().find_map(|&(name, rate)| (sync == Some(name)).then_some(rate));
    synced.unwrap_or_else(|| setting(lfo, "freq").min(MAX_FREQ))
}

/// What [`value`] cannot read in `lfo` and plays as its default, for the
/// load report, each at its key: a setting that is not a number, a rate or
/// a waveform it does not know.
#[must_use]
pub fn problems(lfo: &Object) -> Vec<Issue> {
    let mut issues: Vec<Issue> = SETTINGS
        .into_iter()
        .filter_map(|key| {
            let value = present(lfo, key).filter(|v| v.to_number().is_none())?;
            Some(Issue::new(key, format!("not a number ({}), {} played", value.to_json(), default_of(key))))
        })
        .collect();
    if let Some(sync) = present(lfo, "sync")
        && !SYNC_RATES.iter().any(|&(name, _)| sync.as_str() == Some(name))
    {
        let names = SYNC_RATES.map(|(name, _)| name).join(", ");
        issues.push(Issue::new("sync", format!("unknown rate ({}), freq played; one of {names}", sync.to_json())));
    }
    if let Some((key, shape)) = wave_setting(lfo)
        && shape.as_str().is_none_or(|name| Wave::from_name(name).is_none())
        && shape.to_number().is_none()
    {
        let message = format!("unknown waveform ({}), sine played; one of {}", shape.to_json(), WAVE_NAMES.join(", "));
        issues.push(Issue::new(key, message));
    }
    issues
}

/// Setting `key` of `lfo`, unless it is missing or null.
fn present<'a>(lfo: &'a Object, key: &str) -> Option<&'a Value> {
    lfo.get(key).filter(|v| !v.is_null())
}

/// The waveform setting of `lfo` and its key: `type`, else `waveform` (the
/// web version's key); `None` when neither is set.
fn wave_setting(lfo: &Object) -> Option<(&'static str, &Value)> {
    ["type", "waveform"].into_iter().find_map(|key| present(lfo, key).map(|shape| (key, shape)))
}

/// The waveform `lfo` plays, a sine without one.
#[must_use]
pub fn shape(lfo: &Object) -> Wave {
    match wave_setting(lfo).map(|(_, shape)| shape) {
        None => Wave::Sine,
        Some(Value::String(name)) if let Some(shape) = Wave::from_name(name) => shape,
        Some(other) => Wave::from_code(lenient(Some(other), 0.0)),
    }
}

/// The cycles `lfo` has made at transport tick `tick`, its phase apart.
#[must_use]
pub fn cycles(lfo: &Object, tick: f64) -> f64 {
    tick / (f64::from(TICK) * BEATS_PER_CYCLE) * cycles_per_measure(lfo)
}

/// Value of `lfo` at transport tick `tick`, rounded to 2 decimals, between
/// its `min` and `max`.
#[must_use]
pub fn value(lfo: &Object, tick: f64) -> f64 {
    let min = setting(lfo, "min");
    let max = setting(lfo, "max");
    let current = cycles(lfo, tick) + setting(lfo, "phase");
    let unit = (wave(current, shape(lfo)) + 1.0) / 2.0;
    crate::num::round2(min + unit * (max - min))
}

/// Value at `phase` (in cycles, not wrapped), in [-1, 1]. Every shape is
/// read a quarter cycle late, so the sine, the triangle and the square start
/// at -1; `random` holds one value per cycle.
#[must_use]
pub fn wave(phase: f64, wave: Wave) -> f64 {
    let p = (phase - 0.25) - (phase - 0.25).floor();
    match wave {
        Wave::Sine => (std::f64::consts::TAU * p).sin(),
        Wave::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        Wave::Sawtooth => p * 2.0 - 1.0,
        Wave::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Wave::Random => {
            // Sample and hold: the splitmix64 finalizer of the cycle index
            // (`as` saturates, NaN is cycle 0), its top 32 bits scaled to [-1, 1).
            let mut state = phase.floor() as i64 as u64;
            let x = crate::rng::splitmix64(&mut state);
            f64::from((x >> 32) as u32) / 2_147_483_648.0 - 1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    fn lfo(text: &str) -> Object {
        json::parse(text).unwrap().as_object().cloned().unwrap()
    }

    #[test]
    fn triangle_stays_between_min_and_max() {
        // Like the sine, the triangle starts at `min` and peaks at `max` half a
        // cycle later.
        let l = lfo(r#"{"freq":1,"min":0,"max":1,"type":"triangle"}"#);
        let beats = |b: f64| b * f64::from(TICK);
        assert_eq!(value(&l, beats(0.0)), 0.0);
        assert_eq!(value(&l, beats(1.0)), 0.5);
        assert_eq!(value(&l, beats(2.0)), 1.0);
        assert_eq!(value(&l, beats(3.0)), 0.5);
        assert_eq!(value(&l, beats(4.0)), 0.0);
    }

    #[test]
    fn lenient_fields() {
        let l = lfo(r#"{"freq":"0.5","min":"-1","max":2,"waveform":"square"}"#);
        assert_eq!(value(&l, 0.0), -1.0);
        assert_eq!(value(&l, 4.0 * f64::from(TICK)), 2.0); // half a cycle at freq 0.5
        assert_eq!(value(&lfo("{}"), 0.0), 0.0);
        assert_eq!(value(&lfo(r#"{"type":"2"}"#), 2.0 * f64::from(TICK)), 0.25); // sawtooth by code
    }

    #[test]
    fn a_synced_rate_plays_past_the_highest_freq() {
        let at = |text: &str, beats: f64| value(&lfo(text), beats * f64::from(TICK));
        // Half a cycle: from `min` to `max`.
        for (sync, half_beats) in [("4/1", 8.0), ("1/1", 2.0), ("1/4", 0.5), ("1/16", 0.125)] {
            let text = format!(r#"{{"sync":"{sync}"}}"#);
            assert_eq!((at(&text, 0.0), at(&text, half_beats), at(&text, 2.0 * half_beats)), (0.0, 1.0, 0.0), "{sync}");
        }
        // A file's own `freq` still stops at 2: one cycle in 2 beats.
        assert_eq!(at(r#"{"freq":8}"#, 1.0), 1.0);
        let unknown = lfo(r#"{"sync":"1/3","freq":2}"#);
        assert_eq!(problems(&unknown).into_iter().map(|issue| issue.at).collect::<Vec<_>>(), ["sync"]);
        assert_eq!(cycles_per_measure(&unknown), 2.0);
    }

    #[test]
    fn the_waveform_reported_is_the_one_played() {
        let both = lfo(r#"{"freq":1,"min":0,"max":1,"type":"square","waveform":"zigzag"}"#);
        assert!(problems(&both).is_empty(), "the square plays: {:?}", problems(&both));
        let unknown = lfo(r#"{"waveform":"zigzag"}"#);
        let at: Vec<String> = problems(&unknown).into_iter().map(|issue| issue.at).collect();
        assert_eq!(at, ["waveform"]);
    }

    #[test]
    fn a_code_is_its_nearest_waveform() {
        assert_eq!(Wave::from_code(-3.0), Wave::Sine);
        assert_eq!(Wave::from_code(0.49), Wave::Sine);
        assert_eq!(Wave::from_code(0.5), Wave::Triangle);
        assert_eq!(Wave::from_code(3.4), Wave::Square);
        assert_eq!(Wave::from_code(9.0), Wave::Random);
        assert_eq!(Wave::from_code(f64::NAN), Wave::Random);
        for (name, shape) in WAVE_NAMES.iter().zip(Wave::ALL) {
            assert_eq!(Wave::from_name(name), Some(shape));
        }
    }
}
