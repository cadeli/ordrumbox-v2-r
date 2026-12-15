//! A pattern: length, tags, groove and tracks,
//! loaded and saved.

use crate::groove::Groove;
use crate::json::{Object, Value};
use crate::pattern_macros::{Macro, Macros};
use crate::record::{Issue, JsonField, refusal};
use crate::steps::MAX_LOADED_BEATS;
use crate::track::{MAX_TRACKS, Track};

/// Keys read and dropped: `_revision` is runtime state; `application` and
/// `url`, the web app's name and address, were written in every pattern;
/// `bpm`, a pattern's own tempo in older files, is the library's now
/// (`Library::from_json` takes the first one when the file has no other).
const DROPPED_KEYS: [&str; 4] = ["_revision", "application", "url", "bpm"];

/// The generator's keys under their web-version names.
const WEB_KEYS: [(&str, &str); 3] =
    [("_autoGenGenre", "autoGenre"), ("_autoGenKeyOffset", "autoKeyOffset"), ("_autoGenScale", "autoScale")];

#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    /// Stable id: song clips reference it, a rename never changes it. Empty
    /// until the library assigns one (see `Library`).
    pub id: String,
    pub name: Option<String>,
    /// Beats in the pattern (a measure is 4): 1 to [`crate::steps::MAX_BEATS`]
    /// as the editor sets them; a file may hold up to [`MAX_LOADED_BEATS`],
    /// loaded and played as it is.
    pub beat_count: i32,
    pub description: String,
    pub tags: Vec<String>,
    pub tracks: Vec<Track>,
    /// The groove every track plays unless it has its own; straight time by default.
    pub groove: Groove,
    /// How much of the pattern's groove plays, 0–1 ([`GROOVE_AMOUNT_RANGE`]): the delay, in beats,
    /// of its latest step.
    pub groove_amount: f64,
    /// The generation macros (`composeEnergy`…).
    pub macros: Macros,
    /// Other keys (`autoGenre`, `autoKeyOffset`, `autoScale`…), kept and written back.
    pub extra: Object,
}

/// Beats of a new pattern or track: one measure of 4/4.
pub const DEFAULT_BEAT_COUNT: i32 = 4;
/// The amounts a groove plays at, the pattern's as a track's (`grooveAmount`).
pub const GROOVE_AMOUNT_RANGE: (f64, f64) = (0.0, 1.0);

impl Default for Pattern {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: None,
            beat_count: DEFAULT_BEAT_COUNT,
            description: String::new(),
            tags: Vec::new(),
            tracks: Vec::new(),
            groove: Groove::default(),
            groove_amount: 0.0,
            macros: Macros::default(),
            extra: Object::new(),
        }
    }
}

impl Pattern {
    /// The id of a pattern whose name gives no slug.
    pub const ID_FALLBACK: &str = "pattern";

    /// Beats in the pattern, at least one: a damaged file's 0 or less plays,
    /// draws and loops as one beat.
    #[must_use]
    pub fn beat_count(&self) -> i32 {
        self.beat_count.max(1)
    }

    /// The name it is shown and found by: its name, its id when it has none
    /// (or an empty one).
    #[must_use]
    pub fn display_name(&self) -> &str {
        self.name.as_deref().filter(|name| !name.trim().is_empty()).unwrap_or(&self.id)
    }

    /// Its style tag: its first tag that is not a feature ([`crate::tags`]),
    /// which groups it with the patterns of that style and teaches the style.
    #[must_use]
    pub fn style_tag(&self) -> Option<&str> {
        self.tags.iter().map(|tag| tag.trim()).find(|tag| !tag.is_empty() && !crate::tags::is_feature(tag))
    }

    /// The groove `track` plays and how much of it: its own when it has one,
    /// else the pattern's.
    #[must_use]
    pub fn groove_of<'a>(&'a self, track: &'a Track) -> (&'a Groove, f64) {
        match &track.groove {
            Some(own) => (own, track.groove_amount),
            None => (&self.groove, self.groove_amount),
        }
    }

    /// The current name of a pattern key (a web-version name read as its current one).
    pub fn canonical_key(key: &str) -> &str {
        WEB_KEYS.iter().find(|(web, _)| *web == key).map_or(key, |(_, current)| current)
    }

    /// Load one pattern; the id is left empty when the file has none (the
    /// library assigns ids across all its patterns).
    pub(crate) fn from_json(value: &Value, at: &str, issues: &mut Vec<Issue>) -> Option<Self> {
        let Some(object) = value.as_object() else {
            issues.push(Issue::new(at, "pattern is not an object, skipped"));
            return None;
        };
        let mut pattern = Self::default();
        let mut issue = |key: &str, message: String| issues.push(Issue::new(format!("{at}.{key}"), message));
        for (key, value) in object.iter() {
            match key {
                // A blank or non-string id is replaced by one made from the name.
                "id" => match value.as_str() {
                    Some(id) => pattern.id = id.trim().to_owned(),
                    None => issue(key, refusal(value)),
                },
                "name" => match value.as_str() {
                    Some(name) => pattern.name = Some(name.to_owned()),
                    None => issue(key, refusal(value)),
                },
                "beatCount" => {
                    match value.as_f64().filter(|n| n.fract() == 0.0 && (1.0..=f64::from(MAX_LOADED_BEATS)).contains(n))
                    {
                        Some(n) => pattern.beat_count = n as i32,
                        None => issue(key, refusal(value)),
                    }
                }
                "description" => match value.as_str() {
                    Some(text) => pattern.description = text.to_owned(),
                    None => issue(key, refusal(value)),
                },
                "tags" => match tags_from_json(value) {
                    Some(tags) => pattern.tags = tags,
                    None => issue(key, refusal(value)),
                },
                "groove" => match Groove::from_json(value) {
                    Some(groove) => pattern.groove = groove,
                    None => issue(key, Groove::refusal(value)),
                },
                "grooveAmount" => {
                    let (min, max) = GROOVE_AMOUNT_RANGE;
                    match value.as_f64().filter(|n| (min..=max).contains(n)) {
                        Some(amount) => pattern.groove_amount = amount,
                        None => issue(key, refusal(value)),
                    }
                }
                "tracks" => {}
                key if let Some(m) = Macro::from_key(key) => {
                    if let Err(message) = pattern.macros.read(m, value) {
                        issue(key, message);
                    }
                }
                key if DROPPED_KEYS.contains(&key) => {}
                _ => {
                    pattern.extra.insert(Self::canonical_key(key), value.clone());
                }
            }
        }
        match object.get("tracks") {
            Some(Value::Array(tracks)) => {
                pattern.tracks = tracks
                    .iter()
                    .enumerate()
                    .filter_map(|(i, track)| Track::from_json(track, &format!("{at}.tracks[{i}]"), issues))
                    .collect();
            }
            Some(Value::Null) | None => {}
            Some(_) => issues.push(Issue::new(format!("{at}.tracks"), "tracks is not an array, skipped")),
        }
        if pattern.tracks.len() > MAX_TRACKS {
            let message = format!("{} tracks, only the first {MAX_TRACKS} play", pattern.tracks.len());
            issues.push(Issue::new(format!("{at}.tracks"), message));
        }
        Some(pattern)
    }

    /// Save the non-default fields, the other keys, and the tracks last.
    pub fn to_json(&self) -> Value {
        let mut object = Object::new();
        if !self.id.is_empty() {
            object.insert("id", Value::from(self.id.as_str()));
        }
        if let Some(name) = &self.name {
            object.insert("name", Value::from(name.as_str()));
        }
        let defaults = Self::default();
        if self.beat_count != defaults.beat_count {
            object.insert("beatCount", Value::from(self.beat_count));
        }
        if !self.description.is_empty() {
            object.insert("description", Value::from(self.description.as_str()));
        }
        if !self.tags.is_empty() {
            object.insert("tags", Value::Array(self.tags.iter().map(|t| Value::from(t.as_str())).collect()));
        }
        if self.groove != defaults.groove {
            object.insert("groove", self.groove.to_value());
        }
        if self.groove_amount != defaults.groove_amount {
            object.insert("grooveAmount", Value::Number(self.groove_amount));
        }
        self.macros.write(&mut object);
        for (key, value) in self.extra.iter() {
            object.insert(key, value.clone());
        }
        if !self.tracks.is_empty() {
            object.insert("tracks", Value::Array(self.tracks.iter().map(Track::to_json).collect()));
        }
        Value::Object(object)
    }
}

/// Tags as an array of strings, or the `{"0": "rock", "1": "70s"}` object an
/// older save wrote by mistake (39 of the 42 demo patterns): written back as
/// an array, which the web version reads as well.
fn tags_from_json(value: &Value) -> Option<Vec<String>> {
    let items: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(object) => object.iter().map(|(_, item)| item).collect(),
        _ => return None,
    };
    items.into_iter().map(|item| item.as_str().map(str::to_owned)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;
    use crate::note::Note;

    fn load(text: &str) -> (Pattern, Vec<Issue>) {
        let mut issues = Vec::new();
        let pattern = Pattern::from_json(&json::parse(text).unwrap(), "p", &mut issues).unwrap();
        (pattern, issues)
    }

    #[test]
    fn saves_only_what_differs_from_the_defaults() {
        let (pattern, issues) = load(r#"{"id":" rock ","name":"Rock","beatCount":4,"bpm":120,"_revision":3}"#);
        assert!(issues.is_empty());
        assert_eq!(pattern.to_json().to_json(), r#"{"id":"rock","name":"Rock"}"#);
    }

    #[test]
    fn drops_the_web_header_and_renames_the_generator_keys() {
        let (pattern, issues) = load(r#"{"application":"other","url":"u","_autoGenGenre":"house","x":1,"bpm":97.5}"#);
        assert!(issues.is_empty());
        assert_eq!(pattern.to_json().to_json(), r#"{"autoGenre":"house","x":1}"#);
    }

    #[test]
    fn a_length_past_what_a_file_may_hold_is_reported_and_the_default_kept() {
        let (pattern, issues) = load(
            r#"{"beatCount":1025,"tracks":[{"beatCount":1e9,"stepsPerBeat":97,"loopLength":-98305,
                "notes":[{"beat":-1025,"step":98305,"retriggerCount":65,"velocity":1e308}]}]}"#,
        );
        let (track, note) = (&pattern.tracks[0], &pattern.tracks[0].notes[0]);
        assert_eq!((pattern.beat_count, track.beat_count, track.steps_per_beat, track.loop_steps), (4, 4, 4, None));
        assert_eq!((note.beat, note.step, note.retrigger_count, note.velocity), (0, 0, 1, Note::default().velocity));
        let issues: Vec<_> = issues.iter().map(|issue| format!("{}: {}", issue.at, issue.message)).collect();
        assert_eq!(
            issues,
            [
                "p.beatCount: out of range (1025), default kept",
                "p.tracks[0].beatCount: past 1024 (1000000000), default kept",
                "p.tracks[0].stepsPerBeat: past 96 (97), default kept",
                "p.tracks[0].loopLength: below 0 (-98305), default kept",
                "p.tracks[0].notes[0].beat: below 0 (-1025), default kept",
                "p.tracks[0].notes[0].step: past 98304 (98305), default kept",
                "p.tracks[0].notes[0].retriggerCount: past 64 (65), default kept",
                "p.tracks[0].notes[0].velocity: out of range (1e+308), default kept",
            ]
        );
        // The longest a file may hold loads as written.
        let (pattern, issues) =
            load(r#"{"beatCount":1024,"tracks":[{"beatCount":1024,"stepsPerBeat":96,"loopLength":98304}]}"#);
        assert!(issues.is_empty(), "{issues:#?}");
        assert_eq!((pattern.beat_count, pattern.tracks[0].loop_steps), (1024, Some(98304)));
    }

    #[test]
    fn a_place_before_the_first_beat_or_a_length_of_none_is_reported() {
        let (pattern, issues) = load(
            r#"{"tracks":[{"beatCount":0,"stepsPerBeat":-2,"loopLength":0,
                "notes":[{"beat":-2},{"beat":1,"step":-1},{"retriggerCount":-3}]}]}"#,
        );
        let track = &pattern.tracks[0];
        assert_eq!((track.beat_count, track.steps_per_beat, track.loop_steps), (4, 4, Some(0)));
        let places: Vec<_> = track.notes.iter().map(|n| (n.beat, n.step, n.retrigger_count)).collect();
        assert_eq!(places, [(0, 0, 1), (1, 0, 1), (0, 0, 1)]);
        let issues: Vec<_> = issues.iter().map(|issue| format!("{}: {}", issue.at, issue.message)).collect();
        assert_eq!(
            issues,
            [
                "p.tracks[0].beatCount: below 1 (0), default kept",
                "p.tracks[0].stepsPerBeat: below 1 (-2), default kept",
                "p.tracks[0].notes[0].beat: below 0 (-2), default kept",
                "p.tracks[0].notes[1].step: below 0 (-1), default kept",
                "p.tracks[0].notes[2].retriggerCount: below 0 (-3), default kept",
            ]
        );
    }

    #[test]
    fn tracks_past_the_limit_are_kept_and_reported() {
        let tracks = vec![r#"{"name":"T"}"#; MAX_TRACKS + 1].join(",");
        let (pattern, issues) = load(&format!(r#"{{"tracks":[{tracks}]}}"#));
        assert_eq!(pattern.tracks.len(), MAX_TRACKS + 1);
        assert_eq!(issues, [Issue::new("p.tracks", "65 tracks, only the first 64 play")]);
    }

    #[test]
    fn a_track_plays_its_own_groove_else_the_pattern_s() {
        let (pattern, issues) = load(
            r#"{"groove":{"timing":[0,1]},"grooveAmount":0.2,
                "tracks":[{"name":"HAT"},{"name":"KICK","groove":{},"grooveAmount":0.5}]}"#,
        );
        assert!(issues.is_empty(), "{issues:?}");
        let [hat, kick] = [&pattern.tracks[0], &pattern.tracks[1]];
        assert_eq!(pattern.groove_of(hat), (&Groove::swing(2), 0.2), "no groove of its own: the pattern's");
        assert_eq!(pattern.groove_of(kick), (&Groove::default(), 0.5), "straight of its own");
        assert_eq!(
            pattern.to_json().to_json(),
            r#"{"groove":{"timing":[0,1]},"grooveAmount":0.2,"tracks":[{"name":"HAT"},{"name":"KICK","groove":{},"grooveAmount":0.5}]}"#
        );
        let (pattern, issues) = load(r#"{"groove":{"timing":[9]},"grooveAmount":2}"#);
        assert_eq!((pattern.groove, pattern.groove_amount), (Groove::default(), 0.0));
        assert_eq!(issues.iter().map(|i| i.at.as_str()).collect::<Vec<_>>(), ["p.groove", "p.grooveAmount"]);
    }

    #[test]
    fn reads_web_object_tags() {
        assert_eq!(load(r#"{"tags":{"0":"a","1":"b"}}"#).0.tags, ["a", "b"]);
        assert_eq!(load(r#"{"tags":["c"]}"#).0.tags, ["c"]);
        let (pattern, issues) = load(r#"{"tags":[1]}"#);
        assert!(pattern.tags.is_empty());
        assert_eq!(issues[0].at, "p.tags");
    }
}
