//! A library file (`assets/data/library.json`): `{info, songs, patterns}`, the
//! patterns being shared by every song of the file, and the synth presets
//! saved with it (`synthPresets`).

use std::collections::HashSet;

use crate::ids::{TakenIds, slugify};
use crate::json::{self, Object, ParseError, Value};
use crate::pattern::{Pattern, pattern_index};
use crate::pattern_engine::{MAX_PASS_HITS, is_over_pass_hits};
use crate::record::{Issue, refusal, text_from_json};
use crate::song::{DEFAULT_BPM, DroppedClip, Song, bpm_from_json, songs_from_json};
use crate::wording::count_label;

#[derive(Debug, Clone, PartialEq)]
pub struct Library {
    /// Free-form header (`name`, `description`, `date`…), kept as written.
    pub info: Object,
    /// The session's tempo: every pattern plays at it, a song at its own.
    pub bpm: f64,
    /// The name of the kit the tracks draw their samples from; `None` for a
    /// file saved before the kit was kept (the kit in use stays).
    pub kit: Option<String>,
    pub songs: Vec<Song>,
    pub patterns: Vec<Pattern>,
    /// The synth presets saved with the library, by key, over the assets'
    /// ones: `null` for one of the assets' deleted. `None` for a file saved
    /// before they were.
    pub synths: Option<Object>,
}

impl Default for Library {
    fn default() -> Self {
        Self { info: Object::new(), bpm: DEFAULT_BPM, kit: None, songs: Vec::new(), patterns: Vec::new(), synths: None }
    }
}

/// The key of the synth presets in a library file.
const SYNTHS_KEY: &str = "synthPresets";
/// The key of the kit in a library or project file.
const KIT_KEY: &str = "kit";

/// The kit a library or project file names, if any: a value that is not a
/// name is reported and left out.
fn kit_from_json(value: &Value, issues: &mut Vec<Issue>) -> Option<String> {
    let raw = value.get(KIT_KEY)?;
    let name = raw.as_str().filter(|name| !name.is_empty());
    if name.is_none() {
        issues.push(Issue::new(KIT_KEY, format!("not a kit name ({}), the kit in use kept", raw.to_json())));
    }
    name.map(str::to_owned)
}

/// What a load had to repair or leave out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoadReport {
    /// Song clips whose pattern reference is unusable.
    pub dropped_clips: Vec<DroppedClip>,
    /// Values replaced by their default, items skipped.
    pub issues: Vec<Issue>,
}

impl LoadReport {
    /// The status line saying what loading `file` repaired, `None` when
    /// nothing: how many values took their default and song clips were
    /// dropped, and the first of each.
    #[must_use]
    pub fn summary(&self, file: &str) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(first) = self.issues.first() {
            parts.push(format!("{} repaired, first: {first}", count_label(self.issues.len(), "value"),));
        }
        if let Some(first) = self.dropped_clips.first() {
            parts.push(format!(
                "{} dropped, first: {}: {}",
                count_label(self.dropped_clips.len(), "song clip"),
                first.pattern,
                first.reason.text()
            ));
        }
        (!parts.is_empty()).then(|| format!("{file}: {}", parts.join("; ")))
    }
}

impl Library {
    /// Parse and load a library file.
    pub fn parse(text: &str) -> Result<(Self, LoadReport), ParseError> {
        Ok(Self::from_json(&json::parse(text)?))
    }

    /// Load as the app does: every pattern gets
    /// a unique id (a missing one is made from its name), then songs are
    /// checked against those ids.
    pub fn from_json(value: &Value) -> (Self, LoadReport) {
        let mut report = LoadReport::default();
        if value.as_object().is_none() {
            report.issues.push(Issue::new("", "not an object, nothing read"));
        }
        let info = info_from_json(value, &mut report.issues);

        let raw_patterns = match value.get("patterns") {
            None => &[][..],
            Some(raw) => raw.as_array().unwrap_or_else(|| {
                report.issues.push(Issue::new("patterns", refusal(raw)));
                &[]
            }),
        };
        // A file older than the session tempo has one per pattern: the first plays on.
        let bpm = match (value.get("bpm"), raw_patterns.first().and_then(|p| p.get("bpm"))) {
            (Some(raw), _) => bpm_from_json(raw, "bpm", &mut report.issues),
            (None, Some(raw)) => bpm_from_json(raw, "patterns[0].bpm", &mut report.issues),
            (None, None) => DEFAULT_BPM,
        };
        let mut read: Vec<(usize, Pattern)> = raw_patterns
            .iter()
            .enumerate()
            .filter_map(|(i, raw)| {
                let at = format!("patterns[{i}]");
                let pattern = Pattern::from_json(raw, &at, &mut report.issues)?;
                if is_over_pass_hits(&pattern) {
                    let message =
                        format!("plays more than {MAX_PASS_HITS} hits a pass: the notes past them are silent");
                    report.issues.push(Issue::new(at, message));
                }
                Some((i, pattern))
            })
            .collect();
        assign_pattern_ids(&mut read, &mut report.issues);
        let patterns: Vec<Pattern> = read.into_iter().map(|(_, p)| p).collect();

        let known_ids = patterns.iter().map(|p| p.id.clone()).collect();
        let (songs, dropped) =
            songs_from_json(value.get("songs").unwrap_or(&Value::Null), &known_ids, &mut report.issues);
        report.dropped_clips = dropped;
        let synths = value.get(SYNTHS_KEY).map(|raw| synths_from_json(raw, &mut report.issues));
        let kit = kit_from_json(value, &mut report.issues);
        (Self { info, bpm, kit, songs, patterns, synths }, report)
    }

    pub fn to_json(&self) -> Value {
        let mut object = Object::new();
        object.insert("info", Value::Object(self.info.clone()));
        object.insert("bpm", Value::from(self.bpm));
        if let Some(kit) = &self.kit {
            object.insert(KIT_KEY, Value::from(kit.as_str()));
        }
        object.insert("songs", Value::Array(self.songs.iter().map(Song::to_json).collect()));
        object.insert("patterns", Value::Array(self.patterns.iter().map(Pattern::to_json).collect()));
        if let Some(synths) = &self.synths {
            object.insert(SYNTHS_KEY, Value::Object(synths.clone()));
        }
        Value::Object(object)
    }

    /// The file text, indented like the app writes it (2 spaces, final newline).
    pub fn to_file_text(&self) -> String {
        self.to_json().to_file_text()
    }

    pub fn pattern(&self, id: &str) -> Option<&Pattern> {
        self.patterns.iter().find(|p| p.id == id)
    }

    /// The index of the pattern of id `id`.
    #[must_use]
    pub fn pattern_index(&self, id: &str) -> Option<usize> {
        pattern_index(&self.patterns, id)
    }

    /// The index of the song of id `id`.
    #[must_use]
    pub fn song_index(&self, id: &str) -> Option<usize> {
        self.songs.iter().position(|s| s.id == id)
    }

    /// Add `song`, with the patterns of `source` it plays that this library
    /// lacks (those it holds under the same id are kept); the patterns added.
    pub fn add_song_from(&mut self, song: &Song, source: &Self) -> &[Pattern] {
        let before = self.patterns.len();
        for clip in &song.clips {
            if self.pattern(&clip.pattern_id).is_none()
                && let Some(pattern) = source.pattern(&clip.pattern_id)
            {
                self.patterns.push(pattern.clone());
            }
        }
        self.songs.push(song.clone());
        &self.patterns[before..]
    }

    /// A project file (the record the song panel
    /// saves and exports as `.odbox`): the header's description and date,
    /// the session tempo, the kit, the patterns, the songs, what is selected, and `stamp` (key
    /// and time in ms: `savedAt` or `exportedAt`).
    pub fn project_record(
        &self,
        name: &str,
        selected_pattern: usize,
        selected_song: usize,
        stamp: (&str, f64),
    ) -> Value {
        let info = |key: &str| self.info.get(key).cloned().unwrap_or_else(|| Value::from(""));
        let mut object = Object::new();
        object.insert("name", Value::from(name));
        object.insert("description", info("description"));
        object.insert("date", info("date"));
        object.insert("bpm", Value::from(self.bpm));
        if let Some(kit) = &self.kit {
            object.insert(KIT_KEY, Value::from(kit.as_str()));
        }
        object.insert("patterns", Value::Array(self.patterns.iter().map(Pattern::to_json).collect()));
        object.insert("selectedPattern", Value::from(selected_pattern as f64));
        object.insert("songs", Value::Array(self.songs.iter().map(Song::to_json).collect()));
        object.insert("selectedSong", Value::from(selected_song as f64));
        object.insert(stamp.0, Value::from(stamp.1));
        Value::Object(object)
    }

    /// A project file of song `index` alone (File > Export song): the song,
    /// the patterns its clips play, in the library's order, and the presets
    /// of `synths` their synth tracks play, under `synthPresets`; named after
    /// the song. Its rows name only those patterns. `None` past the last song.
    #[must_use]
    pub fn song_record(&self, index: usize, synths: &Object, stamp: (&str, f64)) -> Option<Value> {
        let mut song = self.songs.get(index)?.clone();
        let played: HashSet<&str> = song.clips.iter().map(|c| c.pattern_id.as_str()).collect();
        let patterns: Vec<Pattern> = self.patterns.iter().filter(|p| played.contains(p.id.as_str())).cloned().collect();
        for rows in [&mut song.row_order, &mut song.muted_rows, &mut song.solo_rows] {
            rows.retain(|id| played.contains(id.as_str()));
        }
        let mut presets = Object::new();
        let tracks = patterns.iter().flat_map(|p| &p.tracks);
        for key in tracks.filter(|t| t.use_synth).filter_map(|t| t.synth_preset.as_deref()) {
            if let Some(preset) = synths.get(key) {
                presets.insert(key, preset.clone());
            }
        }
        let name = song.name.clone();
        let alone = Self {
            info: self.info.clone(),
            bpm: self.bpm,
            kit: self.kit.clone(),
            songs: vec![song],
            patterns,
            synths: None,
        };
        let mut record = alone.project_record(&name, 0, 0, stamp);
        if let Some(object) = record.as_object_mut() {
            object.insert(SYNTHS_KEY, Value::Object(presets));
        }
        Some(record)
    }

    /// Whether `value` is a project file's: it has a `patterns` array.
    #[must_use]
    pub fn is_project_record(value: &Value) -> bool {
        value.get("patterns").is_some_and(|patterns| patterns.as_array().is_some())
    }

    /// Read a project file:
    /// `None` without a `patterns` array. Its name, description and date
    /// replace those of `info`, the header kept otherwise.
    pub fn from_project_record(value: &Value, info: &Object) -> Option<ProjectRecord> {
        if !Self::is_project_record(value) {
            return None;
        }
        let (mut library, mut report) = Self::from_json(value);
        let mut text = |key: &str| text_from_json(value.get(key), key, &mut report.issues);
        let name = Some(text("name")).filter(|name| !name.is_empty());
        library.info = info.clone();
        for key in ["description", "date"] {
            library.info.insert(key, Value::from(text(key)));
        }
        // `selectedPatternIdx`, `selectedSongIdx`: the web version's keys, older saves.
        let selected_pattern = selected_index(value, ["selectedPattern", "selectedPatternIdx"], &mut report.issues);
        let selected_song = selected_index(value, ["selectedSong", "selectedSongIdx"], &mut report.issues);
        Some(ProjectRecord { name, library, report, selected_pattern, selected_song })
    }
}

/// A library's header: `info`, or `infos` in files from the web version and
/// older saves; empty (and said) when the one found is not an object.
fn info_from_json(value: &Value, issues: &mut Vec<Issue>) -> Object {
    let Some((key, raw)) = value.first_of(["info", "infos"]) else {
        return Object::new();
    };
    raw.as_object().cloned().unwrap_or_else(|| {
        issues.push(Issue::new(key, refusal(raw)));
        Object::new()
    })
}

/// The pattern or song a project file selects, under the first of `keys` it
/// has: a whole number from 0, else 0 (and said).
fn selected_index(value: &Value, keys: [&str; 2], issues: &mut Vec<Issue>) -> usize {
    let Some((key, raw)) = value.first_of(keys) else { return 0 };
    // Past `u32::MAX` is no list's index: refused like a fraction.
    let index = raw.to_number().filter(|n| n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(n));
    index.map_or_else(
        || {
            issues.push(Issue::new(key, refusal(raw)));
            0
        },
        |n| n as usize,
    )
}

/// A project file read back ([`Library::from_project_record`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectRecord {
    /// Its name, when it has one (else the file's).
    pub name: Option<String>,
    pub library: Library,
    pub report: LoadReport,
    pub selected_pattern: usize,
    pub selected_song: usize,
}

/// The synth presets of a library file: an object of presets (objects), or
/// `null` for one deleted; anything else is left out and reported.
fn synths_from_json(raw: &Value, issues: &mut Vec<Issue>) -> Object {
    let Some(object) = raw.as_object() else {
        issues.push(Issue::new(SYNTHS_KEY, "not an object: no synth preset read"));
        return Object::new();
    };
    let (presets, others): (Vec<_>, Vec<_>) =
        object.iter().partition(|(_, preset)| matches!(preset, Value::Object(_) | Value::Null));
    issues.extend(
        others.iter().map(|(key, _)| Issue::new(format!("{SYNTHS_KEY}.{key}"), "not a synth preset: left out")),
    );
    presets.into_iter().map(|(key, preset)| (key.to_owned(), preset.clone())).collect()
}

/// Give every pattern (with its index in the file) a unique id: an id
/// written is kept, the first time it is met; a missing one is the slug of
/// the name, and an id met before is renamed (an issue), each made unique
/// against all the ids written. A clip naming a repeated id plays the first.
fn assign_pattern_ids(patterns: &mut [(usize, Pattern)], issues: &mut Vec<Issue>) {
    let mut taken = TakenIds::default();
    let repeated: Vec<bool> = patterns.iter().map(|(_, p)| !p.id.is_empty() && !taken.insert(p.id.clone())).collect();
    for ((i, pattern), repeated) in patterns.iter_mut().zip(repeated) {
        if pattern.id.is_empty() {
            pattern.id = taken.unique_id(&slugify(pattern.display_name()), Pattern::ID_FALLBACK);
        } else if repeated {
            let id = taken.unique_id(&pattern.id, Pattern::ID_FALLBACK);
            let message = format!("\"{}\" is the id of an earlier pattern: \"{id}\" used", pattern.id);
            issues.push(Issue::new(format!("patterns[{i}].id"), message));
            pattern.id = id;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue_paths(report: &LoadReport) -> Vec<&str> {
        report.issues.iter().map(|i| i.at.as_str()).collect()
    }

    #[test]
    fn a_header_or_pattern_list_of_the_wrong_type_is_said() {
        let (library, report) = Library::parse(r#"{"info":[1],"patterns":{"a":1}}"#).unwrap();
        assert!(library.info.is_empty() && library.patterns.is_empty());
        assert_eq!(issue_paths(&report), ["info", "patterns"]);
        let (_, report) = Library::parse("[]").unwrap();
        assert_eq!(
            report.summary("a.json").as_deref(),
            Some("a.json: 1 value repaired, first: not an object, nothing read")
        );
        let text = r#"{"name":[],"patterns":[],"description":{},"songs":[{"name":{},"description":[1]}]}"#;
        let read = Library::from_project_record(&json::parse(text).unwrap(), &Object::new()).unwrap();
        assert_eq!(issue_paths(&read.report), ["songs[0].name", "songs[0].description", "name", "description"]);
        assert_eq!(read.name, None);
        let (_, report) = Library::parse("{}").unwrap();
        assert!(report.issues.is_empty());
    }

    #[test]
    fn a_macro_out_of_range_is_said() {
        let text = r#"{"patterns":[{"name":"a","composeEnergy":150,"composeComplexity":20,"composeVariation":"x"}]}"#;
        let (library, report) = Library::parse(text).unwrap();
        assert_eq!(issue_paths(&report), ["patterns[0].composeEnergy", "patterns[0].composeVariation"]);
        assert_eq!(report.issues[0].message, "not a number from 0 to 100 (150), 50 used");
        let macros = library.patterns[0].macros;
        assert_eq!((macros.energy, macros.complexity, macros.variation), (50.0, 20.0, 50.0));
    }

    #[test]
    fn a_selection_that_is_no_index_is_said() {
        let read = |text: &str| Library::from_project_record(&json::parse(text).unwrap(), &Object::new()).unwrap();
        let record = read(r#"{"patterns":[],"selectedPattern":"2","selectedSongIdx":1}"#);
        assert_eq!((record.selected_pattern, record.selected_song), (2, 1));
        assert!(record.report.issues.is_empty());
        let record = read(r#"{"patterns":[],"selectedPattern":1.5,"selectedSong":-1}"#);
        assert_eq!((record.selected_pattern, record.selected_song), (0, 0));
        assert_eq!(issue_paths(&record.report), ["selectedPattern", "selectedSong"]);
    }

    #[test]
    fn assigns_missing_ids_from_names() {
        let (library, report) =
            Library::parse(r#"{"patterns":[{"name":"Rock"},{"name":"Rock"},{"id":"x"},{},{"name":"***"}]}"#).unwrap();
        let ids: Vec<_> = library.patterns.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["rock", "rock-2", "x", "pattern", "pattern-2"]);
        assert!(report.issues.is_empty());
    }

    #[test]
    fn an_id_written_twice_is_made_unique_and_said() {
        // A slug never takes an id written further on; a repeated id is renamed.
        let text = r#"{"patterns":[{"name":"Rock"},{"id":"rock"},{"id":"x"},{"id":"x"}],
            "songs":[{"name":"s","clips":[{"pattern":"x"}]}]}"#;
        let (library, report) = Library::parse(text).unwrap();
        let ids: Vec<_> = library.patterns.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["rock-2", "rock", "x", "x-2"]);
        assert_eq!(issue_paths(&report), ["patterns[3].id"]);
        assert_eq!(report.issues[0].message, r#""x" is the id of an earlier pattern: "x-2" used"#);
        assert_eq!(library.songs[0].clips[0].pattern_id, "x");
    }

    #[test]
    fn a_song_record_holds_the_song_its_patterns_and_their_synth_presets() {
        let (library, _) = Library::parse(
            r#"{"bpm":97,"kit":"human","songs":[{"name":"one","clips":[{"pattern":"b"}],"rowOrder":["a","b"],"mutedRows":["a"]},
                {"name":"two","clips":[{"pattern":"a"}]}],
                "patterns":[{"name":"a","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"other"}]},
                {"name":"b","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"lead"},
                {"name":"KICK","synthPreset":"off"}]}]}"#,
        )
        .unwrap();
        let synths = json::parse(r#"{"lead":{"vco1":{"gain":0.5}},"other":{},"off":{}}"#).unwrap();
        let synths = synths.as_object().unwrap();
        let record = library.song_record(0, synths, ("exportedAt", 5.0)).unwrap();
        let read = Library::from_project_record(&record, &Object::new()).unwrap();
        assert_eq!(read.name.as_deref(), Some("one"));
        assert_eq!(read.library.songs.len(), 1);
        assert_eq!(read.library.songs[0].row_order, ["b"]);
        assert!(read.library.songs[0].muted_rows.is_empty());
        assert_eq!(read.library.patterns, library.patterns[1..]);
        assert_eq!((read.library.bpm, read.library.kit.as_deref()), (97.0, Some("human")));
        let presets = read.library.synths.unwrap();
        assert_eq!(presets.iter().map(|(k, _)| k).collect::<Vec<_>>(), ["lead"], "only those its synth tracks play");
        assert!(library.song_record(2, synths, ("exportedAt", 5.0)).is_none());
    }

    #[test]
    fn project_records_round_trip() {
        let (library, _) = Library::parse(
            r#"{"infos":{"name":"lib","date":"2026","url":"u"},"bpm":97,"songs":[{"name":"s","clips":[{"pattern":"b"}]}],
                "patterns":[{"name":"a"},{"name":"b"}]}"#,
        )
        .unwrap();
        let record = library.project_record("My song", 1, 0, ("savedAt", 5.0));
        let keys: Vec<_> = record.as_object().unwrap().iter().map(|(k, _)| k.to_owned()).collect();
        assert_eq!(
            keys,
            ["name", "description", "date", "bpm", "patterns", "selectedPattern", "songs", "selectedSong", "savedAt"]
        );
        let read = Library::from_project_record(&record, &library.info).unwrap();
        assert_eq!(read.name.as_deref(), Some("My song"));
        assert_eq!((read.selected_pattern, read.selected_song), (1, 0));
        assert_eq!(read.library.bpm, 97.0);
        assert_eq!(read.library.songs, library.songs);
        assert_eq!(read.library.patterns, library.patterns);
        assert_eq!(read.library.info.get("url").and_then(Value::as_str), Some("u"));
        assert_eq!(read.library.synths, None, "a project file holds no synth presets");
        assert_eq!(read.library.info.get("description").and_then(Value::as_str), Some(""));
        assert!(Library::from_project_record(&json::parse(r#"{"songs":[]}"#).unwrap(), &Object::new()).is_none());
    }

    #[test]
    fn synth_presets_are_kept_and_a_wrong_one_is_left_out() {
        let text = r#"{"synthPresets":{"a":{"vco1":{"gain":0.5}},"gone":null,"bad":3},"patterns":[]}"#;
        let (library, report) = Library::parse(text).unwrap();
        let synths = library.synths.as_ref().unwrap();
        assert_eq!(synths.iter().map(|(k, _)| k).collect::<Vec<_>>(), ["a", "gone"]);
        assert_eq!(report.issues, [Issue::new("synthPresets.bad", "not a synth preset: left out")]);
        let again = Library::parse(&library.to_file_text()).unwrap().0;
        assert_eq!(again, library);
        assert_eq!(Library::parse("{}").unwrap().0.synths, None, "a file from before");
        let (library, report) = Library::parse(r#"{"synthPresets":[]}"#).unwrap();
        assert_eq!(library.synths, Some(Object::new()));
        assert_eq!(report.issues.len(), 1);
    }

    #[test]
    fn the_kit_is_kept_in_a_library_and_a_project() {
        let (library, report) = Library::parse(r#"{"kit":"human","patterns":[]}"#).unwrap();
        assert_eq!((library.kit.as_deref(), report.issues.len()), (Some("human"), 0));
        assert_eq!(library.to_json().get("kit").cloned(), Some(Value::from("human")));
        let record = library.project_record("p", 0, 0, ("savedAt", 0.0));
        let read = Library::from_project_record(&record, &Object::new()).unwrap();
        assert_eq!(read.library.kit.as_deref(), Some("human"));
        let (none, _) = Library::parse(r#"{"patterns":[]}"#).unwrap();
        assert_eq!((none.kit.as_deref(), none.to_json().get("kit").cloned()), (None, None), "an older file: no kit");
        let (wrong, report) = Library::parse(r#"{"kit":3,"patterns":[]}"#).unwrap();
        assert_eq!(wrong.kit, None);
        assert_eq!(report.issues, [Issue::new("kit", "not a kit name (3), the kit in use kept")]);
    }

    #[test]
    fn songs_see_the_assigned_ids() {
        let (library, report) = Library::parse(
            r#"{"songs":[{"clips":[{"pattern":"rock"},{"pattern":"jazz"}]}],"patterns":[{"name":"Rock"}]}"#,
        )
        .unwrap();
        assert_eq!(library.songs[0].clips.len(), 1);
        assert_eq!(
            report.dropped_clips,
            [DroppedClip { pattern: "jazz".into(), reason: crate::song::DropReason::UnknownPattern }]
        );
        assert!(library.pattern("rock").is_some());
    }

    #[test]
    fn a_song_brings_the_patterns_it_plays_that_are_missing() {
        let (source, _) = Library::parse(
            r#"{"patterns":[{"id":"a","name":"A"},{"id":"b","name":"B"},{"id":"c"}],
            "songs":[{"id":"s","clips":[{"patternId":"a","startMeasure":0,"measureCount":1},
                {"patternId":"b","startMeasure":1,"measureCount":1},{"patternId":"a","startMeasure":2,"measureCount":1}]}]}"#,
        )
        .unwrap();
        let (mut mine, _) = Library::parse(r#"{"patterns":[{"id":"b","name":"My B"}]}"#).unwrap();
        let added: Vec<&str> = mine.add_song_from(&source.songs[0], &source).iter().map(|p| p.id.as_str()).collect();
        assert_eq!(added, ["a"], "b is kept as the user's, a added once, c not played");
        assert_eq!(mine.pattern("b").and_then(|p| p.name.as_deref()), Some("My B"));
        assert_eq!(mine.songs.len(), 1);
    }

    #[test]
    fn the_session_tempo_is_the_files_else_the_first_patterns() {
        let bpm = |text: &str| {
            let (library, report) = Library::parse(text).unwrap();
            (library.bpm, report.issues)
        };
        assert_eq!(bpm(r#"{"bpm":90,"patterns":[{"bpm":140}]}"#), (90.0, vec![]));
        assert_eq!(bpm(r#"{"patterns":[{"bpm":140},{"bpm":70}]}"#), (140.0, vec![]));
        assert_eq!(bpm(r#"{"patterns":[{"name":"p"}]}"#), (DEFAULT_BPM, vec![]));
        assert_eq!(bpm(r#"{"bpm":400}"#), (DEFAULT_BPM, vec![Issue::new("bpm", "400 outside 20–300, 120 used")]));
        let (library, _) = Library::parse(r#"{"patterns":[{"name":"p","bpm":140}]}"#).unwrap();
        assert_eq!(
            library.to_json().to_json(),
            r#"{"info":{},"bpm":140,"songs":[],"patterns":[{"id":"p","name":"p"}]}"#
        );
    }
}
