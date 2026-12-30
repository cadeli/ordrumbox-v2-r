//! Songs, which place patterns on a timeline of 4/4 measures. Clips may
//! overlap and may last a fraction of a measure (a 3-beat pattern is 0.75
//! measure); only positions snap to whole measures.
// audit: allow(function size): `from_json` reads and checks the song's fields one after the other.

mod arrange;
pub mod energy;
pub mod note_lanes;
mod rows;
pub mod shake;

use crate::pattern::pattern_index;
use crate::steps::TICK;
use std::collections::HashSet;

use crate::Pattern;
use crate::automation::{AutomationLane, AutomationTarget, STEPS_PER_MEASURE};
use crate::ids::{TakenIds, slugify};
use crate::json::{Object, Value};
use crate::num::floor_u32;
use crate::record::{Issue, refusal};

/// Beats in one 4/4 measure.
pub const BEATS_PER_MEASURE: u32 = 4;

/// Transport ticks in one measure.
const MEASURE_TICKS: f64 = (TICK * BEATS_PER_MEASURE) as f64;

/// Seconds in a minute: a tempo counts beats per minute.
pub const SECONDS_PER_MINUTE: f64 = 60.0;

/// How long a beat lasts at `bpm`, in seconds.
#[must_use]
pub const fn beat_seconds(bpm: f64) -> f64 {
    SECONDS_PER_MINUTE / bpm
}

/// The tempo whose beat lasts `seconds`.
#[must_use]
pub const fn bpm_of_beat(seconds: f64) -> f64 {
    SECONDS_PER_MINUTE / seconds
}

/// Tempo bounds of the library or a song: an edit outside them is brought
/// inside, a file's tempo outside them is [`DEFAULT_BPM`], and the edit or the
/// load says so.
pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 300.0;
pub const DEFAULT_BPM: f64 = 120.0;
/// Measures of the longest song a file may hold: a clip or a loop that ends
/// past it is left out, and the load says so.
pub const MAX_LOADED_MEASURES: f64 = 10_000.0;

/// Whether a clip of `length_measures` at measure `start` ends within the
/// longest song a file may hold.
#[must_use]
pub fn is_in_longest_song(start: f64, length_measures: f64) -> bool {
    start + length_measures.max(1.0) <= MAX_LOADED_MEASURES
}

/// `bpm` inside [`MIN_BPM`]–[`MAX_BPM`]; `None` when it is not a number.
#[must_use]
pub fn clamp_bpm(bpm: f64) -> Option<f64> {
    bpm.is_finite().then(|| bpm.clamp(MIN_BPM, MAX_BPM))
}

/// The tempo `bpm` plays at: inside [`MIN_BPM`]–[`MAX_BPM`], [`DEFAULT_BPM`]
/// when it is not a number.
#[must_use]
pub fn playing_bpm(bpm: f64) -> f64 {
    clamp_bpm(bpm).unwrap_or(DEFAULT_BPM)
}

/// A tempo read from a file: a number or a numeric string (`"140"`), the
/// default when outside the bounds, reported at `at`.
#[must_use]
pub fn bpm_from_json(raw: &Value, at: &str, issues: &mut Vec<Issue>) -> f64 {
    match raw.to_number() {
        Some(bpm) if (MIN_BPM..=MAX_BPM).contains(&bpm) => bpm,
        bpm => {
            let bpm = bpm.map_or_else(|| raw.to_json(), |bpm| bpm.to_string());
            issues.push(Issue::new(at, format!("{bpm} outside {MIN_BPM}–{MAX_BPM}, {DEFAULT_BPM} used")));
            DEFAULT_BPM
        }
    }
}

/// One placement of a pattern on the timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct SongClip {
    /// Pattern **id** (never an index or a name, which change).
    pub pattern_id: String,
    /// 0-based measure where the clip starts.
    pub start_measure: u32,
    /// Length in measures, > 0, possibly fractional.
    pub length_measures: f64,
    /// How far into its pattern the clip starts, in measures, ≥ 0: 0 plays
    /// the pattern from its first beat. A part of a clip cut off or moved by
    /// an edit keeps the place in the pattern it had.
    pub offset_measures: f64,
    /// How much harder (over 0) or softer its pattern plays there than
    /// written, within [`energy::ENERGY_MAX`] either way ([`energy::shape_hits`]).
    pub energy: f64,
}

impl SongClip {
    /// Where the clip ends, in measures.
    #[must_use]
    pub fn end_measure(&self) -> f64 {
        f64::from(self.start_measure) + self.length_measures
    }

    /// Whether `measure` is inside the clip, past its start: where it can be split.
    #[must_use]
    pub fn is_split_at(&self, measure: u32) -> bool {
        measure > self.start_measure && f64::from(measure) < self.end_measure()
    }
}

/// A song: patterns placed on a timeline, its tempo, loop, rows and lanes.
#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    pub id: String,
    pub name: String,
    pub description: String,
    /// One tempo for the whole song.
    pub bpm: f64,
    /// Explicit loop length in measures; `None` loops at the end of the last
    /// clip. A song edit sets it to the end of the last clip, which may be
    /// fractional (0.75 for a clip of 3 beats).
    pub loop_measures: Option<f64>,
    pub clips: Vec<SongClip>,
    /// The pattern ids of its rows, in the order chosen; the patterns it
    /// does not name follow in the library's order.
    pub row_order: Vec<String>,
    /// The pattern ids of its rows muted (`song/rows.rs`).
    pub muted_rows: Vec<String>,
    /// The pattern ids of its rows soloed: while one is, only they play.
    pub solo_rows: Vec<String>,
    /// Lanes that switch controls of its instruments along it (`automation.rs`).
    pub automations: Vec<AutomationLane>,
}

/// A clip left out on load because its pattern reference is unusable, kept so
/// the user can be told which one went stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedClip {
    /// The referenced id, or `#index` when the clip has none.
    pub pattern: String,
    pub reason: DropReason,
}

/// Why a clip was left out on load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropReason {
    NotAnObject,
    NoPattern,
    UnknownPattern,
    PastLongestSong,
}

impl DropReason {
    /// What the user is told.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::NotAnObject => "clip is not an object",
            Self::NoPattern => "clip has no pattern",
            Self::UnknownPattern => "unknown pattern id",
            Self::PastLongestSong => "clip past the longest song",
        }
    }
}

/// An id for a new song named `name`, made from it, that none of `songs` has.
#[must_use]
pub fn free_song_id(songs: &[Song], name: &str) -> String {
    let mut taken: TakenIds = songs.iter().map(|s| s.id.clone()).collect();
    taken.unique_id(&slugify(name), Song::ID_FALLBACK)
}

/// Measure `measure` as the user reads it, counted from 1.
#[must_use]
pub fn shown_measure(measure: u32) -> u64 {
    u64::from(measure) + 1
}

/// Measures a pattern occupies: `beat_count / 4`, not floored (0.75 for 3 beats).
#[must_use]
pub fn measures_for_pattern(beat_count: i32) -> f64 {
    if beat_count <= 0 { 1.0 } else { f64::from(beat_count) / f64::from(BEATS_PER_MEASURE) }
}

/// A clip sounding at a transport tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveClip {
    /// Index of the clip's pattern in the pattern list.
    pub pattern_index: usize,
    /// Index of the clip in the song's clips.
    pub clip_index: usize,
    /// Repetition of the pattern since the clip first started, those of the
    /// song's rounds before included.
    pub loop_index: u64,
    /// Tick within the pattern.
    pub local_tick: u64,
    pub pattern_ticks: u64,
}

impl Song {
    /// The id of a song whose name gives no slug.
    pub const ID_FALLBACK: &str = "song";

    /// An empty song `id` named `name`, at the default tempo.
    #[must_use]
    pub fn new(id: String, name: String) -> Self {
        Self {
            id,
            name,
            description: String::new(),
            bpm: DEFAULT_BPM,
            loop_measures: None,
            clips: Vec::new(),
            row_order: Vec::new(),
            muted_rows: Vec::new(),
            solo_rows: Vec::new(),
            automations: Vec::new(),
        }
    }

    /// End of the furthest clip, in measures (0 without clips).
    #[must_use]
    pub fn content_measures(&self) -> f64 {
        self.clips.iter().map(SongClip::end_measure).fold(0.0, f64::max)
    }

    /// Loop length, the one the sound, the screen and the exports use:
    /// `loop_measures` as it is when set, else [`Song::content_measures`].
    #[must_use]
    pub fn length_measures(&self) -> f64 {
        match self.loop_measures {
            Some(count) if count > 0.0 => count,
            _ => self.content_measures(),
        }
    }

    /// The automation steps it spans: its length in whole measures, one at least.
    #[must_use]
    pub fn step_count(&self) -> u32 {
        self.length_measures().max(1.0).ceil() as u32 * STEPS_PER_MEASURE
    }

    /// Where transport `tick` is in the song, in measures, fractional:
    /// wrapped on [`Song::length_measures`], unwrapped when it has no length.
    #[must_use]
    pub fn measure_at_tick(&self, tick: u64) -> f64 {
        self.wrapped_measures(tick).unwrap_or(tick as f64 / MEASURE_TICKS)
    }

    /// Transport `tick` in measures, wrapped on [`Song::length_measures`];
    /// `None` when the song has no length to wrap on.
    fn wrapped_measures(&self, tick: u64) -> Option<f64> {
        let total = self.length_measures();
        (total > 0.0).then_some((tick as f64 / MEASURE_TICKS) % total)
    }

    /// Load one song: numbers read from numbers or
    /// numeric strings (`"bpm": "140"` is 140), positions floored at 0, clips referencing an
    /// unknown pattern id dropped and reported, a tempo outside the bounds
    /// replaced by the default and reported in `issues` (at `at`). `Err` when
    /// the song itself is unusable.
    pub fn from_json(
        raw: &Value,
        known_ids: &HashSet<String>,
        at: &str,
        issues: &mut Vec<Issue>,
    ) -> Result<(Self, Vec<DroppedClip>), &'static str> {
        let Some(object) = raw.as_object() else {
            return Err("not an object");
        };
        let field = |key: &str| object.get(key).filter(|v| !v.is_null());
        let clips_raw = match field("clips") {
            None => &[][..],
            Some(Value::Array(items)) => items.as_slice(),
            Some(_) => return Err("\"clips\" must be an array"),
        };

        let mut clips = Vec::new();
        let mut dropped = Vec::new();
        for (index, raw_clip) in clips_raw.iter().enumerate() {
            let Some(clip) = raw_clip.as_object() else {
                dropped.push(DroppedClip { pattern: format!("#{index}"), reason: DropReason::NotAnObject });
                continue;
            };
            // `pattern`: the web version's key, older saves.
            let reference = ["patternId", "pattern"]
                .iter()
                .find_map(|key| clip.get(key).filter(|v| !v.is_null()))
                .and_then(Value::to_text)
                .unwrap_or_default();
            let reference = reference.trim();
            if reference.is_empty() {
                dropped.push(DroppedClip { pattern: format!("#{index}"), reason: DropReason::NoPattern });
                continue;
            }
            if !known_ids.contains(reference) {
                dropped.push(DroppedClip { pattern: reference.to_owned(), reason: DropReason::UnknownPattern });
                continue;
            }
            let at = format!("{at}.clips[{index}]");
            // Without a start: the first measure; without a positive count: one measure.
            let written_start = clip_number(clip, "startMeasure", &at, |n| n >= 0.0, issues).unwrap_or(0.0);
            let start = written_start.floor();
            if start != written_start {
                let message = format!("not a whole measure ({written_start}), {start} used");
                issues.push(Issue::new(format!("{at}.startMeasure"), message));
            }
            let count = clip_number(clip, "measureCount", &at, |n| n > 0.0, issues).unwrap_or(1.0);
            let offset = clip_number(clip, "offsetMeasures", &at, |n| (0.0..=MAX_LOADED_MEASURES).contains(&n), issues)
                .unwrap_or(0.0);
            let is_energy = |n: f64| (-energy::ENERGY_MAX..=energy::ENERGY_MAX).contains(&n);
            let energy = clip_number(clip, "energy", &at, is_energy, issues).unwrap_or(0.0);
            if !is_in_longest_song(start, count) {
                dropped.push(DroppedClip { pattern: reference.to_owned(), reason: DropReason::PastLongestSong });
                continue;
            }
            clips.push(SongClip {
                pattern_id: reference.to_owned(),
                start_measure: floor_u32(start),
                length_measures: count,
                offset_measures: offset,
                energy,
            });
        }

        let text = |key: &str| field(key).and_then(Value::to_text).unwrap_or_default();
        let bpm = field("bpm").map_or(DEFAULT_BPM, |raw| bpm_from_json(raw, &format!("{at}.bpm"), issues));
        let id = match text("id").trim() {
            "" => Some(slugify(&text("name")))
                .filter(|slug| !slug.is_empty())
                .unwrap_or_else(|| Song::ID_FALLBACK.to_owned()),
            id => id.to_owned(),
        };
        let song = Self {
            id,
            name: text("name"),
            description: text("description"),
            bpm,
            loop_measures: loop_from_json(object, at, issues),
            clips,
            row_order: row_ids_from_json(field("rowOrder"), &format!("{at}.rowOrder"), issues),
            muted_rows: row_ids_from_json(field("mutedRows"), &format!("{at}.mutedRows"), issues),
            solo_rows: row_ids_from_json(field("soloRows"), &format!("{at}.soloRows"), issues),
            automations: automations_from_json(field("automations"), &format!("{at}.automations"), issues),
        };
        Ok((song, dropped))
    }

    /// The song as a file holds it.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut object = Object::new();
        object.insert("id", Value::from(self.id.as_str()));
        object.insert("name", Value::from(self.name.as_str()));
        object.insert("description", Value::from(self.description.as_str()));
        object.insert("bpm", Value::from(self.bpm));
        if let Some(count) = self.loop_measures {
            object.insert("loopMeasures", Value::from(count));
        }
        let clips = self.clips.iter().map(|clip| {
            let mut object = Object::new();
            object.insert("patternId", Value::from(clip.pattern_id.as_str()));
            object.insert("startMeasure", Value::from(clip.start_measure));
            object.insert("measureCount", Value::from(clip.length_measures));
            // Only a clip that does not start its pattern from the top has the key.
            if clip.offset_measures > 0.0 {
                object.insert("offsetMeasures", Value::from(clip.offset_measures));
            }
            // Only a clip whose energy was changed has the key.
            if clip.energy != 0.0 {
                object.insert("energy", Value::from(clip.energy));
            }
            Value::Object(object)
        });
        object.insert("clips", Value::Array(clips.collect()));
        // As the lanes below: only a song whose rows were moved, muted or soloed has the key.
        for (key, row_ids) in
            [("rowOrder", &self.row_order), ("mutedRows", &self.muted_rows), ("soloRows", &self.solo_rows)]
        {
            if !row_ids.is_empty() {
                let ids = row_ids.iter().map(|id| Value::from(id.as_str()));
                object.insert(key, Value::Array(ids.collect()));
            }
        }
        // Only a song with lanes has the key: songs without them are saved as before.
        if !self.automations.is_empty() {
            object.insert("automations", Value::Array(self.automations.iter().map(AutomationLane::to_json).collect()));
        }
        Value::Object(object)
    }

    /// This song without the lanes of `overridden` (an instrument and the
    /// control taken back from its lane), as it plays while they are.
    #[must_use]
    pub fn without_lanes(&self, overridden: &[(String, AutomationTarget)]) -> Self {
        let mut song = self.clone();
        song.automations.retain(|lane| !overridden.iter().any(|(name, target)| lane.is_for(name, *target)));
        song
    }

    /// The automation step transport `tick` is on, wrapped on the song as
    /// [`Song::active_clips_at`] wraps it.
    #[must_use]
    pub fn automation_step_at(&self, tick: u64) -> u32 {
        floor_u32(self.automation_position_at(tick))
    }

    /// [`Song::automation_step_at`] with the fraction of the step `tick` is
    /// past; 0 when the song has no length.
    #[must_use]
    pub fn automation_position_at(&self, tick: u64) -> f64 {
        self.wrapped_measures(tick).map_or(0.0, |measures| measures * f64::from(STEPS_PER_MEASURE))
    }

    /// The clips sounding at transport `tick`: the song loops over
    /// [`Song::length_measures`], and each round plays as the first, a clip
    /// from its offset in its pattern. Its repetitions are counted on from
    /// round to round, so each draws its own chances and cycles.
    #[must_use]
    pub fn active_clips_at(&self, patterns: &[Pattern], tick: u64) -> Vec<ActiveClip> {
        let Some(measures) = self.wrapped_measures(tick) else { return Vec::new() };
        let per_measure = MEASURE_TICKS;
        let song_ticks = self.length_measures() * per_measure;
        // The first round's ticks are those of the transport, whole.
        let (round, round_ticks) = ((tick as f64 / song_ticks).floor() as u64, tick as f64 % song_ticks);
        let mut active = Vec::new();
        for (index, clip) in self.clips.iter().enumerate() {
            if self.is_row_silent(&clip.pattern_id) {
                continue;
            }
            let start = f64::from(clip.start_measure);
            let count = if clip.length_measures > 0.0 { clip.length_measures } else { 1.0 };
            if measures < start || measures >= start + count {
                continue;
            }
            let Some(pattern) = pattern_index(patterns, &clip.pattern_id) else { continue };
            let beats = measures_for_pattern(patterns[pattern].beat_count()) * f64::from(BEATS_PER_MEASURE);
            let pattern_ticks = beats * f64::from(TICK);
            let elapsed = (round_ticks - start * per_measure).max(0.0) + clip.offset_measures * per_measure;
            // The repetitions of the clip in a round, the cut ones included.
            let repeats = ((count + clip.offset_measures) * per_measure / pattern_ticks).ceil() as u64;
            active.push(ActiveClip {
                pattern_index: pattern,
                clip_index: index,
                loop_index: round * repeats + (elapsed / pattern_ticks).floor() as u64,
                local_tick: (elapsed % pattern_ticks).floor() as u64,
                pattern_ticks: pattern_ticks as u64,
            });
        }
        active
    }
}

/// The pattern ids of a list of a song's rows (`at`: `rowOrder`, `mutedRows`,
/// `soloRows`), what is not one left out and reported.
fn row_ids_from_json(raw: Option<&Value>, at: &str, issues: &mut Vec<Issue>) -> Vec<String> {
    let items = match raw {
        None => return Vec::new(),
        Some(Value::Array(items)) => items,
        Some(other) => {
            issues.push(Issue::new(at, format!("not an array ({other}), no row taken from it")));
            return Vec::new();
        }
    };
    let mut ids = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        match item.as_str() {
            Some(id) => ids.push(id.to_owned()),
            None => issues.push(Issue::new(format!("{at}[{i}]"), format!("not a pattern id ({item}), left out"))),
        }
    }
    ids
}

/// The lanes of a song's `automations` (`at`), those that cannot be read left out and reported.
fn automations_from_json(raw: Option<&Value>, at: &str, issues: &mut Vec<Issue>) -> Vec<AutomationLane> {
    match raw {
        None => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .filter_map(|(i, raw)| AutomationLane::from_json(raw, &format!("{at}[{i}]"), issues))
            .collect(),
        Some(other) => {
            issues.push(Issue::new(at, format!("not an array ({other}), no automation loaded")));
            Vec::new()
        }
    }
}

/// The loop of a song, in measures, as a song edit leaves it: fractional; 0
/// is no loop. One that is no length of a song is none too, and said.
fn loop_from_json(object: &Object, at: &str, issues: &mut Vec<Issue>) -> Option<f64> {
    let read = |key| object.get(key).filter(|raw| !raw.is_null()).map(|raw| (key, raw));
    let (key, raw) = ["loopMeasures", "loopMeasureCount"].into_iter().find_map(read)?;
    let count = raw.to_number();
    let problem = match count {
        Some(count) if (0.0..=MAX_LOADED_MEASURES).contains(&count) => return Some(count).filter(|count| *count > 0.0),
        Some(count) if count > MAX_LOADED_MEASURES => format!("{count} measures, over {MAX_LOADED_MEASURES}"),
        _ => format!("not a number of measures ({})", raw.to_json()),
    };
    issues.push(Issue::new(format!("{at}.{key}"), format!("{problem}: no loop")));
    None
}

/// Load a `songs` array: unusable songs skipped, a
/// repeated id renamed `<id>-alt` (then `-alt-2`…).
pub fn songs_from_json(
    raw: &Value,
    known_ids: &HashSet<String>,
    issues: &mut Vec<Issue>,
) -> (Vec<Song>, Vec<DroppedClip>) {
    let items = match raw {
        Value::Array(items) => items.as_slice(),
        Value::Null => &[],
        other => {
            issues.push(Issue::new("songs", format!("not an array ({other}), no songs loaded")));
            &[]
        }
    };
    let mut taken = TakenIds::default();
    let mut songs = Vec::new();
    let mut dropped = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let at = format!("songs[{i}]");
        let (mut song, song_dropped) = match Song::from_json(item, known_ids, &at, issues) {
            Ok(loaded) => loaded,
            Err(e) => {
                issues.push(Issue::new(at, format!("{e}, skipped")));
                continue;
            }
        };
        if taken.contains(&song.id) {
            song.id = taken.unique_id(&format!("{}-alt", song.id), Song::ID_FALLBACK);
        } else {
            taken.insert(song.id.clone());
        }
        dropped.extend(song_dropped);
        songs.push(song);
    }
    (songs, dropped)
}

/// The number `key` of a song clip, when it is one `valid` takes; `None`
/// when the clip has none, and also (said at `at.key`) when it is not one.
fn clip_number(clip: &Object, key: &str, at: &str, valid: fn(f64) -> bool, issues: &mut Vec<Issue>) -> Option<f64> {
    let raw = clip.get(key).filter(|v| !v.is_null())?;
    let number = raw.to_number().filter(|&n| valid(n));
    if number.is_none() {
        issues.push(Issue::new(format!("{at}.{key}"), refusal(raw)));
    }
    number
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    #[test]
    fn a_tempo_is_brought_inside_the_bounds_and_not_a_number_is_none() {
        assert_eq!((clamp_bpm(5.0), clamp_bpm(140.0), clamp_bpm(900.0)), (Some(MIN_BPM), Some(140.0), Some(MAX_BPM)));
        assert_eq!(clamp_bpm(f64::NAN), None);
        assert_eq!(playing_bpm(f64::INFINITY), DEFAULT_BPM);
    }

    /// A clip of pattern `a` at `start` for `count` measures, from its top.
    fn clip(start: u32, count: f64) -> SongClip {
        SongClip {
            pattern_id: "a".into(),
            start_measure: start,
            length_measures: count,
            offset_measures: 0.0,
            energy: 0.0,
        }
    }

    fn ids(list: &[&str]) -> HashSet<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_clip_or_a_loop_past_the_longest_song_is_left_out_and_reported() {
        let raw = json::parse(
            r#"{"loopMeasures":1e9,"clips":[{"patternId":"a","startMeasure":9999,"measureCount":1},
                {"patternId":"a","startMeasure":9999,"measureCount":2},{"patternId":"a","startMeasure":1e308},
                {"patternId":"a","measureCount":1e9}]}"#,
        )
        .unwrap();
        let mut issues = Vec::new();
        let (song, dropped) = Song::from_json(&raw, &ids(&["a"]), "s", &mut issues).unwrap();
        assert_eq!(
            song.clips,
            [SongClip {
                pattern_id: "a".into(),
                start_measure: 9999,
                length_measures: 1.0,
                offset_measures: 0.0,
                energy: 0.0
            }]
        );
        assert_eq!(dropped, vec![DroppedClip { pattern: "a".into(), reason: DropReason::PastLongestSong }; 3]);
        assert_eq!(song.loop_measures, None);
        assert_eq!(issues, [Issue::new("s.loopMeasures", "1000000000 measures, over 10000: no loop")]);
    }

    #[test]
    fn coerces_and_clamps_a_loaded_song() {
        let raw = json::parse(
            r#"{"name":"Ébauche","bpm":"140","loopMeasureCount":7.9,
                "clips":[{"pattern":" a ","startMeasure":"2.7","measureCount":"0"},{"pattern":"b"},{}]}"#,
        )
        .unwrap();
        let (song, dropped) = Song::from_json(&raw, &ids(&["a"]), "s", &mut Vec::new()).unwrap();
        assert_eq!(song.id, "ebauche");
        assert_eq!(song.bpm, 140.0);
        assert_eq!(song.loop_measures, Some(7.9));
        assert_eq!(
            song.clips,
            [SongClip {
                pattern_id: "a".into(),
                start_measure: 2,
                length_measures: 1.0,
                offset_measures: 0.0,
                energy: 0.0
            }]
        );
        // A loop under a measure is kept (a song of one 2-beat clip); one of 0 is no loop.
        let short = json::parse(r#"{"name":"s","loopMeasures":0.5}"#).unwrap();
        assert_eq!(Song::from_json(&short, &ids(&[]), "s", &mut Vec::new()).unwrap().0.loop_measures, Some(0.5));
        let none = json::parse(r#"{"name":"s","loopMeasures":0}"#).unwrap();
        assert_eq!(Song::from_json(&none, &ids(&[]), "s", &mut Vec::new()).unwrap().0.loop_measures, None);
        assert_eq!(
            dropped,
            [
                DroppedClip { pattern: "b".into(), reason: DropReason::UnknownPattern },
                DroppedClip { pattern: "#2".into(), reason: DropReason::NoPattern },
            ]
        );
    }

    #[test]
    fn lengths() {
        let mut song = Song::new("s".into(), "s".into());
        assert_eq!(song.length_measures(), 0.0);
        song.clips = vec![clip(8, 4.0), clip(2, 0.75)];
        assert_eq!(song.content_measures(), 12.0);
        song.loop_measures = Some(16.0);
        assert_eq!(song.length_measures(), 16.0);
        song.loop_measures = Some(2.75);
        assert_eq!(song.length_measures(), 2.75, "a clip that ends the song inside a measure is played");
        assert_eq!(measures_for_pattern(3), 0.75);
    }

    #[test]
    fn the_transport_wraps_on_the_loop() {
        let tick = |measures: f64| (measures * MEASURE_TICKS) as u64;
        let mut song = Song::new("s".into(), "s".into());
        let at = |song: &Song, measures| song.measure_at_tick(tick(measures));

        // Nothing to loop on: the transport runs on.
        assert_eq!(at(&song, 5.5), 5.5);

        // Wrapped at the end of the last clip, 2.75 measures.
        song.clips = vec![clip(0, 2.0), clip(2, 0.75)];
        assert_eq!(at(&song, 0.0), 0.0);
        assert_eq!(at(&song, 1.5), 1.5);
        assert_eq!(at(&song, 2.75), 0.0);
        assert_eq!(at(&song, 4.0), 1.25);

        // A loop length is taken as it is, not floored.
        song.loop_measures = Some(1.5);
        assert_eq!(at(&song, 1.5), 0.0);
        assert_eq!(at(&song, 2.0), 0.5);
        assert_eq!(at(&song, 7.75), 0.25);
    }

    #[test]
    fn renames_duplicate_ids() {
        let raw = json::parse(r#"[{"id":"x"},{"id":"x"},{"id":"x"},"bad",{"clips":1}]"#).unwrap();
        let mut issues = Vec::new();
        let (songs, _) = songs_from_json(&raw, &HashSet::new(), &mut issues);
        let ids: Vec<_> = songs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["x", "x-alt", "x-alt-2"]);
        let at: Vec<_> = issues.iter().map(|i| i.at.as_str()).collect();
        assert_eq!(at, ["songs[3]", "songs[4]"]);
    }

    #[test]
    fn a_clip_keeps_its_energy_and_an_energy_out_of_range_is_told() {
        let text = r#"{"clips":[{"patternId":"a","energy":-40},{"patternId":"a","startMeasure":1},
            {"patternId":"a","startMeasure":2,"energy":300}]}"#;
        let mut issues = Vec::new();
        let (song, _) = Song::from_json(&json::parse(text).unwrap(), &ids(&["a"]), "s", &mut issues).unwrap();
        assert_eq!(song.clips.iter().map(|c| c.energy).collect::<Vec<_>>(), [-40.0, 0.0, 0.0]);
        assert_eq!(issues.iter().map(|i| i.at.as_str()).collect::<Vec<_>>(), ["s.clips[2].energy"]);
        assert_eq!(song.to_json().to_json().matches("energy").count(), 1, "only where it was changed");
    }

    #[test]
    fn a_clip_with_an_offset_starts_inside_its_pattern() {
        let patterns = [Pattern { id: "a".into(), beat_count: 8, ..Default::default() }];
        let text = r#"{"clips":[{"patternId":"a","startMeasure":1,"measureCount":3,"offsetMeasures":1.5}]}"#;
        let (song, _) = Song::from_json(&json::parse(text).unwrap(), &ids(&["a"]), "s", &mut Vec::new()).unwrap();
        assert_eq!(song.clips[0].offset_measures, 1.5);
        let at_beat = |beat: u64| song.active_clips_at(&patterns, beat * u64::from(TICK))[0];
        // Beat 4, the clip's first: 6 beats into the 8 of its pattern.
        assert_eq!((at_beat(4).loop_index, at_beat(4).local_tick), (0, 6 * u64::from(TICK)));
        assert_eq!((at_beat(6).loop_index, at_beat(6).local_tick), (1, 0), "then over");
        let written = song.to_json();
        assert!(written.to_json().contains(r#""offsetMeasures":1.5"#));
    }

    #[test]
    fn a_song_ending_on_a_short_clip_plays_it_before_looping() {
        // A 4-beat clip, then a 3-beat one at measure 1: the song is 1.75 measures.
        let patterns = [
            Pattern { id: "a".into(), beat_count: 4, ..Default::default() },
            Pattern { id: "b".into(), beat_count: 3, ..Default::default() },
        ];
        let clip_of = |id: &str, start| SongClip {
            pattern_id: id.into(),
            start_measure: start,
            length_measures: measures_for_pattern(patterns.iter().find(|p| p.id == id).unwrap().beat_count),
            offset_measures: 0.0,
            energy: 0.0,
        };
        let mut song = Song::new("s".into(), "s".into());
        song.clips = vec![clip_of("a", 0), clip_of("b", 1)];
        song.loop_measures = Some(song.content_measures());
        let at_beat = |beat: u64| {
            song.active_clips_at(&patterns, beat * u64::from(TICK)).iter().map(|c| c.clip_index).collect::<Vec<_>>()
        };
        assert_eq!(at_beat(4), [1], "the short clip sounds");
        assert_eq!(at_beat(6), [1]);
        assert_eq!(at_beat(7), [0], "then the song loops");
        assert_eq!(song.measure_at_tick(7 * u64::from(TICK)), 0.0, "and the screen with it");
    }

    #[test]
    fn a_tempo_outside_the_bounds_is_reported() {
        let mut issues = Vec::new();
        let song = Song::from_json(&json::parse(r#"{"bpm":400}"#).unwrap(), &HashSet::new(), "s", &mut issues);
        assert_eq!(song.unwrap().0.bpm, DEFAULT_BPM);
        assert_eq!(issues, [Issue::new("s.bpm", "400 outside 20–300, 120 used")]);
    }
}
