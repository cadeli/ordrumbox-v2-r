//! Musical scales (`assets/data/scales.json`): `{"dorian": {"scaleSteps": [0, 2, 3, …]}}`.

use crate::json::Value;
use crate::record::{Issue, JsonField};

/// Semitones in an octave: the keys a pattern's lines can be in, the
/// degrees of a scale.
pub const OCTAVE: i32 = 12;

/// Degrees used when a track names no scale, or one that is not loaded.
pub const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// The scales of `scales.json`, in file order: each named, with its
/// degrees when they could be read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scales {
    list: Vec<(String, Option<Vec<i32>>)>,
}

impl Scales {
    /// Read `scales.json`: every scale named, with its degrees when its
    /// `scaleSteps` is a list of whole numbers within an octave, going up,
    /// else none (and an issue, the scale not used). A file that is not an object holds no scale, which
    /// is an issue too.
    pub fn from_json(value: &Value) -> (Self, Vec<Issue>) {
        let mut issues = Vec::new();
        let Some(scales) = value.as_object() else {
            return (Self::default(), vec![Issue::new("", "not an object of scales, no scale loaded")]);
        };
        let list =
            scales.iter().map(|(name, scale)| (name.to_owned(), scale_steps(scale, name, &mut issues))).collect();
        (Self { list }, issues)
    }

    /// Every scale's name, the unreadable ones too, in file order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.list.iter().map(|(name, _)| name.as_str())
    }

    /// The scales that are used: those whose degrees could be read, with
    /// them, in file order.
    pub fn readable(&self) -> impl Iterator<Item = (&str, &[i32])> {
        self.list.iter().filter_map(|(name, steps)| Some((name.as_str(), steps.as_deref()?)))
    }

    /// Degrees (semitones from the root, within an octave) of `name`, if loaded.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&[i32]> {
        self.readable().find(|(n, _)| *n == name).map(|(_, steps)| steps)
    }

    /// Degrees (semitones from the root, within an octave) of `name`, or the
    /// major scale.
    #[must_use]
    pub fn steps_or_major(&self, name: Option<&str>) -> &[i32] {
        name.and_then(|name| self.get(name)).unwrap_or(&MAJOR)
    }

    /// The intervals of scale `name`: `range` notes up the scale; a root
    /// alone when the scale is not loaded.
    #[must_use]
    pub fn intervals(&self, name: &str, range: usize) -> Vec<i32> {
        let Some(steps) = self.get(name) else { return vec![0] };
        (0..).flat_map(|octave| steps.iter().map(move |step| step + octave * OCTAVE)).take(range).collect()
    }
}

/// The degrees of `scale` (its `scaleSteps`, whole numbers of
/// `0..OCTAVE`, going up), or `None`, said at `name`, when they cannot be read.
fn scale_steps(scale: &Value, name: &str, issues: &mut Vec<Issue>) -> Option<Vec<i32>> {
    let Some(raw) = scale.get("scaleSteps") else {
        issues.push(Issue::new(name, "no scaleSteps, scale not used"));
        return None;
    };
    let at = format!("{name}.scaleSteps");
    let Some(items) = raw.as_array().filter(|items| !items.is_empty()) else {
        issues.push(Issue::new(at, format!("not a list of degrees ({}), scale not used", raw.to_json())));
        return None;
    };
    let Some(steps) = items.iter().map(i32::from_json).collect::<Option<Vec<i32>>>() else {
        issues.push(Issue::new(at, format!("not whole numbers ({}), scale not used", raw.to_json())));
        return None;
    };
    if !steps.iter().all(|step| (0..OCTAVE).contains(step)) || !steps.is_sorted_by(|a, b| a < b) {
        let text = format!("not degrees of 0–{} going up ({}), scale not used", OCTAVE - 1, raw.to_json());
        issues.push(Issue::new(at, text));
        return None;
    }
    Some(steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    #[test]
    fn lookup_with_major_fallback() {
        let (scales, issues) = Scales::from_json(
            &json::parse(r#"{"dorian":{"scaleSteps":[0,2,3,5,7,9,10]},"bad":{"scaleSteps":[0.5]},"x":1}"#).unwrap(),
        );
        assert_eq!(scales.steps_or_major(Some("dorian")), [0, 2, 3, 5, 7, 9, 10]);
        assert_eq!(scales.steps_or_major(Some("bad")), MAJOR);
        assert_eq!(scales.steps_or_major(None), MAJOR);
        let at: Vec<&str> = issues.iter().map(|i| i.at.as_str()).collect();
        assert_eq!(at, ["bad.scaleSteps", "x"]);
        let (scales, issues) = Scales::from_json(&json::parse("[1]").unwrap());
        assert_eq!(scales, Scales::default());
        assert_eq!(issues, [Issue::new("", "not an object of scales, no scale loaded")]);
    }

    #[test]
    fn an_unreadable_scale_is_named_but_not_used() {
        let (scales, _) = Scales::from_json(&json::parse(r#"{"a":{"scaleSteps":[0,"x",4]},"b":{}}"#).unwrap());
        assert_eq!(scales.names().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(scales.readable().count(), 0);
        assert_eq!(scales.intervals("a", 3), [0]);
        assert_eq!(scales.get("a"), None);
    }

    #[test]
    fn degrees_outside_an_octave_or_not_going_up_are_refused() {
        let (scales, issues) = Scales::from_json(
            &json::parse(
                r#"{"wide":{"scaleSteps":[0,4,14]},"down":{"scaleSteps":[0,7,4]},"twice":{"scaleSteps":[0,4,4]}}"#,
            )
            .unwrap(),
        );
        assert_eq!(scales.readable().count(), 0);
        let at: Vec<&str> = issues.iter().map(|i| i.at.as_str()).collect();
        assert_eq!(at, ["wide.scaleSteps", "down.scaleSteps", "twice.scaleSteps"]);
        assert_eq!(issues[0].message, "not degrees of 0–11 going up ([0,4,14]), scale not used");
    }

    #[test]
    fn intervals_climb_the_octaves() {
        let (scales, _) = Scales::from_json(&json::parse(r#"{"m":{"scaleSteps":[0,3,7]}}"#).unwrap());
        assert_eq!(scales.intervals("m", 7), [0, 3, 7, 12, 15, 19, 24]);
        assert_eq!(scales.intervals("m", 0), Vec::<i32>::new());
    }
}
