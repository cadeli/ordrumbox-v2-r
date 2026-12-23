//! What the tools read: their arguments, checked, and the patterns, tracks and
//! songs they name.

use std::path::Path;

use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::names::same_name;
use ordrumbox_core::num;
use ordrumbox_core::{Library, Pattern, SetField, Track};

use super::NOT_EDITED;
use crate::editor::{Editor, SongSettings};

/// Argument `key`, which must be a string.
pub fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    optional_text(args, key)?.ok_or_else(|| format!("{key} is required"))
}

/// The path written at `key` (its spaces around trimmed); an error when
/// missing, or when it names another computer ([`is_network_path`]).
pub fn path<'a>(args: &'a Value, key: &str) -> Result<&'a Path, String> {
    let path = text(args, key)?.trim();
    if is_network_path(path) {
        return Err(format!("{key}: {path} is a network path: copy the file to this computer first"));
    }
    Ok(Path::new(path))
}

/// Whether Windows may read `path` from another computer (`\\server\share`,
/// with either slash) or a device (`\\.\`, `\??\`): opening one gives the
/// user's credentials to the server it names, which a text read by an AI
/// client could have chosen. Refused on every system alike.
fn is_network_path(path: &str) -> bool {
    let is_slash = |c: char| c == '/' || c == '\\';
    path.strip_prefix(is_slash).is_some_and(|rest| rest.starts_with(is_slash) || rest.starts_with("??"))
}

/// Argument `key`, a string when given (absent or null: `None`).
pub fn optional_text<'a>(args: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(other) => Err(format!("{key}: not a string ({other})")),
    }
}

/// Argument `key`, which must be a finite number.
pub fn number(args: &Value, key: &str) -> Result<f64, String> {
    optional_number(args, key)?.ok_or_else(|| format!("{key} is required"))
}

/// Argument `key`, a finite number when given (absent or null: `None`).
pub fn optional_number(args: &Value, key: &str) -> Result<Option<f64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) if n.is_finite() => Ok(Some(*n)),
        Some(other) => Err(format!("{key}: not a number ({other})")),
    }
}

/// Argument `key`, a whole number from 0 (a step, a measure, an index).
pub fn whole(args: &Value, key: &str) -> Result<u32, String> {
    optional_whole(args, key)?.ok_or_else(|| format!("{key} is required"))
}

/// A whole number from 0 (a step, a measure, an index).
pub fn optional_whole(args: &Value, key: &str) -> Result<Option<u32>, String> {
    let Some(n) = optional_number(args, key)? else { return Ok(None) };
    match num::whole(n).and_then(|n| u32::try_from(n).ok()) {
        Some(n) => Ok(Some(n)),
        None => Err(format!("{key}: {n} is not a whole number from 0")),
    }
}

/// `value`, given as `at` (an argument, or a path in one): refused outside
/// `min` to `max`, both included. The one wording of that refusal.
pub fn within(at: &str, value: f64, (min, max): (f64, f64)) -> Result<f64, String> {
    if (min..=max).contains(&value) { Ok(value) } else { Err(format!("{at}: {value} is outside {min} to {max}")) }
}

/// Argument `key`, true or false when given (absent or null: `None`).
pub fn optional_bool(args: &Value, key: &str) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(other) => Err(format!("{key}: not true or false ({other})")),
    }
}

/// Argument `key`, which must be an array.
pub fn list<'a>(args: &'a Value, key: &str) -> Result<&'a [Value], String> {
    match args.get(key) {
        Some(Value::Array(items)) => Ok(items),
        None | Some(Value::Null) => Err(format!("{key} is required")),
        Some(other) => Err(format!("{key}: not an array ({other})")),
    }
}

/// The track settings of `fields`, by their current key, checked: known
/// and of the right type (numbers are brought inside their range by the edit).
pub(super) fn track_fields(fields: &Object, at: &str) -> Result<Vec<(&'static str, Value)>, String> {
    let mut checked = Vec::new();
    // A track the values are tried on, for their type only.
    let mut probe = Track::default();
    for (key, value) in fields.iter() {
        let canonical = Track::canonical_key(key).filter(|k| Track::is_setting(k) && !NOT_EDITED.contains(k));
        let Some(canonical) = canonical else { return Err(format!("{at}.{key}: not a track setting")) };
        if probe.set_field(key, value) == SetField::WrongType {
            return Err(format!("{at}.{key}: wrong type ({value})"));
        }
        checked.push((canonical, value.clone()));
    }
    Ok(checked)
}

/// The song settings of `args`: its description, tempo and loop length, each when given.
pub(super) fn song_settings(args: &Value) -> Result<SongSettings<'_>, String> {
    let loop_measures = optional_number(args, "loopMeasures")?;
    if loop_measures.is_some_and(|l| l < 0.0) {
        return Err("loopMeasures: below 0".into());
    }
    Ok(SongSettings {
        description: optional_text(args, "description")?,
        bpm: optional_number(args, "bpm")?,
        loop_measures,
    })
}

// ─── Lookups ─────────────────────────────────────────────────────────────────

/// A pattern by id, else by name (trimmed, any case).
pub fn find_pattern(library: &Library, reference: &str) -> Result<usize, String> {
    library
        .pattern_index(reference.trim())
        .or_else(|| library.patterns.iter().position(|p| p.name.as_deref().is_some_and(|n| same_name(n, reference))))
        .ok_or_else(|| format!("no pattern named \"{}\" (listPatterns gives them)", reference.trim()))
}

/// The pattern and track of arguments `patternName` and `trackName`.
pub fn find_track(library: &Library, args: &Value) -> Result<(usize, usize), String> {
    let p = find_pattern(library, text(args, "patternName")?)?;
    let name = text(args, "trackName")?;
    let pattern = &library.patterns[p];
    let t = track_index(pattern, name)
        .ok_or_else(|| format!("\"{}\" has no track \"{}\"", pattern.display_name(), name.trim()))?;
    Ok((p, t))
}

/// Argument `song`, by name (any case) or index, else the selected one.
pub fn find_song(editor: &Editor, args: &Value) -> Result<usize, String> {
    let songs = &editor.library().songs;
    let found = match args.get("song") {
        None | Some(Value::Null) => {
            Some(editor.selected_song()).filter(|&s| s < songs.len()).ok_or("no song: createSong")
        }
        Some(Value::String(name)) => songs.iter().position(|s| same_name(&s.name, name)).ok_or("no such song"),
        Some(Value::Number(n)) => num::whole(*n)
            .and_then(|index| usize::try_from(index).ok())
            .filter(|&index| index < songs.len())
            .ok_or("no such song"),
        Some(_) => Err("no such song"),
    };
    found.map_err(|e| format!("{e} (listSongs gives them)"))
}

/// The track of `pattern` named `name` (trimmed, any case).
pub(super) fn track_index(pattern: &Pattern, name: &str) -> Option<usize> {
    pattern.tracks.iter().position(|t| same_name(&t.name, name))
}
