//! The files written or read on request: the WAV, MIDI and pattern JSON
//! exports, the MIDI import, the file picker that names them, and the files
//! dropped on the window.

use super::session_confirm::Pending;
use super::session_output::EXPORT_SEED;
use super::session_overlay::Overlay;
use super::session_user_data;
use super::{NO_PATTERN, Session};
use crate::file_request::{Export, FileRequest, FileTarget, Purpose};
use crate::picker::{Outcome, Picker};
use crate::view::NoticeButton;
use ordrumbox_core::{Library, LoopVariation, Pattern, Rng};
use ordrumbox_engine::{Mode, offline, wav};
use ordrumbox_logic::generate::{self, AutoGenerator};
use ordrumbox_logic::{compose, midi};
use ordrumbox_system::store;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Why an export finds nothing to write.
pub(super) const NOTHING_TO_EXPORT: &str = "nothing to export";

/// Why a song's export is refused.
pub(super) const NO_SONG: &str = "no song in the library";

/// Why a WAV export is refused.
pub(super) const NOTHING_TO_RENDER: &str = "nothing to render with (no samples loaded)";

/// `next_lines` (see `Session::with_auto_loops`) as the hook of an offline
/// render, on the pattern it plays, with the moves Perform mode plays in
/// each loop (as playback draws them: the export plays what was heard).
pub(super) fn on_pattern(
    next_lines: &mut dyn FnMut(&mut Pattern, u64),
) -> impl FnMut(&mut Library, usize, u64) -> LoopVariation + '_ {
    let structure = generate::Structure::default();
    move |library, p, number| {
        let Some(pattern) = library.patterns.get_mut(p) else { return LoopVariation::new() };
        next_lines(pattern, number);
        generate::plan_loop(pattern, number, &structure.element(number))
    }
}

/// Why the export of a song without a clip that plays is refused.
fn no_playable_clip() -> String {
    format!("{NOTHING_TO_EXPORT} (no playable clip)")
}

/// Why there is no synth preset to edit, play or export.
pub(super) const NO_SYNTHS: &str = "no synth presets loaded";

/// Refuse a render of `bytes` that would take more memory than
/// [`offline::MAX_RENDER_BYTES`]: a song read from a file may last days.
/// `None`, nothing to play, is left for the render to tell.
pub(super) fn check_render_size(bytes: Option<u64>) -> Result<(), String> {
    let gigabytes = |bytes: u64| bytes as f64 / f64::from(1 << 30);
    match bytes.filter(|&bytes| bytes > offline::MAX_RENDER_BYTES) {
        Some(bytes) => Err(format!(
            "not exported: too long, it would take {:.0} GB of memory (at most {:.0})",
            gigabytes(bytes),
            gigabytes(offline::MAX_RENDER_BYTES)
        )),
        None => Ok(()),
    }
}

/// What a WAV export renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WavSource {
    /// Pattern `index`, `loop_count` times (from 1).
    Pattern { index: usize, loop_count: u32 },
    /// Song `index`, its whole song once.
    Song(usize),
}

/// What a WAV file dropped on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WavDrop {
    /// It is added to the kit.
    Add,
    /// It replaces the selected sample of the kit editor (Shift held).
    Replace,
}

/// A kit a file changed: its index, its sample to show, and what was done.
type KitChange = (usize, usize, String);

/// The file the synth presets are exported to.
pub(super) const SYNTHS_FILE_NAME: &str = "ordrumbox-synth-sounds.json";

/// The file a pattern is exported to as JSON (`ordrumbox-<name>.json`).
fn pattern_json_file_name(pattern: &Pattern) -> String {
    format!("ordrumbox-{}.json", store::safe_name(pattern.display_name()))
}

impl Session {
    /// A MIDI file dropped on the window (or given on the command line):
    /// new patterns from it, the last one selected.
    pub fn import_midi(&mut self, path: &Path) {
        if let Err(e) = self.import_midi_file(path) {
            self.message = e;
        }
    }

    /// A file given on the command line ("open with"): a MIDI file is
    /// imported, anything else is said, not ignored.
    pub fn open_argument(&mut self, path: &Path) {
        let said = std::mem::take(&mut self.message);
        if path.extension().is_some_and(|e| midi::is_midi_extension(&e.to_string_lossy())) {
            self.import_midi(path);
        } else {
            let extensions: Vec<String> = midi::EXTENSIONS.iter().map(|e| format!(".{e}")).collect();
            self.say(format!("{}: not a MIDI file ({}), not opened", path.display(), extensions.join(", ")));
        }
        // After what was said before it, at start.
        let outcome = std::mem::replace(&mut self.message, said);
        self.say_also(&outcome);
    }

    pub(super) fn open_picker(&mut self, purpose: Purpose) {
        let start = self.chrome.last_dir.clone();
        self.ask_file(purpose, self.import_target(purpose), start.as_deref(), None);
    }

    /// Ask for a file or folder for `purpose` on `target`, opening in `start`: of the
    /// program's dialog if it shows the system's, else of the picker drawn in
    /// the window. `file_name` is what an export of a single file is called.
    pub(super) fn ask_file(
        &mut self,
        purpose: Purpose,
        target: FileTarget,
        start: Option<&Path>,
        file_name: Option<String>,
    ) {
        if self.program.native_files {
            self.program.file_request = Some(FileRequest::new(purpose, target, start, file_name));
        } else {
            self.chrome.overlay = Some(Overlay::Picker(Picker::new(purpose, target, start)));
        }
    }

    /// From now on files are asked of the program's dialogs
    /// ([`Self::take_file_request`]), not of the picker in the window.
    pub fn use_native_dialogs(&mut self) {
        self.program.native_files = true;
    }

    /// The dialog asked for since the last call; its answer goes to [`Self::file_chosen`].
    pub fn take_file_request(&mut self) -> Option<FileRequest> {
        self.program.file_request.take()
    }

    /// The dialog of `request` is answered with `path`; `None`: it was cancelled.
    /// A file to write was confirmed by the dialog if it replaces one.
    pub fn file_chosen(&mut self, request: &FileRequest, path: Option<PathBuf>) {
        let Some(path) = path else { return };
        self.chrome.last_dir = if path.is_dir() { Some(path.clone()) } else { path.parent().map(Path::to_path_buf) };
        match request.export_to_file() {
            Some(export) => self.write_export(export, request.target(), &path),
            None => self.picked(request.purpose(), request.target(), path),
        }
    }

    /// The name of the file `export` writes now; `None` when there is nothing to write.
    #[cfg(test)]
    pub(super) fn export_file_name(&self, export: Export) -> Option<String> {
        let index = self.target_index(&self.export_target(export)?).ok()?;
        self.export_file_name_of(export, index)
    }

    /// The folder is picked: write `export` of `target` there, once confirmed
    /// if that replaces a file.
    pub(super) fn export_to(&mut self, export: Export, target: &FileTarget, dir: &Path) {
        let name = match self.target_index(target) {
            Ok(index) => self.export_file_name_of(export, index),
            Err(gone) => return self.message = format!("not exported: {gone}"),
        };
        let Some(name) = name else {
            self.message = NOTHING_TO_EXPORT.into();
            return;
        };
        let path = dir.join(name);
        // A folder made for the export is never written into one already there.
        if path.exists() && matches!(export, Export::KitFolder | Export::UserData) {
            self.message = format!("not exported: {} already exists", path.display());
        } else if path.exists() {
            let target = target.clone();
            self.chrome.overlay = Some(Overlay::ConfirmOverwrite { export, target, path, focus: NoticeButton::Keep });
        } else {
            self.write_export(export, target, &path);
        }
    }

    /// Write `export` of `target` to `path`, and say it.
    pub(super) fn write_export(&mut self, export: Export, target: &FileTarget, path: &Path) {
        let index = match self.target_index(target) {
            Ok(index) => index,
            Err(gone) => return self.message = format!("not exported: {gone}"),
        };
        let loop_count = self.chrome.export_loop_count;
        let written = match export {
            Export::PatternWav => self.write_wav(WavSource::Pattern { index, loop_count }, path),
            Export::SongWav => self.write_wav(WavSource::Song(index), path),
            Export::PatternStems => self.write_stems(Mode::Pattern(index), path),
            Export::SongStems => self.write_stems(Mode::Song(index), path),
            Export::PatternMidi => self.write_midi(index, loop_count, path),
            Export::SongMidi => self.write_song_midi(index, path),
            Export::PatternJson => self.write_pattern_json(index, path).map(|()| {
                let name = self.editor.library().patterns.get(index).map_or("pattern", Pattern::display_name);
                format!("Pattern \"{name}\" exported to {}", path.display())
            }),
            Export::Song => self.write_song(index, path),
            Export::KitMapping => self.kits.export_mapping(index, path),
            Export::KitFolder => self.kits.export_folder(index, path),
            Export::Project => return self.save_project_as(path),
            Export::Synths => return self.export_synths(path),
            Export::Library => return self.export_library(path),
            Export::UserData => return self.back_up_user_data(path),
        };
        self.message = written.unwrap_or_else(|e| e);
    }

    pub(super) fn picker_outcome(&mut self, outcome: Outcome) {
        let Outcome::Picked(path) = outcome else { return };
        let Some(Overlay::Picker(picker)) = self.chrome.overlay.take() else { return };
        self.chrome.last_dir = picker.dir().map(Path::to_path_buf);
        self.picked(picker.purpose(), picker.target(), path);
    }

    /// `path` is picked for `purpose` on `target`.
    pub(super) fn picked(&mut self, purpose: Purpose, target: &FileTarget, path: PathBuf) {
        match purpose {
            Purpose::ImportMidi => self.import_midi(&path),
            Purpose::ImportProject => self.import_project(&path),
            Purpose::ImportSong => self.message = self.import_song(&path).unwrap_or_else(|e| e),
            Purpose::ImportSynth => self.import_synths(&path),
            Purpose::ReplaceTrackSample => self.replace_track_sample(target, &path),
            Purpose::AddSample | Purpose::ReplaceSample => self.wav_picked(target, &path),
            Purpose::LoadMapping | Purpose::ImportFolder => self.drop_path(&path, WavDrop::Add),
            Purpose::Export(export) => self.export_to(export, target, &path),
            Purpose::ImportLibrary => self.ask(Pending::ImportLibrary(path)),
            Purpose::RestoreUserData => self.ask_restore(path),
            Purpose::UserFolder => self.ask_user_folder(path),
        }
    }

    /// A file or folder dropped on the window; a WAV file is added to the
    /// kit, or replaces the selected sample of the kit editor, as `wav` says.
    pub(crate) fn drop_path(&mut self, path: &Path, wav: WavDrop) {
        let ext = store::extension(path);
        let result = if path.is_dir() {
            self.kits.import_folder(path).map(|(kit, message)| (kit, 0, message))
        } else {
            match ext.as_str() {
                ext if midi::is_midi_extension(ext) => return self.import_midi(path),
                "odbox" => return self.import_project(path),
                // A project, as the import pickers take it, else a kit mapping.
                "json" => match store::is_project_file(path) {
                    Ok(true) => return self.import_project(path),
                    Ok(false) => self.kits.load_mapping(path).map(|(kit, message)| (kit, 0, message)),
                    Err(e) => Err(e),
                },
                "wav" => {
                    let replaced = self.kit_editor.sample().filter(|_| wav == WavDrop::Replace);
                    self.wav_into_kit(self.kit_index, replaced, path)
                }
                _ => Err(format!("{}: not a MIDI, WAV, project or kit file", path.display())),
            }
        };
        self.show_kit_change(result);
    }

    /// The WAV file picked for `target`: it replaces the sample chosen, or
    /// is added to the kit chosen.
    fn wav_picked(&mut self, target: &FileTarget, path: &Path) {
        let place = match target {
            FileTarget::Sample { .. } => self.target_sample(target).map(|(kit, sample)| (kit, Some(sample))),
            FileTarget::Kit(_) => self.target_index(target).map(|kit| (kit, None)),
            _ => Ok((self.kit_index, None)),
        };
        let result = place
            .map_err(|gone| format!("{}: not used, {gone}", path.display()))
            .and_then(|(kit, sample)| self.wav_into_kit(kit, sample, path));
        self.show_kit_change(result);
    }

    /// The WAV file at `path` in place of sample `replaced` of kit `kit`, or
    /// added to it: the kit, the sample and what was done.
    fn wav_into_kit(&mut self, kit: usize, replaced: Option<usize>, path: &Path) -> Result<KitChange, String> {
        match replaced {
            Some(sample) => self.kits.replace_sample(kit, sample, path).map(|message| (kit, sample, message)),
            None => self.kits.add_sample(kit, path).map(|(sample, message)| (kit, sample, message)),
        }
    }

    /// The kit and the sample a file changed, shown and used; or why not.
    fn show_kit_change(&mut self, result: Result<KitChange, String>) {
        match result {
            Ok((kit, sample, message)) => {
                self.kit_index = kit;
                self.kit_editor.select(sample);
                self.kits_changed(message);
                self.choose_kit(kit);
            }
            Err(e) => self.message = e,
        }
    }
}

impl Session {
    /// What `source` plays as a WAV file at `path`; what was written.
    pub(super) fn write_wav(&self, source: WavSource, path: &Path) -> Result<String, String> {
        let setup = self.render.as_ref().ok_or(NOTHING_TO_RENDER)?;
        let library = self.editor.library();
        let (mode, loops) = match source {
            WavSource::Song(index) => (Mode::Song(index), 1),
            WavSource::Pattern { index, loop_count } => (Mode::Pattern(index), loop_count),
        };
        check_render_size(offline::mix_bytes(library, mode, loops, setup.sample_rate))?;
        let started = Instant::now();
        let rendered = match source {
            WavSource::Song(index) => {
                if library.songs.get(index).is_none() {
                    return Err(NO_SONG.into());
                }
                offline::render_song(library, index, setup)
            }
            WavSource::Pattern { index, loop_count } => self.with_auto_loops(setup.seed, |next_lines| {
                offline::render_pattern(library, index, loop_count, setup, Some(&mut on_pattern(next_lines)))
            }),
        };
        let (left, right) = rendered.ok_or_else(no_playable_clip)?;
        let bytes =
            wav::encode(&left, &right, setup.sample_rate).map_err(|e| store::failed("not exported", path, e))?;
        store::write_atomic(path, bytes).map_err(|e| store::failed("not exported", path, e))?;
        let loops = match source {
            WavSource::Pattern { loop_count: 1, .. } => "1 loop, ".to_owned(),
            WavSource::Pattern { loop_count, .. } => format!("{loop_count} loops, "),
            WavSource::Song(_) => String::new(),
        };
        Ok(format!(
            "exported {} ({loops}{:.1} s of audio in {:.1} s)",
            path.display(),
            left.len() as f64 / f64::from(setup.sample_rate),
            started.elapsed().as_secs_f64()
        ))
    }

    /// Run `render` with the hook that gives the tracks in auto mode their new
    /// lines loop after loop, on the export's copy of the pattern, with the
    /// number of the loop.
    pub(super) fn with_auto_loops<T>(
        &self,
        seed: u64,
        render: impl FnOnce(&mut dyn FnMut(&mut Pattern, u64)) -> T,
    ) -> T {
        let (scales, mut rng) = (&self.generators.scales, Rng::new(seed));
        let styles = compose::learn(&self.generators.styles, &self.editor.library().patterns);
        let mut next_lines = |pattern: &mut Pattern, number: u64| {
            if generate::plays_auto(pattern) {
                generate::run_loop(&mut AutoGenerator::new(scales, &styles, &mut rng), pattern, number);
            }
        };
        render(&mut next_lines)
    }

    /// Pattern `p`, `loop_count` times, as a MIDI file at `path`; what was
    /// written. Its tracks in auto mode change loop after loop, as in a WAV export.
    pub(super) fn write_midi(&self, p: usize, loop_count: u32, path: &Path) -> Result<String, String> {
        let pattern = self.editor.library().patterns.get(p).ok_or(NO_PATTERN)?;
        let seed = self.render.as_ref().map_or(EXPORT_SEED, |setup| setup.seed);
        let bpm = self.editor.library().bpm;
        let bytes = self.with_auto_loops(seed, |next_lines| {
            midi::export(
                pattern,
                bpm,
                loop_count,
                &self.roots,
                &mut Rng::new(seed),
                &self.generators.scales,
                next_lines,
            )
        });
        store::write_atomic(path, &bytes).map_err(|e| store::failed("not exported", path, e))?;
        Ok(format!("exported {} ({} bytes)", path.display(), bytes.len()))
    }

    /// Song `s`, once from its start to its end, as a MIDI file at `path`;
    /// what was written.
    pub(super) fn write_song_midi(&self, s: usize, path: &Path) -> Result<String, String> {
        let library = self.editor.library();
        let song = library.songs.get(s).ok_or(NO_SONG)?;
        let seed = self.render.as_ref().map_or(EXPORT_SEED, |setup| setup.seed);
        let bytes = midi::export_song(library, song, &self.roots, &mut Rng::new(seed), &self.generators.scales)
            .ok_or_else(no_playable_clip)?;
        store::write_atomic(path, &bytes).map_err(|e| store::failed("not exported", path, e))?;
        Ok(format!("exported {} ({} bytes)", path.display(), bytes.len()))
    }

    /// Pattern `p` as JSON at `path`.
    pub(super) fn write_pattern_json(&self, p: usize, path: &Path) -> Result<(), String> {
        let pattern = self.editor.library().patterns.get(p).ok_or(NO_PATTERN)?;
        let text = pattern.to_json().to_file_text();
        store::write_atomic(path, text).map_err(|e| store::failed("not exported", path, e))
    }

    /// New patterns from the MIDI file at `path`, the last one shown; what
    /// the import says.
    pub(super) fn import_midi_file(&mut self, path: &Path) -> Result<String, String> {
        let name = path.file_name().map_or_else(|| "midi".into(), |n| n.to_string_lossy().into_owned());
        let bytes = std::fs::read(path).map_err(|e| store::failed("not imported", path, e))?;
        let (index, message) =
            self.editor.import_midi(&name, &bytes, &self.roots).map_err(|reason| format!("{name}: {reason}"))?;
        self.set_shown_pattern(index);
        self.edited();
        self.message.clone_from(&message);
        Ok(message)
    }

    /// Ask for the folder to write `export` to: the last one picked, at first
    /// the exports folder. What cannot be exported is said at once.
    pub(super) fn open_export(&mut self, export: Export) {
        match self.export_target(export) {
            Some(target) => self.open_export_of(export, target),
            None => self.message = NOTHING_TO_EXPORT.into(),
        }
    }

    /// [`Self::open_export`], of `target`.
    pub(super) fn open_export_of(&mut self, export: Export, target: FileTarget) {
        let refusal = match export {
            Export::PatternWav | Export::SongWav | Export::PatternStems | Export::SongStems
                if self.render.is_none() =>
            {
                Some(NOTHING_TO_RENDER)
            }
            Export::Synths if self.synths.presets().is_empty() => Some(NO_SYNTHS),
            _ => None,
        };
        if let Some(refusal) = refusal {
            self.message = refusal.into();
            return;
        }
        let start = self.chrome.last_dir.clone().filter(|d| d.is_dir()).or_else(store::exports_dir);
        let file_name = self.target_index(&target).ok().and_then(|index| self.export_file_name_of(export, index));
        self.ask_file(Purpose::Export(export), target, start.as_deref(), file_name);
    }

    /// The name of the file `export` writes for pattern, song or kit `index`,
    /// as it writes one or the other.
    pub(super) fn export_file_name_of(&self, export: Export, index: usize) -> Option<String> {
        let library = self.editor.library();
        let pattern = library.patterns.get(index);
        let song = library.songs.get(index);
        // Ids come as they are from the files loaded: one with `/` or `..`
        // must not lead the write out of the folder picked.
        Some(match export {
            Export::PatternWav => format!("ordrumbox-{}.wav", store::safe_name(&pattern?.id)),
            Export::SongWav => format!("ordrumbox-song-{}.wav", store::safe_name(&song?.id)),
            Export::PatternStems => format!("ordrumbox-{}-stems", store::safe_name(&pattern?.id)),
            Export::SongStems => format!("ordrumbox-song-{}-stems", store::safe_name(&song?.id)),
            Export::PatternMidi => format!("ordrumbox-{}.mid", store::safe_name(&pattern?.id)),
            Export::SongMidi => format!("ordrumbox-song-{}.mid", store::safe_name(&song?.id)),
            Export::PatternJson => pattern_json_file_name(pattern?),
            Export::Song => format!("{}.odbox", store::safe_name(&song?.name)),
            Export::Project => self.project_file_name(),
            Export::Synths => SYNTHS_FILE_NAME.to_owned(),
            Export::KitMapping => self.kits.mapping_file_name(index)?,
            Export::KitFolder => self.kits.folder_name(index)?,
            Export::Library => session_user_data::LIBRARY_FILE_NAME.to_owned(),
            Export::UserData => ordrumbox_system::user_data::backup_name(&ordrumbox_system::user_data::now_stamp()),
        })
    }
}
