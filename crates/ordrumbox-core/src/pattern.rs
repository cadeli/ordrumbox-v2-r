//! A pattern: its length, tags, groove and tracks, loaded and saved.

use crate::ids::{TakenIds, slugify};
use std::ops::RangeInclusive;

use crate::groove::{GROOVE_AMOUNT_RANGE, Groove};
use crate::json::{Object, Value};
use crate::json_record;
use crate::pattern_macros::{Macro, Macros};
use crate::record::{Issue, JsonField, SetField, TableField, out_of_range};
use crate::steps::{DEFAULT_BEAT_COUNT, MAX_LOADED_BEAT_COUNT};
use crate::switch::is_silenced;
use crate::track::{MAX_TRACKS, Track};

/// Keys read and dropped: `_revision` is runtime state; `application` and
/// `url`, the web app's name and address, were written in every pattern;
/// `bpm`, a pattern's own tempo in older files, is the library's now
/// (`Library::from_json` takes the first one when the file has no other).
const DROPPED_KEYS: [&str; 4] = ["_revision", "application", "url", "bpm"];

/// The generator's keys under their web-version names.
const WEB_KEYS: [(&str, &str); 3] =
    [("_autoGenGenre", "autoGenre"), ("_autoGenKeyOffset", "autoKeyOffset"), ("_autoGenScale", "autoScale")];

/// What a file may give for a pattern's length; a value out of it is
/// reported and the default kept.
const LOADED_BEATS: RangeInclusive<i32> = 1..=MAX_LOADED_BEAT_COUNT;

json_record! {
    /// A pattern: tracks of notes played together, over `beat_count` beats.
    /// Table fields are saved only when they differ from their default, in
    /// this order, before the macros, the other keys and the tracks.
    pub struct Pattern {
        /// Stable id: song clips reference it, a rename never changes it. Empty
        /// until the library assigns one (see `Library`); read trimmed.
        id: String = String::new() => "id",
        /// The name it is shown by; none shows the id.
        name: Option<String> = None => "name",
        /// Beats in the pattern (a measure is 4): 1 to [`crate::steps::MAX_BEAT_COUNT`]
        /// as the editor sets them; a file may hold up to [`MAX_LOADED_BEAT_COUNT`],
        /// loaded and played as it is.
        beat_count: i32 = DEFAULT_BEAT_COUNT => "beatCount",
        /// What the pattern is, in a sentence.
        description: String = String::new() => "description",
        /// Its style first ([`Pattern::style_tag`]), then features.
        tags: Vec<String> = Vec::<String>::new() => "tags",
        /// The groove every track plays unless it has its own; straight time by default.
        groove: Groove = Groove::default() => "groove",
        /// How much of the pattern's groove plays, 0–1 ([`GROOVE_AMOUNT_RANGE`]): the delay, in beats,
        /// of its latest step.
        groove_amount: f64 = 0.0 => "grooveAmount",
    }
    other_fields {
        tracks: Vec<Track> = Vec::new(),
        /// The generation macros (`composeEnergy`…).
        macros: Macros = Macros::default(),
        /// Other keys (`autoGenre`, `autoKeyOffset`, `autoScale`, `autoGen`…),
        /// kept and written back.
        extra: Object = Object::new(),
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

    /// Whether track `t` is silent when the pattern plays by itself, without a
    /// song's lanes: by its mute, or by a solo ([`is_silenced`]).
    #[must_use]
    pub fn is_track_silent(&self, t: usize) -> bool {
        let is_any_soloed = self.tracks.iter().any(|track| track.solo);
        self.tracks.get(t).is_none_or(|track| is_silenced(track.mute, track.solo, is_any_soloed))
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

    /// Load one pattern; the id is left empty when the file has none (the
    /// library assigns ids across all its patterns).
    pub(crate) fn from_json(value: &Value, at: &str, issues: &mut Vec<Issue>) -> Option<Self> {
        let Some(object) = value.as_object() else {
            issues.push(Issue::new(at, "pattern is not an object, skipped"));
            return None;
        };
        let mut pattern = Self::default();
        let mut unknown = Vec::new();
        for (key, value) in object.iter() {
            pattern.read_key(key, value, &format!("{at}.{key}"), &mut unknown, issues);
        }
        pattern.extra.extend(unknown);
        // A blank id is replaced by one made from the name.
        pattern.id = pattern.id.trim().to_owned();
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

    /// Read `value`, the file's `key` (said at `at`): a table field, a macro,
    /// a key dropped, or another key, added to `unknown`; the tracks are read apart.
    fn read_key(
        &mut self,
        key: &str,
        value: &Value,
        at: &str,
        unknown: &mut Vec<(String, Value)>,
        issues: &mut Vec<Issue>,
    ) {
        let (min, max) = GROOVE_AMOUNT_RANGE;
        match key {
            "tracks" => {}
            "beatCount" if out_of_range(value, &LOADED_BEATS, at.to_owned(), issues) => {}
            "grooveAmount" if out_of_range(value, &(min..=max), at.to_owned(), issues) => {}
            key if let Some(m) = Macro::from_key(key) => {
                if let Err(message) = self.macros.read(m, value) {
                    issues.push(Issue::new(at, message));
                }
            }
            key if DROPPED_KEYS.contains(&key) => {}
            _ => match self.set_field(key, value) {
                SetField::Set => {}
                SetField::WrongType => issues.push(Issue::new(at, Self::refusal(key, value))),
                SetField::Unknown => unknown.push((current_key(key).to_owned(), value.clone())),
            },
        }
    }

    /// Save the non-default fields, the other keys, and the tracks last.
    pub fn to_json(&self) -> Value {
        let mut object = Object::new();
        for TableField { key, value, is_default } in self.table_fields() {
            if !is_default {
                object.insert(key, value);
            }
        }
        self.macros.write(&mut object);
        object.extend(self.extra.iter().map(|(key, value)| (key.to_owned(), value.clone())));
        if !self.tracks.is_empty() {
            object.insert("tracks", Value::Array(self.tracks.iter().map(Track::to_json).collect()));
        }
        Value::Object(object)
    }
}

/// The current name of a pattern key kept as it came (a web-version name
/// read as its current one).
fn current_key(key: &str) -> &str {
    WEB_KEYS.iter().find(|(web, _)| *web == key).map_or(key, |(_, current)| current)
}

/// Tags: an array of strings, or the `{"0": "rock", "1": "70s"}` object an
/// older save wrote by mistake (39 of the 42 demo patterns): written back as
/// an array, which the web version reads as well.
impl JsonField for Vec<String> {
    fn from_json(value: &Value) -> Option<Self> {
        let items: Vec<&Value> = match value {
            Value::Array(items) => items.iter().collect(),
            Value::Object(object) => object.iter().map(|(_, item)| item).collect(),
            _ => return None,
        };
        items.into_iter().map(|item| item.as_str().map(str::to_owned)).collect()
    }
    fn to_json(&self) -> Value {
        Value::Array(self.iter().map(|t| Value::from(t.as_str())).collect())
    }
}

/// An id for a new pattern named `name`, made from it, that none of `patterns` has.
#[must_use]
pub fn free_pattern_id(patterns: &[Pattern], name: &str) -> String {
    let mut taken: TakenIds = patterns.iter().map(|p| p.id.clone()).collect();
    taken.unique_id(&slugify(name), Pattern::ID_FALLBACK)
}

/// The index of the pattern of id `id` in `patterns`: the first, though a
/// loaded library's ids are unique.
#[must_use]
pub fn pattern_index(patterns: &[Pattern], id: &str) -> Option<usize> {
    patterns.iter().position(|p| p.id == id)
}

/// The patterns grouped by style ([`Pattern::style_tag`]): each style in
/// alphabetical order with the indices of its patterns, in their order; the
/// patterns without a style last, under `None`.
#[must_use]
pub fn by_style(patterns: &[Pattern]) -> Vec<(Option<&str>, Vec<usize>)> {
    let mut groups: Vec<(Option<&str>, Vec<usize>)> = Vec::new();
    for (index, pattern) in patterns.iter().enumerate() {
        let style = pattern.style_tag();
        match groups.iter_mut().find(|(g, _)| *g == style) {
            Some((_, indices)) => indices.push(index),
            None => groups.push((style, vec![index])),
        }
    }
    // `None` sorts first: the patterns without a style go last.
    groups.sort_by(|(a, _), (b, _)| a.is_none().cmp(&b.is_none()).then(a.cmp(b)));
    groups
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
    fn patterns_group_by_their_first_style() {
        let tagged =
            |tags: &[&str]| Pattern { tags: tags.iter().map(|t| (*t).to_owned()).collect(), ..Pattern::default() };
        let patterns = [tagged(&["rock"]), tagged(&["bass", "funk", "rock"]), tagged(&["synth"]), tagged(&["rock"])];
        assert_eq!(patterns[1].style_tag(), Some("funk"), "a feature first is passed over");
        assert_eq!(by_style(&patterns), [(Some("funk"), vec![1]), (Some("rock"), vec![0, 3]), (None, vec![2])]);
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
                "p.beatCount: past 1024 (1025), default kept",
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
    fn an_arpeggio_longer_than_it_can_play_is_reported() {
        let notes = r#"[{"retriggerCount":17,"arp":[0,7]},{"retriggerCount":16,"arp":[0,7]},{"retriggerCount":17}]"#;
        let (pattern, issues) = load(&format!(r#"{{"tracks":[{{"notes":{notes}}}]}}"#));
        assert_eq!(pattern.tracks[0].notes[0].retrigger_count, 17);
        let issues: Vec<_> = issues.iter().map(ToString::to_string).collect();
        assert_eq!(issues, ["p.tracks[0].notes[0].retriggerCount: an arpeggio plays 16 notes at most (17)"]);
    }

    #[test]
    fn a_place_before_the_first_beat_or_a_length_of_none_is_reported() {
        let (pattern, issues) = load(
            r#"{"tracks":[{"beatCount":0,"stepsPerBeat":-2,"loopLength":0,
                "notes":[{"beat":-2},{"beat":1,"step":-1},{"retriggerCount":-3}]}]}"#,
        );
        let track = &pattern.tracks[0];
        assert_eq!(
            (track.beat_count, track.steps_per_beat, track.loop_steps),
            (4, 4, None),
            "a loop of 0 steps is none"
        );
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
