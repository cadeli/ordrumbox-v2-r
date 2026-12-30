//! The tools on songs: list, create, rename and update one, and add,
//! remove, move or repeat its clips.

use super::Tools;
use super::answers::{clip_json, count, object, song_json};
use super::arguments::{find_song, list, optional_number, optional_text, optional_whole, song_settings, text, whole};
use ordrumbox_core::json::Value;
use ordrumbox_core::song::{MAX_BPM, MIN_BPM};

impl Tools<'_> {
    pub(super) fn list_songs(&self) -> Value {
        let library = self.library();
        let songs = (0..library.songs.len()).map(|s| song_json(library, s));
        object([("songs", Value::Array(songs.collect())), ("selected", count(self.editor.selected_song()))])
    }

    /// A clip of `createSong`: its pattern, start and length.
    pub(super) fn clip(&self, item: &Value, at: &str) -> Result<(String, u32, Option<f64>), String> {
        let p = self.pattern(text(item, "patternName").map_err(|e| format!("{at}.{e}"))?)?;
        let start = optional_whole(item, "startMeasure").map_err(|e| format!("{at}.{e}"))?.unwrap_or(0);
        let length = optional_number(item, "measureCount").map_err(|e| format!("{at}.{e}"))?;
        if length.is_some_and(|l| l <= 0.0) {
            return Err(format!("{at}.measureCount: not above 0"));
        }
        Ok((self.library().patterns[p].id.clone(), start, length))
    }

    pub(super) fn create_song(&mut self, args: &Value) -> Result<Value, String> {
        let name = text(args, "name")?.trim();
        let settings = song_settings(args)?;
        let clips = match args.get("clips") {
            None | Some(Value::Null) => Vec::new(),
            Some(_) => {
                let items = list(args, "clips")?.iter().enumerate();
                items.map(|(i, item)| self.clip(item, &format!("clips[{i}]"))).collect::<Result<_, _>>()?
            }
        };
        let s = self.editor.try_batch(&format!("Add song \"{name}\""), |editor| {
            let s = editor.add_song(name).map_err(|e| format!("name: {e}"))?;
            for (id, start, length) in &clips {
                editor.add_pattern_at_measure(id, *start, *length, Some(s))?;
            }
            editor.set_song_settings(Some(s), settings)?;
            Ok::<_, String>(s)
        })?;
        Ok(self.song_json_with_bpm(s, settings.bpm))
    }

    /// The id of the pattern named `name`, if one is given.
    fn optional_pattern_id(&self, name: Option<&str>) -> Result<Option<String>, String> {
        let p = name.map(|name| self.pattern(name)).transpose()?;
        Ok(p.map(|p| self.library().patterns[p].id.clone()))
    }

    /// [`song_json`], with a note when the tempo used is not `asked`.
    pub(super) fn song_json_with_bpm(&self, s: usize, asked: Option<f64>) -> Value {
        let mut answer = song_json(self.library(), s);
        let used = self.library().songs[s].bpm;
        if let (Some(asked), Some(object)) = (asked.filter(|&b| b != used), answer.as_object_mut()) {
            object.insert("note", Value::from(format!("bpm {asked} asked, {used} used ({MIN_BPM} to {MAX_BPM})")));
        }
        answer
    }

    pub(super) fn add_clip(&mut self, args: &Value) -> Result<Value, String> {
        let s = find_song(self.editor, args)?;
        let (id, start, length) = self.clip(args, "arguments")?;
        let clip = self.editor.add_pattern_at_measure(&id, start, length, Some(s))?;
        Ok(object([("clip", clip_json(self.library(), &clip)), ("song", song_json(self.library(), s))]))
    }

    pub(super) fn remove_clips(&mut self, args: &Value) -> Result<Value, String> {
        let s = find_song(self.editor, args)?;
        let start = optional_whole(args, "startMeasure")?;
        let pattern = optional_text(args, "patternName")?.filter(|n| !n.trim().is_empty());
        if start.is_none() && pattern.is_none() {
            return Err("give startMeasure, patternName, or both".into());
        }
        let id = self.optional_pattern_id(pattern)?;
        let removed = self.editor.try_batch("Delete clips", |editor| {
            let at = editor.library().songs[s].clips.iter().filter(|c| Some(c.start_measure) == start).count();
            let mut removed = 0;
            if let Some(start) = start.filter(|_| at > 0) {
                removed += editor.remove_pattern_at_measure(start, Some(s))?.len();
            }
            if let Some(id) = &id {
                removed += editor.remove_pattern_clips(id, Some(s))?.len();
            }
            Ok::<_, String>(removed)
        })?;
        if removed == 0 {
            return Err("no matching clip to remove".into());
        }
        Ok(object([("removed", count(removed)), ("song", song_json(self.library(), s))]))
    }

    pub(super) fn update_song(&mut self, args: &Value) -> Result<Value, String> {
        let s = find_song(self.editor, args)?;
        let settings = song_settings(args)?;
        if settings.is_empty() {
            return Err("Give description, bpm, loopMeasures, or several".into());
        }
        self.editor.set_song_settings(Some(s), settings)?;
        Ok(self.song_json_with_bpm(s, settings.bpm))
    }

    pub(super) fn rename_song(&mut self, args: &Value) -> Result<Value, String> {
        let s = find_song(self.editor, args)?;
        self.editor.rename_song(Some(s), text(args, "newName")?).map_err(|e| format!("newName: {e}"))?;
        Ok(song_json(self.library(), s))
    }

    pub(super) fn move_clip(&mut self, args: &Value) -> Result<Value, String> {
        let s = find_song(self.editor, args)?;
        let start = whole(args, "startMeasure")?;
        let to = whole(args, "toMeasure")?;
        let pattern = optional_text(args, "patternName")?.filter(|n| !n.trim().is_empty());
        let id = self.optional_pattern_id(pattern)?;
        let clips = &self.library().songs[s].clips;
        let found: Vec<usize> = clips
            .iter()
            .enumerate()
            .filter(|(_, clip)| clip.start_measure == start && id.as_ref().is_none_or(|id| clip.pattern_id == *id))
            .map(|(i, _)| i)
            .collect();
        let index = match found.as_slice() {
            [] => return Err(no_clip_at(start)),
            [index] => *index,
            _ => return Err(format!("several clips start at measure {start}: give patternName")),
        };
        self.editor.move_song_clips(Some(s), &[(index, to)])?;
        Ok(song_json(self.library(), s))
    }

    pub(super) fn repeat_clip(&mut self, args: &Value) -> Result<Value, String> {
        let s = find_song(self.editor, args)?;
        let start = whole(args, "startMeasure")?;
        let first = self.library().songs[s].clips.iter().position(|clip| clip.start_measure == start);
        let clip = self.editor.repeat_song_clip(first.ok_or_else(|| no_clip_at(start))?, Some(s))?;
        Ok(object([("clip", clip_json(self.library(), &clip)), ("song", song_json(self.library(), s))]))
    }
}

/// Why no clip was found at `start`, the measure as the caller counts it: from 0.
fn no_clip_at(start: u32) -> String {
    format!("no clip at measure {start}")
}
