//! The MCP tools (`mcp_catalog.rs`) run on the session, on the library the window
//! shows. The tools that only
//! edit the library are `ordrumbox_logic::tools`; the ones here play, read
//! and write files, change the kits, the synth presets or the master, or
//! change what the window shows. A tool that edits is one undo step and is
//! saved like any edit; its arguments are checked before anything changes.

use super::session_files::NOTHING_TO_EXPORT;
use super::session_user_data::NO_EXPORTS_DIR;
use ordrumbox_core::SoundChoice;
use ordrumbox_core::automation::switch_value;
use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::names::same_name;
use ordrumbox_engine::synth_model as model;
use ordrumbox_engine::synth_preset::tags::Facet;
use ordrumbox_logic::tools::{
    Tools, count, find_pattern, find_song, list, object, optional_bool, optional_text, optional_whole, path,
    pattern_summary, strings, text, within,
};

use super::Session;
use crate::file_request::Export;
use crate::play_mode::PlayMode;
use crate::{master, output};
use ordrumbox_engine::{Mode, analysis};
use ordrumbox_system::kits::KitSet;
use ordrumbox_system::{mcp_link, store};
use std::path::{Path, PathBuf};

/// A group of tools: its answer to tool `name`, or `None` when it has no such tool.
type ToolGroup = fn(&mut Session, &str, &Value) -> Result<Option<Value>, String>;

impl Session {
    /// Start the MCP link: its port goes to `mcp.json`. A failure is a
    /// status line; the app works without it.
    pub fn start_mcp(&mut self, waker: ordrumbox_system::Waker) {
        let Some(endpoint) = store::mcp_endpoint_path() else {
            self.status.push("MCP not available: no user data folder".into());
            return;
        };
        self.start_mcp_at(&endpoint, waker);
    }

    /// Start the MCP link, its port written to `endpoint` (the file
    /// `ordrumbox --mcp` reads). A failure is a status line.
    pub fn start_mcp_at(&mut self, endpoint: &Path, waker: ordrumbox_system::Waker) {
        match mcp_link::Server::start(endpoint, waker) {
            Ok(server) => self.mcp = Some(server),
            Err(e) => self.status.push(format!("MCP not available: {e}")),
        }
    }

    /// Run the MCP calls waiting, and show a connection that failed or a
    /// link that stopped; whether there was any.
    pub fn poll_mcp(&mut self) -> bool {
        let mut called = false;
        while let Some(incoming) = self.mcp.as_ref().and_then(mcp_link::Server::poll) {
            match incoming {
                mcp_link::Incoming::Call(request) => {
                    let outcome = self.mcp_call(&request.name, &request.arguments);
                    request.answer(outcome);
                }
                mcp_link::Incoming::Failed(message) => self.say(message),
                mcp_link::Incoming::Stopped => {
                    self.mcp = None;
                    self.say("MCP: the link stopped; start orDrumbox again to use it");
                }
            }
            called = true;
        }
        called
    }

    /// Run tool `name` on `args` (an object); what it answers.
    pub(super) fn mcp_call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        // What waits for the user holds indexes that an edit would shift.
        if self.notice_confirm_open() {
            return Err("A confirmation is open in the app: the user must answer it first".into());
        }
        self.change_from_outside(|s| s.run_tool(name, args))
    }

    /// Run tool `name` on `args`, and settle the window on what it changed.
    fn run_tool(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        // These run their own bookkeeping: nothing to settle afterwards.
        let history_step = match name {
            "undo" => Some(Self::undo as fn(&mut Self)),
            "redo" => Some(Self::redo as fn(&mut Self)),
            _ => None,
        };
        if let Some(step) = history_step {
            step(self);
            return Ok(object([("message", Value::from(self.message.as_str()))]));
        }
        let (revision, places, shown) = (self.editor.revision(), self.selected_places(), self.shown_place());
        let outcome = self.mcp_dispatch(name, args);
        if self.editor.revision() != revision || self.selected_places() != places {
            self.drop_targets();
        }
        if self.editor.revision() != revision {
            self.edited();
            if self.shown_place() != shown {
                self.selection.drop_zones();
            }
            self.clamp_selection();
        }
        outcome
    }

    /// The pattern shown, the selected song and the kit used, by index.
    fn selected_places(&self) -> (usize, usize, usize) {
        (self.pattern_index, self.editor.selected_song(), self.kit_index)
    }

    /// The groups of tools of `session_mcp_tools.rs`, in the order they are asked.
    const TOOL_GROUPS: [ToolGroup; 6] = [
        Session::mcp_song_tool,
        Session::mcp_export_tool,
        Session::mcp_files_tool,
        Session::mcp_synth_tool,
        Session::mcp_kit_tool,
        Session::mcp_sound_tool,
    ];

    /// Run tool `name`: the group that has it, else a library tool.
    pub(super) fn mcp_dispatch(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        for group in Self::TOOL_GROUPS {
            if let Some(answer) = group(self, name, args)? {
                return Ok(answer);
            }
        }
        self.mcp_library_tool(name, args)
    }

    /// Run library tool `name` (`ordrumbox_logic::tools`) on the editor and
    /// what the generators read.
    pub(super) fn mcp_library_tool(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        let synth_presets = self.synths.presets().keys();
        let mut tools = Tools {
            editor: &mut self.editor,
            scales: &self.generators.scales,
            styles: &self.generators.styles,
            learned_styles: &mut self.generators.learned_styles,
            rng: &mut self.generators.rng,
            synth_presets: &synth_presets,
        };
        tools.call(name, args).unwrap_or_else(|| Err(format!("Unknown tool: {name}")))
    }

    pub(super) fn mcp_pattern(&self, reference: &str) -> Result<usize, String> {
        find_pattern(self.editor.library(), reference)
    }

    pub(super) fn mcp_remove_pattern(&mut self, args: &Value) -> Result<Value, String> {
        let p = self.mcp_pattern(text(args, "patternName")?)?;
        let (name, clips) = self.remove_pattern_with_clips(p)?;
        Ok(object([("removed", Value::from(name)), ("clipsRemoved", count(clips))]))
    }

    pub(super) fn mcp_select_pattern(&mut self, args: &Value) -> Result<Value, String> {
        let count = self.editor.library().patterns.len();
        let target = match (optional_text(args, "patternName")?, optional_whole(args, "index")?) {
            (Some(name), _) if !name.trim().is_empty() => Some(self.mcp_pattern(name)?),
            (_, Some(index))
                if let Ok(at) = usize::try_from(index)
                    && at < count =>
            {
                Some(at)
            }
            (_, Some(index)) => return Err(format!("index: {index}, the library has {count} patterns")),
            _ => None,
        };
        if let Some(p) = target {
            self.show_pattern(p);
        }
        let pattern = self.pattern().ok_or("No pattern in the library")?;
        let mut summary = pattern_summary(self.pattern_index, pattern);
        let heard = self.playback.playing_pattern().filter(|&p| p != self.pattern_index);
        if let Some(heard) = heard.and_then(|p| self.editor.library().patterns.get(p))
            && let Some(summary) = summary.as_object_mut()
        {
            summary.insert("after", Value::from(heard.display_name()));
        }
        Ok(summary)
    }

    /// Where a tool writes `export` of the pattern, song or kit `index`: the
    /// exports folder, under the name the window would give. What is there
    /// already is replaced only when `args` say `overwrite`, as the window asks.
    pub(super) fn mcp_export_path(&self, export: Export, index: usize, args: &Value) -> Result<PathBuf, String> {
        let dir = self.saving.exports_dir.as_ref().ok_or(NO_EXPORTS_DIR)?;
        let path = dir.join(self.export_file_name_of(export, index).ok_or(NOTHING_TO_EXPORT)?);
        if path.exists() && !optional_bool(args, "overwrite")?.unwrap_or(false) {
            return Err(format!(
                "{} already exists: pass overwrite once the user agrees to replace it",
                path.display()
            ));
        }
        Ok(path)
    }

    pub(super) fn mcp_import_midi(&mut self, args: &Value) -> Result<Value, String> {
        let file = file_path(args)?;
        let before = self.editor.library().patterns.len();
        let message = self.import_midi_file(file)?;
        let patterns = self.editor.library().patterns.iter().enumerate().skip(before);
        Ok(object([
            ("message", Value::from(message)),
            ("patterns", Value::Array(patterns.map(|(i, p)| pattern_summary(i, p)).collect())),
        ]))
    }

    /// Master settings by key, each inside its knob's range.
    pub(super) fn mcp_set_master(&mut self, args: &Value) -> Result<Value, String> {
        let settings = args.get("settings").and_then(Value::as_object).ok_or("settings: not an object")?;
        let mut changed = self.output_panel.master();
        for (key, value) in settings.iter() {
            let at = format!("settings.{key}");
            if master::SWITCHES.contains(&key) {
                let is_on = value.as_bool().ok_or_else(|| format!("{at}: not true or false ({value})"))?;
                changed = master::SECTION.set(changed, key, switch_value(is_on));
                continue;
            }
            let param = output::find(key).ok_or_else(|| format!("{at}: not a master setting"))?;
            let number = value.as_f64().ok_or_else(|| format!("{at}: not a number ({value})"))?;
            within(&at, number, (param.spec.min, param.spec.max))?;
            changed = master::SECTION.set(changed, key, number);
        }
        self.set_master(changed, "Set master".to_owned(), "master");
        self.message = "master settings changed".into();
        Ok(master::SECTION.to_json(&self.output_panel.master()))
    }

    /// A synth preset's key, by key (else in any case).
    pub(super) fn mcp_synth(&self, name: &str) -> Result<String, String> {
        let keys = self.synths.presets().keys();
        let found = keys.iter().find(|k| **k == name.trim()).or_else(|| keys.iter().find(|k| same_name(k, name)));
        found
            .map(|k| (*k).to_owned())
            .ok_or_else(|| format!("No synth preset \"{}\" (listSynthPresets gives them)", name.trim()))
    }

    pub(super) fn mcp_create_synth(&mut self, args: &Value) -> Result<Value, String> {
        let key = text(args, "preset")?.trim();
        if key.is_empty() {
            return Err("preset is empty".into());
        }
        if self.mcp_synth(key).is_ok() {
            return Err(format!("There is a synth preset \"{key}\" already"));
        }
        let draft = match optional_text(args, "from")?.filter(|f| !f.trim().is_empty()) {
            Some(from) => {
                let from = self.mcp_synth(from)?;
                let preset = self.synths.presets().get(&from).and_then(Value::as_object).cloned();
                preset.ok_or_else(|| format!("Synth preset \"{from}\" is not an object: nothing to copy"))?
            }
            None => model::defaults(),
        };
        let settings = synth_settings(args, Settings::Optional)?;
        Ok(self.mcp_write_synth(key, draft, &settings))
    }

    /// Preset `key` as `draft` with `settings` set as the synth editor sets
    /// them, to the player and to the disk; what it is now.
    pub(super) fn mcp_write_synth(&mut self, key: &str, mut draft: Object, settings: &[(String, Value)]) -> Value {
        model::hydrate(&mut draft);
        model::apply_settings(&mut draft, settings);
        self.put_synths(&[(key, Some(Value::Object(draft.clone())))], format!("Set synth preset \"{key}\""), None);
        if self.synth_editor.edits(key) {
            self.load_synth(key);
        }
        self.message = format!("synth preset \"{key}\" set");
        object([("preset", Value::from(key)), ("settings", Value::Object(draft))])
    }

    pub(super) fn mcp_remove_synth(&mut self, args: &Value) -> Result<Value, String> {
        let key = self.mcp_synth(text(args, "preset")?)?;
        if self.synths.presets().len() <= 1 {
            return Err("The last synth preset stays".into());
        }
        let library = self.editor.library();
        let using = library.patterns.iter().flat_map(|p| {
            let playing = p.tracks.iter().filter(|t| t.use_synth && t.synth_preset.as_deref() == Some(key.as_str()));
            playing.map(move |t| format!("{}/{}", p.display_name(), t.name))
        });
        let using: Vec<String> = using.collect();
        if self.synth_editor.edits(&key) {
            // The editor shows the next preset, as its Delete button does.
            self.remove_synth(&key);
        } else {
            self.put_synths(&[(&key, None)], format!("Delete synth preset \"{key}\""), None);
        }
        Ok(object([("removed", Value::from(key)), ("tracksUsing", strings(&using))]))
    }

    pub(super) fn mcp_kits(&self) -> Value {
        let kits = self.kits.kits().iter().map(|kit| {
            let samples = kit.samples.iter().map(|s| {
                object([
                    ("key", s.key.as_deref().map_or(Value::Null, Value::from)),
                    ("name", Value::from(s.display_name.as_str())),
                    ("path", Value::from(s.path.as_str())),
                ])
            });
            object([("name", Value::from(kit.name.as_str())), ("samples", Value::Array(samples.collect()))])
        });
        let current = self.kit().map_or(Value::Null, |k| Value::from(k.name.as_str()));
        object([("kit", current), ("kits", Value::Array(kits.collect()))])
    }

    pub(super) fn mcp_remove_song(&mut self, args: &Value) -> Result<Value, String> {
        let s = find_song(&self.editor, args)?;
        self.playback.remove_song(s);
        let name = self.editor.library().songs[s].name.clone();
        self.editor.remove_song(Some(s));
        self.song_panel.scroll_to_start();
        Ok(object([("removed", Value::from(name)), ("songs", count(self.editor.library().songs.len()))]))
    }

    pub(super) fn mcp_play(&mut self, args: &Value) -> Result<Value, String> {
        let song = optional_bool(args, "song")?.unwrap_or(false);
        if self.playback.controller().is_none() {
            return Err(NO_AUDIO.into());
        }
        if song && self.editor.library().songs.is_empty() {
            return Err("No song to play: createSong".into());
        }
        self.playback.stop();
        if song {
            self.transport.song_cursor = 0;
            self.set_play_mode(PlayMode::Song);
            self.toggle(Mode::Song(self.editor.selected_song()), 0);
        } else {
            self.set_play_mode(PlayMode::Pattern);
            self.toggle(Mode::Pattern(self.pattern_index), 0);
        }
        let library = self.editor.library();
        let playing = match song {
            true => library.songs.get(self.editor.selected_song()).map(|s| s.name.clone()),
            false => self.pattern().map(|p| p.display_name().to_owned()),
        };
        self.message = format!("playing {}", playing.as_deref().unwrap_or_default());
        Ok(object([("playing", playing.map_or(Value::Null, Value::from))]))
    }

    pub(super) fn mcp_assign_sounds(&mut self, args: &Value) -> Result<Value, String> {
        let p = self.mcp_pattern(text(args, "patternName")?)?;
        // What the window says in its message is refused here.
        match text(args, "sounds")? {
            "kit" => self.auto_assign_all_tracks(&[p]),
            "synth" if self.synths.presets().is_empty() => return Err("No synth preset (createSynthPreset)".into()),
            "synth" => self.convert_to_synth_presets(&[p]),
            "random" if self.kits.kits().iter().all(|k| k.samples.is_empty()) => {
                return Err("No sample in the kits".into());
            }
            "random" => self.assign_random_samples(&[p]),
            other => return Err(format!("sounds: \"{other}\" is not kit, synth or random")),
        }
        let message = self.message.clone();
        let tracks = self.editor.library().patterns[p].tracks.iter().map(|track| {
            let sound = match SoundChoice::of(track) {
                SoundChoice::Synth(key) => key.map_or(Value::Null, |k| Value::from(format!("synth:{k}"))),
                SoundChoice::AutoSample => Value::from("kit"),
                SoundChoice::Sample(path) => path.map_or(Value::Null, |p| Value::from(p.as_str())),
            };
            object([("trackName", Value::from(track.name.as_str())), ("sound", sound)])
        });
        Ok(object([("message", Value::from(message)), ("tracks", Value::Array(tracks.collect()))]))
    }

    pub(super) fn mcp_playback_state(&self) -> Value {
        let library = self.editor.library();
        let Some(controller) = self.playback.controller().filter(|c| c.is_playing()) else {
            return object([("playing", Value::Bool(false))]);
        };
        match controller.mode() {
            Mode::Pattern(chosen) => {
                // The one heard: another chosen since waits for the loop to end.
                let playing = controller.pattern_playing().map(|playing| (playing.pattern_index(), playing.position()));
                let (p, position) = (playing.map_or(chosen, |(p, _)| p), playing.map(|(_, at)| at));
                let pattern = library.patterns.get(p);
                let next = library.patterns.get(chosen).filter(|_| chosen != p);
                let beat = position
                    .zip(pattern)
                    .map(|(at, pattern)| (at.frame * pattern.beat_count() as u64 / at.frames.max(1)) as f64);
                let state = [
                    ("playing", Value::Bool(true)),
                    ("patternName", pattern.map_or(Value::Null, |p| Value::from(p.display_name()))),
                    ("loop", position.map_or(Value::Null, |at| Value::from(at.pass as f64))),
                    ("beat", beat.map_or(Value::Null, Value::from)),
                ];
                object(state.into_iter().chain(next.map(|p| ("next", Value::from(p.display_name())))))
            }
            Mode::Song(s) => {
                let measure =
                    if s == self.editor.selected_song() { Some(self.song_cursor_measure().floor()) } else { None };
                object([
                    ("playing", Value::Bool(true)),
                    ("song", library.songs.get(s).map_or(Value::Null, |song| Value::from(song.name.as_str()))),
                    ("measure", measure.map_or(Value::Null, Value::from)),
                ])
            }
        }
    }

    pub(super) fn mcp_set_project_info(&mut self, args: &Value) -> Result<Value, String> {
        let name = optional_text(args, "name")?.map(str::trim);
        let description = optional_text(args, "description")?.map(str::trim);
        if name.is_some_and(str::is_empty) {
            return Err("name is empty".into());
        }
        if name.is_none() && description.is_none() {
            return Err("Give name, description, or both".into());
        }
        // An edit is saved by `mcp_call`, which sees the revision move.
        self.editor.batch("Project info", |editor| {
            let named = name.is_some_and(|name| editor.set_library_info("name", name));
            let described = description.is_some_and(|text| editor.set_library_info("description", text));
            named || described
        });
        Ok(object([("name", Value::from(self.project_name())), ("description", Value::from(self.info("description")))]))
    }

    /// The project written to `path`; over a file that may be another
    /// project only when `overwrite` is asked for.
    pub(super) fn mcp_save_project(&mut self, path: &Path, overwrite: bool) -> Result<Value, String> {
        if !overwrite && self.may_replace_project(path) {
            return Err(format!(
                "{} already exists and may be another project: give this one another name (setProjectInfo), or pass overwrite once the user agrees to replace it",
                path.display()
            ));
        }
        self.write_project(path).map_err(|e| store::failed_at(path, e))?;
        self.message = format!("project \"{}\" written to {}", self.project_name(), path.display());
        Ok(exported(path, self.message.clone()))
    }

    /// The projects of the songs folder: name and file.
    pub(super) fn mcp_saved_projects(&self) -> Result<Vec<(String, PathBuf)>, String> {
        let dir = self.saving.projects_dir.as_ref().ok_or("no user data folder: no saved projects")?;
        let files = store::list_projects(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(files.into_iter().map(|f| (f.file_stem().unwrap_or_default().to_string_lossy().into_owned(), f)).collect())
    }

    pub(super) fn mcp_load_project(&mut self, args: &Value) -> Result<Value, String> {
        let path = match (optional_text(args, "name")?, args.get("filePath").filter(|path| !path.is_null())) {
            (Some(name), None) => {
                let projects = self.mcp_saved_projects()?;
                let found = projects.into_iter().find(|(saved, _)| same_name(saved, name)).map(|(_, path)| path);
                found.ok_or_else(|| format!("No saved project \"{}\" (listSavedProjects gives them)", name.trim()))?
            }
            (None, Some(_)) => file_path(args)?.to_path_buf(),
            _ => return Err("Give name or filePath".into()),
        };
        let opened = self.read_project_file(&path)?;
        let library = self.editor.library();
        let mut fields = vec![
            ("name", Value::from(opened.name)),
            ("patterns", count(library.patterns.len())),
            ("songs", count(library.songs.len())),
        ];
        fields.extend(opened.repaired.map(|repaired| ("repaired", Value::from(repaired))));
        fields.extend(self.missing_kit().map(|missing| ("missingKit", Value::from(missing))));
        Ok(object(fields))
    }

    /// Argument `kit` (a kit name, any case), else the kit in use.
    pub(super) fn mcp_kit(&self, args: &Value) -> Result<usize, String> {
        match optional_text(args, "kit")?.filter(|k| !k.trim().is_empty()) {
            Some(wanted) => self
                .kits
                .kits()
                .iter()
                .position(|k| same_name(&k.name, wanted))
                .ok_or_else(|| format!("No kit named \"{}\" (listKitSamples gives them)", wanted.trim())),
            None => Some(self.kit_index).filter(|&k| k < self.kits.kits().len()).ok_or_else(|| "No kit loaded".into()),
        }
    }

    /// Kit `k`, read from a folder or a mapping: the kits saved, its samples
    /// told; `Err` when the kits were not saved.
    pub(super) fn mcp_kit_added(&mut self, k: usize, message: String) -> Result<Value, String> {
        let told = self.kits_changed_told(message)?;
        let kit = &self.kits.kits()[k];
        let samples = kit.samples.iter().map(|s| {
            object([("key", s.key.as_deref().map_or(Value::Null, Value::from)), ("path", Value::from(s.path.as_str()))])
        });
        Ok(object([
            ("kit", Value::from(kit.name.as_str())),
            ("samples", Value::Array(samples.collect())),
            ("message", Value::from(told)),
        ]))
    }
}

/// What a tool that plays answers without a sound device.
pub(super) const NO_AUDIO: &str = "no audio device: orDrumbox plays nothing";

/// Whether a tool's `settings` must be given, with at least one setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Settings {
    /// Absent or empty: no setting.
    Optional,
    Required,
}

/// Argument `settings`: synth preset settings by path, checked against the
/// synth editor's controls.
pub(super) fn synth_settings(args: &Value, settings: Settings) -> Result<Vec<(String, Value)>, String> {
    let is_required = settings == Settings::Required;
    let fields = match args.get("settings") {
        None | Some(Value::Null) if !is_required => return Ok(Vec::new()),
        Some(Value::Object(fields)) if !(is_required && fields.is_empty()) => fields,
        Some(Value::Object(_)) => return Err("settings is empty".into()),
        _ => return Err("settings: not an object".into()),
    };
    let mut checked = Vec::new();
    for (path, value) in fields.iter() {
        let at = format!("settings.{path}");
        let value = if let Some(meta) = model::find_meta(path) {
            let n = value.as_f64().filter(|n| n.is_finite()).ok_or_else(|| format!("{at}: not a number ({value})"))?;
            within(&at, n, (meta.min, meta.max))?;
            if meta.step >= 1.0 && n.fract() != 0.0 {
                return Err(format!("{at}: {n} is not a whole number"));
            }
            Value::from(n)
        } else if let Some(values) = model::choices(path) {
            let allowed = values.iter().map(|v| model::choice_value(path, v));
            if !allowed.clone().any(|v| v == *value) {
                return Err(format!("{at}: {value} is not one of {}", Value::Array(allowed.collect())));
            }
            value.clone()
        } else if ordrumbox_engine::synth_preset::BYPASS_FLAGS.iter().any(|(_, flag)| *flag == path)
            || model::SWITCHES.contains(&path)
        {
            Value::Bool(value.as_bool().ok_or_else(|| format!("{at}: not true or false ({value})"))?)
        } else if let Some(facet) = Facet::ALL.into_iter().find(|facet| facet.key() == path) {
            let tag = value.as_str().ok_or_else(|| format!("{at}: not a text ({value})"))?;
            Value::from(facet.parse(tag).map_err(|e| format!("{at}: {e}"))?.ok_or_else(|| format!("{at}: empty"))?)
        } else {
            return Err(format!("{at}: not a synth setting"));
        };
        checked.push((path.to_owned(), value));
    }
    Ok(checked)
}

/// Argument `filePath`, an ordinary file: a device or a pipe has no end, and
/// reading it would freeze the window. What cannot be looked at is an error.
pub(super) fn file_path(args: &Value) -> Result<&Path, String> {
    let path = path(args, "filePath")?;
    let file = path.metadata().map_err(|e| store::failed_at(path, e))?;
    if file.is_file() { Ok(path) } else { Err(format!("{}: not a file", path.display())) }
}

/// The answer of a tool that wrote a file.
pub(super) fn exported(path: &Path, message: String) -> Value {
    object([("filePath", Value::from(path.display().to_string())), ("message", Value::from(message))])
}

/// analyzeSamples: the measures of each sample of `args`, found in `kits`.
pub(super) fn mcp_analyze(kits: &KitSet, args: &Value) -> Result<Value, String> {
    let mut results = Vec::new();
    for item in list(args, "samples")? {
        let path = item.as_str().ok_or_else(|| format!("samples: {item} is not a string"))?;
        let result = match kits.buffer(path) {
            Some(buffer) => {
                let a = analysis::analyze(buffer);
                object([
                    ("samplePath", Value::from(path)),
                    ("durationSec", Value::from(a.duration_seconds)),
                    ("peakDb", Value::from(a.peak_db)),
                    ("rmsDb", Value::from(a.rms_db)),
                    ("fundamentalHz", a.fundamental_hz.map_or(Value::Null, Value::from)),
                    ("pitchConfidence", Value::from(a.pitch_confidence)),
                    ("note", a.note.map_or(Value::Null, |n| Value::from(n.to_string()))),
                ])
            }
            None => object([
                ("samplePath", Value::from(path)),
                ("error", Value::from("no sample of the kits has this path (listKitSamples gives them)")),
            ]),
        };
        results.push(result);
    }
    Ok(object([("results", Value::Array(results))]))
}

#[cfg(test)]
#[path = "session_mcp/tests.rs"]
mod tests;
