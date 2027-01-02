//! The MCP tools that run on the session, in groups: `mcp_call`
//! (`session_mcp.rs`) asks each group in turn, and a library tool of
//! `ordrumbox_logic::tools` answers what no group takes.

use ordrumbox_core::json::Value;
use ordrumbox_core::names::same_name;
use ordrumbox_engine::synth_model as model;
use ordrumbox_engine::synth_preset::tags::Facet;
use ordrumbox_logic::tools::{
    count, find_song, find_track, object, optional_bool, optional_whole, path, song_json, text, within,
};

use super::Session;
use super::session_files::WavSource;
use super::session_mcp::{NO_AUDIO, Settings, exported, file_path, mcp_analyze, synth_settings};
use crate::file_request::Export;
use crate::{master, returns};
use ordrumbox_core::steps::MAX_LOOP_COUNT;
use ordrumbox_dsp::ReturnSettings;
use ordrumbox_engine::Mode;

impl Session {
    /// The patterns and songs written to files. `Ok(None)` when `name` is not one of them.
    pub(super) fn mcp_export_tool(&mut self, name: &str, args: &Value) -> Result<Option<Value>, String> {
        match name {
            "savePatternToJson" => {
                let p = self.mcp_pattern(text(args, "patternName")?)?;
                let path = self.mcp_export_path(Export::PatternJson, p, args)?;
                self.write_pattern_json(p, &path)?;
                Ok(object([("filePath", Value::from(path.display().to_string()))]))
            }
            "exportPatternWav" => {
                let p = self.mcp_pattern(text(args, "patternName")?)?;
                let loop_count = loop_count(args)?;
                let path = self.mcp_export_path(Export::PatternWav, p, args)?;
                Ok(exported(&path, self.write_wav(WavSource::Pattern { index: p, loop_count }, &path)?))
            }
            "exportPatternStems" => {
                let p = self.mcp_pattern(text(args, "patternName")?)?;
                let path = self.mcp_export_path(Export::PatternStems, p, args)?;
                Ok(exported(&path, self.write_stems(Mode::Pattern(p), &path)?))
            }
            "exportPatternMidi" => {
                let p = self.mcp_pattern(text(args, "patternName")?)?;
                let loop_count = loop_count(args)?;
                let path = self.mcp_export_path(Export::PatternMidi, p, args)?;
                Ok(exported(&path, self.write_midi(p, loop_count, &path)?))
            }
            "exportSongWav" => {
                let s = find_song(&self.editor, args)?;
                let path = self.mcp_export_path(Export::SongWav, s, args)?;
                Ok(exported(&path, self.write_wav(WavSource::Song(s), &path)?))
            }
            "exportSongMidi" => {
                let s = find_song(&self.editor, args)?;
                let path = self.mcp_export_path(Export::SongMidi, s, args)?;
                Ok(exported(&path, self.write_song_midi(s, &path)?))
            }
            "exportSongStems" => {
                let s = find_song(&self.editor, args)?;
                let path = self.mcp_export_path(Export::SongStems, s, args)?;
                Ok(exported(&path, self.write_stems(Mode::Song(s), &path)?))
            }
            "exportSong" => {
                let s = find_song(&self.editor, args)?;
                let path = self.mcp_export_path(Export::Song, s, args)?;
                self.message = self.write_song(s, &path)?;
                Ok(exported(&path, self.message.clone()))
            }
            _ => return Ok(None),
        }
        .map(Some)
    }

    /// Files read and projects saved. `Ok(None)` when `name` is not one of them.
    pub(super) fn mcp_files_tool(&mut self, name: &str, args: &Value) -> Result<Option<Value>, String> {
        match name {
            "importMidi" => self.mcp_import_midi(args),
            "saveProject" => {
                let dir = self.saving.projects_dir.as_ref().ok_or("no user data folder to save to")?;
                let path = dir.join(self.project_file_name());
                self.mcp_save_project(&path, optional_bool(args, "overwrite")?.unwrap_or(false))
            }
            "importSong" => {
                let path = file_path(args)?;
                self.message = self.import_song(path)?;
                Ok(object([("message", Value::from(self.message.clone()))]))
            }
            "listSavedProjects" => {
                let names = self.mcp_saved_projects()?.into_iter().map(|(name, _)| Value::from(name)).collect();
                Ok(object([("projects", Value::Array(names))]))
            }
            "openProject" => self.mcp_load_project(args),
            _ => return Ok(None),
        }
        .map(Some)
    }

    /// Which pattern or song is shown, and the songs. `Ok(None)` when `name` is not one of them.
    pub(super) fn mcp_song_tool(&mut self, name: &str, args: &Value) -> Result<Option<Value>, String> {
        match name {
            "listPatterns" => self.mcp_library_tool(name, args).map(|mut answer| {
                if let Some(object) = answer.as_object_mut() {
                    object.insert("shown", count(self.pattern_index));
                }
                answer
            }),
            "createSong" => {
                let answer = self.mcp_library_tool(name, args)?;
                self.song_panel.scroll_to_start();
                Ok(answer)
            }
            "selectPattern" => self.mcp_select_pattern(args),
            "removePattern" => self.mcp_remove_pattern(args),
            "removeSong" => self.mcp_remove_song(args),
            "selectSong" => {
                if args.get("song").is_none_or(|a| *a == Value::Null) {
                    return Err("song is required".into());
                }
                let s = find_song(&self.editor, args)?;
                self.select_song(s);
                Ok(song_json(self.editor.library(), s))
            }
            "setProjectInfo" => self.mcp_set_project_info(args),
            _ => return Ok(None),
        }
        .map(Some)
    }

    /// The synth presets. `Ok(None)` when `name` is not one of them.
    pub(super) fn mcp_synth_tool(&mut self, name: &str, args: &Value) -> Result<Option<Value>, String> {
        match name {
            "getSynthPreset" => {
                let key = self.mcp_synth(text(args, "preset")?)?;
                let mut draft = self.synths.presets().get(&key).and_then(Value::as_object).cloned().unwrap_or_default();
                model::hydrate(&mut draft);
                Ok(object([("preset", Value::from(key)), ("settings", Value::Object(draft))]))
            }
            "createSynthPreset" => self.mcp_create_synth(args),
            "updateSynthPreset" => {
                let key = self.mcp_synth(text(args, "preset")?)?;
                let settings = synth_settings(args, Settings::Required)?;
                let draft = self.synths.presets().get(&key).and_then(Value::as_object).cloned().unwrap_or_default();
                Ok(self.mcp_write_synth(&key, draft, &settings))
            }
            "removeSynthPreset" => self.mcp_remove_synth(args),
            "listSynthPresets" => {
                let presets = self.synths.presets();
                let listed = presets
                    .keys()
                    .into_iter()
                    .map(|key| {
                        let preset = presets.get(key);
                        let tag = |facet: Facet| Value::from(preset.and_then(|p| facet.of(p)).unwrap_or_default());
                        object([
                            ("preset", Value::from(key)),
                            ("instrument", tag(Facet::Instrument)),
                            ("style", tag(Facet::Style)),
                        ])
                    })
                    .collect::<Vec<_>>();
                Ok(object([("count", count(listed.len())), ("presets", Value::Array(listed))]))
            }
            _ => return Ok(None),
        }
        .map(Some)
    }

    /// The kits and their samples. `Ok(None)` when `name` is not one of them.
    pub(super) fn mcp_kit_tool(&mut self, name: &str, args: &Value) -> Result<Option<Value>, String> {
        match name {
            "listKitSamples" => Ok(self.mcp_kits()),
            "selectKit" => {
                let wanted = text(args, "kit")?;
                let found = self.kits.kits().iter().position(|k| same_name(&k.name, wanted));
                let index = found.ok_or_else(|| format!("No kit named \"{wanted}\" (listKitSamples gives them)"))?;
                self.use_kit(index);
                Ok(object([("kit", Value::from(self.kits.kits()[index].name.as_str()))]))
            }
            "analyzeSamples" => mcp_analyze(&self.kits, args),
            "normalizeKit" => self.mcp_normalize_kit(args),
            "addSampleToKit" => {
                let k = self.mcp_kit(args)?;
                let (sample, message) = self.kits.add_sample(k, file_path(args)?)?;
                let told = self.kits_changed_told(message)?;
                let added = &self.kits.kits()[k].samples[sample];
                Ok(object([
                    ("kit", Value::from(self.kits.kits()[k].name.as_str())),
                    ("key", added.key.as_deref().map_or(Value::Null, Value::from)),
                    ("path", Value::from(added.path.as_str())),
                    ("message", Value::from(told)),
                ]))
            }
            "replaceKitSample" => {
                let k = self.mcp_kit(args)?;
                let sample_path = text(args, "samplePath")?.trim();
                let sample = self.kits.kits()[k].samples.iter().position(|s| s.path == sample_path);
                let sample = sample
                    .ok_or_else(|| format!("No sample \"{sample_path}\" in that kit (listKitSamples gives them)"))?;
                let message = self.kits.replace_sample(k, sample, file_path(args)?)?;
                let told = self.kits_changed_told(message)?;
                Ok(object([("message", Value::from(told))]))
            }
            "importKitFolder" => {
                let (k, message) = self.kits.import_folder(path(args, "folderPath")?)?;
                self.mcp_kit_added(k, message)
            }
            "loadKitMapping" => {
                let (k, message) = self.kits.load_mapping(file_path(args)?)?;
                self.mcp_kit_added(k, message)
            }
            "exportKitMapping" => {
                let k = self.mcp_kit(args)?;
                let path = self.mcp_export_path(Export::KitMapping, k, args)?;
                Ok(exported(&path, self.kits.export_mapping(k, &path)?))
            }
            _ => return Ok(None),
        }
        .map(Some)
    }

    /// Every sample of a kit at the kits' level; what was done before a failure is told with it.
    fn mcp_normalize_kit(&mut self, args: &Value) -> Result<Value, String> {
        let k = self.mcp_kit(args)?;
        let done = self.kits.normalize(k)?;
        let told = self.kits_changed_told(done.message())?;
        if done.failure.is_some() {
            return Err(told);
        }
        Ok(object([
            ("kit", Value::from(self.kits.kits()[k].name.as_str())),
            ("normalized", count(done.count)),
            ("message", Value::from(told)),
        ]))
    }

    /// Playback, the master, the returns and the sounds of the tracks. `Ok(None)` when `name` is not one of them.
    pub(super) fn mcp_sound_tool(&mut self, name: &str, args: &Value) -> Result<Option<Value>, String> {
        match name {
            "getMaster" => Ok(master::SECTION.to_json(&self.output_panel.master())),
            "setMaster" => self.mcp_set_master(args),
            "getReturns" => Ok(returns::SECTION.to_json(&self.output_panel.returns())),
            "setReturns" => self.mcp_set_returns(args),
            "play" => self.mcp_play(args),
            "stop" => {
                self.playback.stop();
                self.message = "stopped".into();
                Ok(object([("playing", Value::Bool(false))]))
            }
            "assignSounds" => self.mcp_assign_sounds(args),
            "auditionTrack" => {
                let (p, t) = find_track(self.editor.library(), args)?;
                let controller = self.playback.controller_mut().ok_or(NO_AUDIO)?;
                controller.preview(self.editor.library(), p, t, None);
                Ok(object([("trackName", Value::from(self.editor.library().patterns[p].tracks[t].name.as_str()))]))
            }
            "getPlaybackState" => Ok(self.mcp_playback_state()),
            _ => return Ok(None),
        }
        .map(Some)
    }

    /// The returns' settings given in `args.settings`, each within its range.
    fn mcp_set_returns(&mut self, args: &Value) -> Result<Value, String> {
        let settings = args.get("settings").and_then(Value::as_object).ok_or("settings: not an object")?;
        let section = &returns::SECTION;
        let mut changed = self.output_panel.returns();
        for (key, value) in settings.iter() {
            let at = format!("settings.{key}");
            let key =
                returns::KEYS.iter().find(|k| **k == key).ok_or_else(|| format!("{at}: not a returns setting"))?;
            let number = value.as_f64().ok_or_else(|| format!("{at}: not a number ({value})"))?;
            let range = (section.get(&ReturnSettings::MIN, key), section.get(&ReturnSettings::MAX, key));
            within(&at, number, range)?;
            changed = section.set(changed, key, number);
        }
        self.set_returns(changed, "Set returns".to_owned(), "returns");
        self.message = "returns settings changed".into();
        Ok(section.to_json(&self.output_panel.returns()))
    }
}

/// Argument `loopCount` of the pattern exports: from 1 to [`MAX_LOOP_COUNT`], 1 when not given.
fn loop_count(args: &Value) -> Result<u32, String> {
    let loop_count = optional_whole(args, "loopCount")?.unwrap_or(1);
    within("loopCount", f64::from(loop_count), (1.0, f64::from(MAX_LOOP_COUNT)))?;
    Ok(loop_count)
}
