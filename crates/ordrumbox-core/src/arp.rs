//! Arpeggios: what a note's `arp`
//! field means, as a sequence of semitone offsets.

use crate::json::Value;
use crate::rng::Rng;

/// Intervals used by the mode keywords (`"up"`, `"random"`…): a major scale.
const MAJOR_SCALE: [f64; 8] = [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0, 12.0];

/// The most octaves an arpeggio spans.
pub const MAX_OCTAVES: usize = 4;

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
    let (intervals, mode, octaves): (Vec<f64>, String, usize) = match arp {
        Value::Array(items) => (items.iter().filter_map(Value::to_number).collect(), DEFAULT_DIRECTION.into(), 1),
        Value::String(text) => {
            let text = text.trim().to_lowercase();
            match text.as_str() {
                _ if is_direction(&text) => (MAJOR_SCALE.to_vec(), text, 1),
                _ if !text.contains(|c: char| c.is_ascii_digit()) => return None,
                _ => {
                    let intervals = text.split(',').filter_map(|part| Value::from(part).to_number()).collect();
                    (intervals, DEFAULT_DIRECTION.into(), 1)
                }
            }
        }
        Value::Object(object) => {
            let intervals = intervals(arp).unwrap_or_default();
            let mode = object.get("direction").and_then(Value::to_text).unwrap_or_else(|| DEFAULT_DIRECTION.to_owned());
            let octaves = object.get("octaves").and_then(Value::to_number).map_or(1, octave_count);
            (intervals.iter().filter_map(Value::to_number).collect(), mode.to_lowercase(), octaves)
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
    match mode.as_str() {
        "random" => rng.shuffle(&mut steps),
        "down" => steps.sort_by(|a, b| b.total_cmp(a)),
        "updown" => {
            steps.sort_by(f64::total_cmp);
            let inner = steps.get(1..steps.len() - 1).unwrap_or_default();
            let back: Vec<f64> = inner.iter().rev().copied().collect();
            steps.extend(back);
        }
        _ => steps.sort_by(f64::total_cmp),
    }
    Some(steps)
}

/// What an arpeggio [`sequence`] leaves out of `arp` or reads as another
/// thing, for the load report: `intervals` that are not a list, intervals
/// that are not numbers, a keyword or a `direction` it does not know, an
/// `octaves` that is not a number. `None` when it reads `arp` whole (or
/// `arp` is no arpeggio at all: null, or an empty text).
#[must_use]
pub fn problem(arp: &Value) -> Option<String> {
    let unreadable = |items: &mut dyn Iterator<Item = Value>| {
        let count = items.filter(|v| v.to_number().is_none_or(|n| !n.is_finite())).count();
        (count > 0).then(|| format!("{count} interval(s) not a number, left out"))
    };
    let mut parts = Vec::new();
    match arp {
        Value::Array(items) => parts.extend(unreadable(&mut items.iter().cloned())),
        Value::String(text) if text.contains(|c: char| c.is_ascii_digit()) => {
            parts.extend(unreadable(&mut text.split(',').map(Value::from)));
        }
        Value::String(text) if !text.trim().is_empty() && !is_direction(&text.trim().to_lowercase()) => {
            parts.push(format!("unknown arpeggio ({}), none played; one of {}", arp.to_json(), DIRECTIONS.join(", ")));
        }
        Value::Object(object) => {
            match object.get("intervals") {
                None => {}
                Some(Value::Array(items)) => parts.extend(unreadable(&mut items.iter().cloned())),
                Some(other) => parts.push(format!("intervals: not a list ({}), no arpeggio", other.to_json())),
            }
            if let Some(direction) = object.get("direction")
                && !direction.to_text().is_some_and(|text| is_direction(&text.to_lowercase()))
            {
                parts.push(format!("direction: unknown ({}), up played", direction.to_json()));
            }
            if let Some(octaves) = object.get("octaves")
                && octaves.to_number().is_none()
            {
                parts.push(format!("octaves: not a number ({}), 1 played", octaves.to_json()));
            }
        }
        _ => {}
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// The orders an arpeggio plays in: its keywords, and an object's `direction`.
pub const DIRECTIONS: [&str; 4] = ["up", "down", "updown", "random"];

/// The order of an arpeggio that does not say: up.
pub const DEFAULT_DIRECTION: &str = DIRECTIONS[0];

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

fn is_direction(text: &str) -> bool {
    DIRECTIONS.contains(&text)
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
        let shift = 12.0 * octave as f64;
        for step in &base {
            let shifted = step + shift;
            if !steps.contains(&shifted) {
                steps.push(shifted);
            }
        }
    }
}

/// Notes an arpeggio plays: the note's `retriggerCount`, 1–16.
pub fn note_count(retrigger_count: i32) -> usize {
    retrigger_count.clamp(1, 16) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    fn seq(text: &str) -> Option<Vec<f64>> {
        sequence(&json::parse(text).unwrap(), &mut Rng::new(1))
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
        assert_eq!(problem(r#"{"intervals":["4","7","x"]}"#).as_deref(), Some("1 interval(s) not a number, left out"));
        assert_eq!(problem(r#""0,x,7""#).as_deref(), Some("1 interval(s) not a number, left out"));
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
        assert_eq!(sorted, MAJOR_SCALE);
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
