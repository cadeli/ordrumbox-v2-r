//! A kit's files in and out: a WAV file added to a kit or put in place of a
//! sample, a folder of WAV files imported as a kit, a kit exported with its
//! samples to a folder of its own and imported back, and kit mapping files
//! (no audio).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path};
use std::sync::Arc;

use ordrumbox_core::Issue;
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::kit::edit::{put_kit, set_instruments_from_names};
use ordrumbox_engine::kit::{Kit, KitSample};
use ordrumbox_engine::wav;

use super::{KitSet, file_name, free_imported_url, free_name, is_wav, taken_urls};
use crate::store;

/// The file of a kit folder that holds the kit: its mapping, each sample's
/// path the name of its file in the folder.
pub(super) const KIT_FILE: &str = "kit.json";

/// `path` when it names a file of the folder itself (one plain component):
/// a kit file never leads out of its folder.
fn plain_file_name(path: &str) -> Option<&str> {
    let mut components = Path::new(path).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Some(path),
        _ => None,
    }
}

/// What a message adds for the values of a kit file that could not be read
/// (their defaults used): the first, and how many.
fn unread_values(issues: &[Issue]) -> String {
    match issues {
        [] => String::new(),
        [only] => format!(" ({only})"),
        [first, ..] => format!(" ({} problems, first: {first})", issues.len()),
    }
}

/// A file name for the sample of `url` in a kit folder, not one of `taken`
/// (two samples of one name from two folders), then taken ([`free_name`]).
fn folder_file_name(url: &str, taken: &mut HashSet<String>) -> String {
    let name = Path::new(url).file_name().map_or_else(|| "sample.wav".to_owned(), |n| n.to_string_lossy().into_owned());
    free_name(taken, &name, str::to_owned)
}

impl KitSet {
    /// The WAV files of a folder as a kit named after it
    /// (replacing a kit of that name); its index. A folder with no file
    /// that can be read is an error, the kit of its name left as it was. A folder with a
    /// [`KIT_FILE`] is a kit exported with its samples: read as it says.
    pub fn import_folder(&mut self, dir: &Path) -> Result<(usize, String), String> {
        if dir.join(KIT_FILE).is_file() {
            return self.import_kit_folder(dir);
        }
        let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut files = Vec::new();
        for entry in entries {
            let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
            if path.is_file() && is_wav(&path) {
                files.push(path);
            }
        }
        if files.is_empty() {
            return Err("No audio files found in selected directory".into());
        }
        files.sort();
        let kit_name = file_name(dir);
        // The kit of this name is replaced: its files may be written over, no other kit's.
        let mut taken = taken_urls(self.kits.iter().filter(|k| k.name != kit_name));
        let mut instruments = Vec::new();
        let mut failed = Vec::new();
        for path in &files {
            let url = free_imported_url(&mut taken, &kit_name, &file_name(path));
            match self.import_file(path, &url) {
                Ok(()) => instruments.push(KitSample::from_file(&url)),
                Err(e) => failed.push(e),
            }
        }
        let skipped = match failed.as_slice() {
            [] => String::new(),
            [only] => format!(" (1 not imported, {only})"),
            [first, ..] => format!(" ({} not imported, first {first})", failed.len()),
        };
        // Nothing read leaves the kit of this name as it was.
        if instruments.is_empty() {
            return Err(format!("{}: no sample could be read{skipped}", dir.display()));
        }
        set_instruments_from_names(&mut instruments);
        let count = instruments.len();
        let index = put_kit(&mut self.kits, Kit { name: kit_name.clone(), samples: instruments, ..Kit::default() });
        Ok((index, format!("Imported {count} files into kit \"{kit_name}\"{skipped}")))
    }

    /// A kit mapping file, replacing the kit of its name; its index.
    pub fn load_mapping(&mut self, path: &Path) -> Result<(usize, String), String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let invalid = |why: String| format!("Invalid drumkit JSON: {}: {why}", path.display());
        let value = ordrumbox_core::json::parse(&text).map_err(|e| invalid(e.to_string()))?;
        let (kit, issues) = Kit::from_mapping_json(&value).map_err(invalid)?;
        let name = kit.name.clone();
        let index = put_kit(&mut self.kits, kit);
        Ok((index, format!("Loaded drumkit \"{name}\"{}", unread_values(&issues))))
    }

    /// A kit folder ([`Self::export_folder`]): the kit of its [`KIT_FILE`],
    /// replacing a kit of that name, its samples copied to the user's
    /// `samples/`; its index. A sample whose file is missing or cannot be
    /// decoded is left out, and said.
    fn import_kit_folder(&mut self, dir: &Path) -> Result<(usize, String), String> {
        let file = dir.join(KIT_FILE);
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let value = ordrumbox_core::json::parse(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        let (mut kit, issues) = Kit::from_mapping_json(&value).map_err(|e| format!("{}: {e}", file.display()))?;
        // The kit of this name is replaced: its files may be written over, no other kit's.
        let mut taken = taken_urls(self.kits.iter().filter(|k| k.name != kit.name));
        // The url of each file of the folder, and those copied.
        let mut urls: HashMap<String, String> = HashMap::new();
        let mut stored = HashSet::new();
        let mut left_out = Vec::new();
        let mut samples = Vec::new();
        for mut sample in std::mem::take(&mut kit.samples) {
            let Some(name) = plain_file_name(&sample.path) else {
                left_out.push(sample.path);
                continue;
            };
            let url =
                urls.entry(name.to_owned()).or_insert_with(|| free_imported_url(&mut taken, &kit.name, name)).clone();
            if !stored.contains(&url) {
                if let Err(e) = self.import_file(&dir.join(name), &url) {
                    left_out.push(e);
                    continue;
                }
                stored.insert(url.clone());
            }
            sample.path = url;
            samples.push(sample);
        }
        if samples.is_empty() {
            return Err(format!("{}: no sample could be read", file.display()));
        }
        kit.samples = samples;
        let (name, count) = (kit.name.clone(), kit.samples.len());
        let index = put_kit(&mut self.kits, kit);
        let left_out =
            if left_out.is_empty() { String::new() } else { format!(" (not read: {})", left_out.join(", ")) };
        Ok((index, format!("Imported kit \"{name}\" with {count} sample(s){left_out}{}", unread_values(&issues))))
    }

    /// The folder kit `kit` is exported to, with its samples.
    pub fn folder_name(&self, kit: usize) -> Option<String> {
        Some(store::safe_name(&self.kits.get(kit)?.name))
    }

    /// The audio file of sample `url`, as it plays: the user's over the
    /// assets'; without sample folders (tests), the audio held, as WAV.
    fn sample_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        match &self.sources {
            Some(sources) => sources.read(url).map_err(|e| format!("{url}: {e}")),
            None => {
                let buffer = self.buffers.get(url).ok_or_else(|| format!("{url}: no audio"))?;
                wav::encode_float(buffer).map_err(|e| format!("{url}: {e}"))
            }
        }
    }

    /// Kit `kit` with its samples to the new folder `dir`: a [`KIT_FILE`] and
    /// the samples' files, which Import folder as kit reads back. Nothing is
    /// written when a sample cannot be read; a folder half written is removed.
    pub fn export_folder(&self, kit: usize, dir: &Path) -> Result<String, String> {
        let kit = self.kits.get(kit).ok_or("No drumkit selected")?;
        if dir.exists() {
            return Err(format!("{} already exists", dir.display()));
        }
        let mut copy = kit.clone();
        let mut names: HashMap<String, String> = HashMap::new();
        let mut taken = HashSet::new();
        let mut files = Vec::new();
        for sample in &mut copy.samples {
            let name = match names.get(&sample.path) {
                Some(name) => name.clone(),
                None => {
                    let name = folder_file_name(&sample.path, &mut taken);
                    files.push((name.clone(), self.sample_bytes(&sample.path)?));
                    names.insert(sample.path.clone(), name.clone());
                    name
                }
            };
            sample.path = name;
        }
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(dir)?;
            for (name, bytes) in &files {
                store::write_atomic(&dir.join(name), bytes)?;
            }
            store::write_atomic(&dir.join(KIT_FILE), copy.to_mapping_json().to_file_text())
        };
        if let Err(e) = write() {
            let cleaned = match fs::remove_dir_all(dir) {
                Ok(()) => String::new(),
                Err(left) => format!(" ({} left half written: {left})", dir.display()),
            };
            return Err(format!("{}: {e}{cleaned}", dir.display()));
        }
        Ok(format!("Exported kit \"{}\" with {} sample(s) to {}", kit.name, files.len(), dir.display()))
    }

    /// The file kit `kit`'s mapping is exported to.
    pub fn mapping_file_name(&self, kit: usize) -> Option<String> {
        Some(format!("ordrumbox-drumkit-{}.json", store::safe_name(&self.kits.get(kit)?.name)))
    }

    /// Kit `kit`'s mapping (no audio) to `path`.
    pub fn export_mapping(&self, kit: usize, path: &Path) -> Result<String, String> {
        let kit = self.kits.get(kit).ok_or("No drumkit selected")?;
        store::write_atomic(path, kit.to_mapping_json().to_file_text())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(format!("Saved drumkit \"{}\" to {}", kit.name, path.display()))
    }
}

impl KitSet {
    /// The bytes and the audio of WAV file `path`; an error names the file.
    fn decode(path: &Path) -> Result<(Vec<u8>, SampleBuffer), String> {
        let name = file_name(path);
        let bytes = fs::read(path).map_err(|e| format!("{name}: {e}"))?;
        let buffer = wav::decode(&bytes).map_err(|e| format!("{name}: Failed to decode WAV: {e}"))?;
        Ok((bytes, buffer))
    }

    /// WAV file `path` copied to the user's samples as `url`, its audio kept.
    fn import_file(&mut self, path: &Path, url: &str) -> Result<(), String> {
        let (bytes, buffer) = Self::decode(path)?;
        self.store_bytes(url, &bytes)?;
        self.buffers.insert(url.to_owned(), Arc::new(buffer));
        Ok(())
    }

    /// A WAV file into kit `kit`, its instrument guessed from
    /// its name; the index of the sample. A file of the name of one already
    /// there is a new sample, beside it.
    pub fn add_sample(&mut self, kit: usize, path: &Path) -> Result<(usize, String), String> {
        let name = file_name(path);
        let kit_name = self.kits.get(kit).map_or_else(|| "imported".to_owned(), |k| k.name.clone());
        let url = free_imported_url(&mut taken_urls(&self.kits), &kit_name, &name);
        self.import_file(path, &url)?;
        let kit = if kit < self.kits.len() {
            kit
        } else {
            self.kits.push(Kit { name: kit_name.clone(), ..Kit::default() });
            self.kits.len() - 1
        };
        let index = self.kits[kit].put_sample(KitSample::from_file(&url));
        Ok((index, format!("Added \"{name}\" to kit \"{kit_name}\"")))
    }

    /// New audio for sample `sample`, same url.
    pub fn replace_sample(&mut self, kit: usize, sample: usize, path: &Path) -> Result<String, String> {
        let url = self.sample(kit, sample).ok_or("no sample selected")?.path.clone();
        let (_, buffer) = Self::decode(path)?;
        self.store_audio(&url, &buffer)?;
        self.buffers.insert(url, Arc::new(buffer));
        let name = file_name(path);
        if let Some(kit_sample) = self.kits[kit].samples.get_mut(sample) {
            kit_sample.display_name.clone_from(&name);
        }
        Ok(format!("Replaced with \"{name}\""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_samples_named_alike_but_for_case_get_two_files() {
        let mut taken = HashSet::new();
        let names: Vec<_> = ["factory/Kick.wav", "user/kick.wav", "other/KICK.wav", "snare.wav"]
            .map(|url| folder_file_name(url, &mut taken))
            .into();
        assert_eq!(names, ["Kick.wav", "2-kick.wav", "3-KICK.wav", "snare.wav"]);
    }
}
