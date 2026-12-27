//! Arpeggios: what a note's `arp`
//! field means, as a sequence of semitone offsets.

use crate::json::Value;
use crate::record::JsonField;
use crate::rng::Rng;
use crate::scales::{MAJOR, OCTAVE};
use crate::wording::count_label;

/// Intervals used by the mode keywords (`"up"`, `"random"`…): a major
/// scale ([`MAJOR`]) and its octave.
fn major_scale() -> Vec<f64> {
    MAJOR.iter().chain(&[OCTAVE]).map(|&degree| f64::from(degree)).collect()
}

/// The most octaves an arpeggio spans.
pub const MAX_OCTAVES: usize = 4;

/// The most notes an arpeggio plays.
pub const MAX_ARP_NOTES: i32 = 16;

/// The semitone offsets an arpeggio steps through, or `None` when `arp` does
/// not describe one. Accepted forms:
/// - `[0, 4, 7]`: intervals, ascending;
/// - `"0,4,7"`: the same as a string;
/// - `"up"`, `"down"`, `"updown"`, `"random"`: the major scale in that order;
/// - `{"intervals": [0, 3, 7], "direction": "updown", "octaves": 2}`.
///
/// `octaves` (1–[`MAX_OCTAVES`], default 1) repeats the intervals that many
/// octaves up (`0 4 7 12 16 19` for two), before the direction is applied.
///
/// Intervals are numbers or numeric strings (`"4"` is 4), anything else dropped,
/// and a root (0) is added when missing. `updown` goes up then back down
/// without repeating the ends (`0 4 7 4`). `random` shuffles on every call, so
/// it draws from `rng`; every other form draws nothing.
pub fn sequence(arp: &Value, rng: &mut Rng) -> Option<Vec<f64>> {
    let (intervals, direction, octaves): (Vec<f64>, ArpDirection, usize) = match arp {
        Value::Array(items) => (items.iter().filter_map(Value::to_number).collect(), ArpDirection::default(), 1),
        Value::String(text) => match ArpDirection::from_name(text) {
            Some(direction) => (major_scale(), direction, 1),
            None if !text.contains(|c: char| c.is_ascii_digit()) => return None,
            None => {
                let intervals = text.split(',').filter_map(|part| Value::from(part).to_number()).collect();
                (intervals, ArpDirection::default(), 1)
            }
        },
        Value::Object(object) => {
            let intervals = intervals(arp).unwrap_or_default();
            let direction = object.get("direction").and_then(ArpDirection::from_json).unwrap_or_default();
            let octaves = object.get("octaves").and_then(Value::to_number).map_or(1, octave_count);
            (intervals.iter().filter_map(Value::to_number).collect(), direction, octaves)
        }
        _ => return None,
    };

    let mut steps: Vec<f64> = intervals.into_iter().filter(|n| n.is_finite()).collect();
    if steps.is_empty() {
        return None;
    }
    if !steps.contains(&0.0) {
        steps.insert(0, 0.0);
    }
    add_octaves(&mut steps, octaves);
    match direction {
        ArpDirection::Random => rng.shuffle(&mut steps),
        ArpDirection::Down => steps.sort_by(|a, b| b.total_cmp(a)),
        ArpDirection::UpDown => {
            steps.sort_by(f64::total_cmp);
            let inner = steps.get(1..steps.len() - 1).unwrap_or_default();
            let back: Vec<f64> = inner.iter().rev().copied().collect();
            steps.extend(back);
        }
        ArpDirection::Up => steps.sort_by(f64::total_cmp),
    }
    Some(steps)
}

/// What an arpeggio [`sequence`] leaves out of `arp` or reads as another
/// thing, for the load report: no `intervals`, `intervals` that are not a
/// list, intervals that are not numbers, a keyword or a `direction` it does
/// not know, an `octaves` that is not a number or not a whole count of
/// 1–[`MAX_OCTAVES`], a number or a yes/no. `None` when it reads `arp` whole
/// (or `arp` is no arpeggio at all: null, or an empty text).
#[must_use]
pub fn problem(arp: &Value) -> Option<String> {
    let mut parts = Vec::new();
    match arp {
        Value::Null => {}
        Value::Array(items) => parts.extend(unreadable(items.iter().cloned())),
        Value::String(text) if text.contains(|c: char| c.is_ascii_digit()) => {
            parts.extend(unreadable(text.split(',').map(Value::from)));
        }
        Value::String(text) if !text.trim().is_empty() && ArpDirection::from_name(text).is_none() => {
            let names: Vec<&str> = ArpDirection::ALL.iter().map(|d| d.name()).collect();
            parts.push(format!("unknown arpeggio ({}), none played; one of {}", arp.to_json(), names.join(", ")));
        }
        Value::Object(object) => {
            match object.get("intervals") {
                None => parts.push("no intervals, no arpeggio".to_owned()),
                Some(Value::Array(items)) => parts.extend(unreadable(items.iter().cloned())),
                Some(other) => parts.push(format!("intervals: not a list ({}), no arpeggio", other.to_json())),
            }
            if let Some(direction) = object.get("direction")
                && ArpDirection::from_json(direction).is_none()
            {
                parts.push(format!("direction: unknown ({}), up played", direction.to_json()));
            }
            parts.extend(object.get("octaves").and_then(octaves_problem));
        }
        // An empty text, or a keyword.
        Value::String(_) => {}
        Value::Number(_) | Value::Bool(_) => parts.push(format!("not an arpeggio ({}), none played", arp.to_json())),
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// How many of `items` are not numbers, said, if any.
fn unreadable(items: impl Iterator<Item = Value>) -> Option<String> {
    let count = items.filter(|v| v.to_number().is_none_or(|n| !n.is_finite())).count();
    (count > 0).then(|| format!("{} not a number, left out", count_label(count, "interval")))
}

/// What of an object's `octaves` [`sequence`] does not play as written:
/// not a number, or not a whole count of 1–[`MAX_OCTAVES`].
fn octaves_problem(octaves: &Value) -> Option<String> {
    let Some(count) = octaves.to_number() else {
        return Some(format!("octaves: not a number ({}), 1 played", octaves.to_json()));
    };
    let is_count = count.fract() == 0.0 && (1.0..=MAX_OCTAVES as f64).contains(&count);
    (!is_count).then(|| format!("octaves: {count} is not 1–{MAX_OCTAVES}, {} played", octave_count(count)))
}

/// The order an arpeggio plays in: its keyword, or an object's `direction`;
/// up when it does not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArpDirection {
    #[default]
    Up,
    Down,
    /// Up then back down, the ends not repeated.
    UpDown,
    /// Shuffled on every pass.
    Random,
}

impl ArpDirection {
    /// Every direction, in the order the note editor lists them.
    pub const ALL: [Self; 4] = [Self::Up, Self::Down, Self::UpDown, Self::Random];

    /// Its keyword, as files write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::UpDown => "updown",
            Self::Random => "random",
        }
    }

    /// The direction keyword `text` names (any case, spaces around), if any.
    #[must_use]
    pub fn from_name(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(text.trim()))
    }
}

/// A keyword of [`ArpDirection::ALL`].
impl JsonField for ArpDirection {
    fn from_json(value: &Value) -> Option<Self> {
        value.as_str().and_then(Self::from_name)
    }
    fn to_json(&self) -> Value {
        Value::from(self.name())
    }
}

/// The intervals `arp` lists as written: a list, or an object's `intervals`
/// (`None` for a keyword, a text or no arpeggio). What [`sequence`] steps
/// through comes from them.
#[must_use]
pub fn intervals(arp: &Value) -> Option<&[Value]> {
    match arp {
        Value::Array(items) => Some(items),
        Value::Object(object) => object.get("intervals").and_then(Value::as_array),
        _ => None,
    }
}

/// `intervals` made to span `span` semitones: those under it kept, in their
/// order, then `span` on top. The root stays (`[0, 4, 7]` over 9 is
/// `[0, 4, 7, 9]`, over 6 `[0, 4, 6]`); a value that is not a number goes.
#[must_use]
pub fn spanned(intervals: &[Value], span: f64) -> Vec<Value> {
    let under = intervals.iter().filter(|v| v.to_number().is_some_and(|n| n < span)).cloned();
    under.chain([Value::Number(span)]).collect()
}

/// An `octaves` value as a count, 1–[`MAX_OCTAVES`].
fn octave_count(octaves: f64) -> usize {
    octaves.round().clamp(1.0, MAX_OCTAVES as f64) as usize
}

/// `steps` followed by themselves 12 semitones higher, `octaves - 1` times
/// (a note already there, like the 12 of a scale, is not repeated).
fn add_octaves(steps: &mut Vec<f64>, octaves: usize) {
    let base = steps.clone();
    for octave in 1..octaves {
        let shift = f64::from(OCTAVE) * octave as f64;
        for step in &base {
            let shifted = step + shift;
            if !steps.contains(&shifted) {
                steps.push(shifted);
            }
        }
    }
}

/// Notes an arpeggio plays: the note's `retriggerCount`, 1–[`MAX_ARP_NOTES`].
#[must_use]
pub fn note_count(retrigger_count: i32) -> usize {
    // 1 to 16: the cast is exact.
    retrigger_count.clamp(1, MAX_ARP_NOTES) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    fn seq(text: &str) -> Option<Vec<f64>> {
        sequence(&json::parse(text).unwrap(), &mut Rng::new(1))
    }

    #[test]
    fn a_span_keeps_the_root_and_ends_on_its_top() {
        let spanned_seq = |text: &str, span| {
            let intervals = json::parse(text).unwrap().as_array().unwrap().to_vec();
            sequence(&Value::Array(spanned(&intervals, span)), &mut Rng::new(1))
        };
        assert_eq!(spanned_seq("[0, 4, 7]", 9.0), Some(vec![0.0, 4.0, 7.0, 9.0]));
        assert_eq!(spanned_seq("[0, 4, 7, 11]", 6.0), Some(vec![0.0, 4.0, 6.0]));
        assert_eq!(spanned_seq(r#"[4, "7", "x"]"#, 12.0), Some(vec![0.0, 4.0, 7.0, 12.0]));
    }

    #[test]
    fn forms() {
        assert_eq!(seq("[7, 4]"), Some(vec![0.0, 4.0, 7.0]));
        assert_eq!(seq(r#""0, 5,9""#), Some(vec![0.0, 5.0, 9.0]));
        assert_eq!(seq(r#""down""#), Some(vec![12.0, 11.0, 9.0, 7.0, 5.0, 4.0, 2.0, 0.0]));
        assert_eq!(seq(r#"{"intervals":[0,4,7,12],"direction":"updown"}"#), Some(vec![0.0, 4.0, 7.0, 12.0, 7.0, 4.0]));
        assert_eq!(seq(r#"{"intervals":["4","7","x"]}"#), Some(vec![0.0, 4.0, 7.0]));
        assert_eq!(seq(r#"{"intervals":[3],"direction":"UP"}"#), Some(vec![0.0, 3.0]));
    }

    #[test]
    fn what_a_sequence_leaves_out_is_said() {
        let problem = |text: &str| problem(&json::parse(text).unwrap());
        assert_eq!(problem("[0, 4, 7]"), None);
        assert_eq!(problem(r#""up""#), None);
        assert_eq!(problem(r#"{"intervals":["4","7","x"]}"#).as_deref(), Some("1 interval not a number, left out"));
        assert_eq!(problem(r#""0,x,7""#).as_deref(), Some("1 interval not a number, left out"));
        assert_eq!(problem(r#"{"intervals":"0,4"}"#).as_deref(), Some(r#"intervals: not a list ("0,4"), no arpeggio"#));
        assert_eq!(problem(r#""""#), None, "an empty text: no arpeggio");
        assert_eq!(problem(r#"{"intervals":[0,4],"direction":"UpDown","octaves":"2"}"#), None);
        assert_eq!(
            problem(r#""upward""#).as_deref(),
            Some(r#"unknown arpeggio ("upward"), none played; one of up, down, updown, random"#)
        );
        assert_eq!(
            problem(r#"{"intervals":[0,4],"direction":"sideways","octaves":"two"}"#).as_deref(),
            Some(r#"direction: unknown ("sideways"), up played; octaves: not a number ("two"), 1 played"#)
        );
        // What `sequence` does not play is said.
        assert_eq!(problem(r#"{"direction":"up"}"#).as_deref(), Some("no intervals, no arpeggio"));
        assert_eq!(problem("5").as_deref(), Some("not an arpeggio (5), none played"));
        assert_eq!(problem("true").as_deref(), Some("not an arpeggio (true), none played"));
        assert_eq!(problem("null"), None);
        // An `octaves` played as another count is said.
        assert_eq!(problem(r#"{"intervals":[0,4],"octaves":9}"#).as_deref(), Some("octaves: 9 is not 1–4, 4 played"));
        assert_eq!(problem(r#"{"intervals":[0,4],"octaves":0}"#).as_deref(), Some("octaves: 0 is not 1–4, 1 played"));
        assert_eq!(
            problem(r#"{"intervals":[0,4],"octaves":2.4}"#).as_deref(),
            Some("octaves: 2.4 is not 1–4, 2 played")
        );
        assert_eq!(problem(r#"{"intervals":[0,4],"octaves":4}"#), None);
    }

    #[test]
    fn octaves_repeat_the_intervals_higher() {
        assert_eq!(seq(r#"{"intervals":[0,4,7],"octaves":2}"#), Some(vec![0.0, 4.0, 7.0, 12.0, 16.0, 19.0]));
        // The octave of a scale is not played twice.
        assert_eq!(seq(r#"{"intervals":[0,7,12],"octaves":2}"#), Some(vec![0.0, 7.0, 12.0, 19.0, 24.0]));
        assert_eq!(
            seq(r#"{"intervals":[0,4,7],"direction":"updown","octaves":2}"#),
            Some(vec![0.0, 4.0, 7.0, 12.0, 16.0, 19.0, 16.0, 12.0, 7.0, 4.0])
        );
        assert_eq!(seq(r#"{"intervals":[0,4],"octaves":9}"#).map(|s| s.len()), Some(2 * MAX_OCTAVES));
        assert_eq!(seq(r#"{"intervals":[0,4],"octaves":0}"#), Some(vec![0.0, 4.0]));
    }

    #[test]
    fn not_an_arpeggio() {
        for text in ["null", "5", "true", "[]", r#""nothing""#, r#"{"direction":"up"}"#, r#"["x"]"#] {
            assert_eq!(seq(text), None, "{text}");
        }
    }

    #[test]
    fn random_is_a_permutation_and_reproducible() {
        let arp = json::parse(r#""random""#).unwrap();
        let a = sequence(&arp, &mut Rng::new(5)).unwrap();
        let mut sorted = a.clone();
        sorted.sort_by(f64::total_cmp);
        assert_eq!(sorted, major_scale());
        assert_eq!(sequence(&arp, &mut Rng::new(5)).unwrap(), a);
    }

    #[test]
    fn counts() {
        assert_eq!(note_count(0), 1);
        assert_eq!(note_count(20), 16);
    }

    #[test]
    fn a_list_and_an_objects_intervals_read_alike() {
        let list = json::parse("[0, 4, 7]").unwrap();
        let object = json::parse(r#"{"intervals":[0,4,7],"direction":"down"}"#).unwrap();
        assert_eq!(intervals(&list), intervals(&object));
        assert_eq!(intervals(&list).map(<[Value]>::len), Some(3));
        assert_eq!(intervals(&Value::from("up")), None);
    }
}
