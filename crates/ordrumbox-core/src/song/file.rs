//! A song in a file: read, with what is left out or replaced said, and written.
// audit: allow(function size): `from_json` reads and checks the song's fields one after the other.

use std::collections::HashSet;

use super::{
    DEFAULT_BPM, DropReason, DroppedClip, MAX_BPM, MAX_LOADED_MEASURES, MIN_BPM, Song, SongClip, energy,
    is_in_longest_song,
};
use crate::automation::AutomationLane;
use crate::ids::{TakenIds, slugify};
use crate::json::{Object, Value};
use crate::num::floor_u32;
use crate::record::{Issue, refusal, text_from_json};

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

impl Song {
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

        let id = text_from_json(field("id"), &format!("{at}.id"), issues);
        let name = text_from_json(field("name"), &format!("{at}.name"), issues);
        let description = text_from_json(field("description"), &format!("{at}.description"), issues);
        let bpm = field("bpm").map_or(DEFAULT_BPM, |raw| bpm_from_json(raw, &format!("{at}.bpm"), issues));
        let id = match id.trim() {
            "" => Some(slugify(&name)).filter(|slug| !slug.is_empty()).unwrap_or_else(|| Song::ID_FALLBACK.to_owned()),
            id => id.to_owned(),
        };
        let song = Self {
            id,
            name,
            description,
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
