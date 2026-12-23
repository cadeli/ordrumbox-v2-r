//! The drum kits and their editing: a sample's instrument, kit, gain, tune
//! and decay; samples removed, normalized. A kit's files in and out (a WAV
//! file added or put in place of a sample, folders, mapping files) are in
//! `import_export`.
//!
//! Every change is saved: the kits to `kits.json`, the
//! audio of added, replaced or normalized samples to the user's `samples/`
//! folder, which wins over the assets' `kits/`.

use ordrumbox_core::names::first_free;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::kit::{Kit, KitSample};
use ordrumbox_engine::{SampleBank, analysis, wav};

use crate::assets::SampleSources;
use crate::store;

mod import_export;

/// The kits, the decoded audio of their samples, and where they are saved.
#[derive(Debug)]
pub struct KitSet {
    kits: Vec<Kit>,
    /// Audio by sample url.
    buffers: HashMap<String, Arc<SampleBuffer>>,
    sources: Option<SampleSources>,
    /// `kits.json`; `None`: kit edits are not saved.
    save_to: Option<PathBuf>,
    samples_dir: Option<PathBuf>,
}

/// The url of a file copied into kit `kit_name`: `imported/<kit>/<file>`.
/// Kept apart per kit, so that two kits' files of the same name do not
/// overwrite each other, and apart from the assets' folders, which the
/// user's `samples/` would otherwise shadow.
fn imported_url(kit_name: &str, file_name: &str) -> String {
    format!("{IMPORTED_DIR}/{}/{file_name}", store::safe_name(kit_name))
}

/// The first of `name`, `2-name`, `3-name`… whose `key` is not in `taken`,
/// then taken. `taken` holds the keys in lower case: on the file systems of
/// macOS and Windows, `Kick.wav` and `kick.wav` are one file.
fn free_name(taken: &mut HashSet<String>, name: &str, key: impl Fn(&str) -> String) -> String {
    let names = std::iter::once(name.to_owned()).chain((2..).map(|n| format!("{n}-{name}")));
    let unique = first_free(names, |unique| taken.contains(&key(unique).to_lowercase()));
    taken.insert(key(&unique).to_lowercase());
    unique
}

/// The urls the samples of `kits` play or were removed from, in lower case
/// ([`free_name`]).
fn taken_urls<'a>(kits: impl IntoIterator<Item = &'a Kit>) -> HashSet<String> {
    kits.into_iter()
        .flat_map(|k| k.samples.iter().map(|s| &s.path).chain(&k.removed))
        .map(|url| url.to_lowercase())
        .collect()
}

/// A url for file `file_name` copied into kit `kit_name`, not one of
/// `taken`, then taken: a second `kick.wav`, or a kit whose folder name
/// another kit's shares ("My Kit", "My_Kit"), gets a file of its own
/// (`2-kick.wav`) instead of writing over the first.
fn free_imported_url(taken: &mut HashSet<String>, kit_name: &str, file_name: &str) -> String {
    imported_url(kit_name, &free_name(taken, file_name, |name| imported_url(kit_name, name)))
}

/// The folder of `samples/` that the imported files are copied to.
const IMPORTED_DIR: &str = "imported";

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

pub(crate) fn is_wav(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav"))
}

/// What normalizing a kit did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Normalized {
    /// The samples scaled, their files written.
    pub count: usize,
    /// Why the next one, and those after it, were not.
    pub failure: Option<String>,
}

impl Normalized {
    /// What to tell the user.
    #[must_use]
    pub fn message(&self) -> String {
        match (&self.failure, self.count) {
            (None, 0) => "no samples to normalize".into(),
            (None, count) => format!("Normalized {count} sample(s)"),
            (Some(e), count) => format!("Normalized {count} sample(s) only: {e}"),
        }
    }
}

impl KitSet {
    pub fn new(
        kits: Vec<Kit>,
        bank: &SampleBank,
        sources: Option<SampleSources>,
        save_to: Option<PathBuf>,
        samples_dir: Option<PathBuf>,
    ) -> Self {
        let buffers = bank.samples().iter().map(|s| (s.sample.path.clone(), s.buffer.clone())).collect();
        Self { kits, buffers, sources, save_to, samples_dir }
    }

    /// No kits (no assets folder).
    pub fn empty() -> Self {
        Self { kits: Vec::new(), buffers: HashMap::new(), sources: None, save_to: None, samples_dir: None }
    }

    /// The bank of the kits as they are now (audio reused, missing samples
    /// read); with a message per sample that could not be loaded.
    pub fn bank(&mut self) -> (SampleBank, Vec<String>) {
        let sources = &self.sources;
        let (bank, errors) = SampleBank::rebuild(
            &self.kits,
            |url| self.buffers.get(url).cloned(),
            |url| match sources {
                Some(s) => s.read(url),
                None => Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no assets folder")),
            },
        );
        for sample in bank.samples() {
            self.buffers.entry(sample.sample.path.clone()).or_insert_with(|| sample.buffer.clone());
        }
        (bank, errors)
    }

    /// Save the kits (when they may be).
    pub fn save(&self) -> Result<(), String> {
        let Some(path) = &self.save_to else { return Ok(()) };
        store::save_kits(path, &self.kits).map_err(|e| store::failed("kits not saved", path, e))
    }

    /// The audio of sample `url`, if loaded.
    #[must_use]
    pub fn buffer(&self, url: &str) -> Option<&Arc<SampleBuffer>> {
        self.buffers.get(url)
    }

    /// The file sample `url` plays from; `None` without sample folders (tests).
    #[must_use]
    pub fn file(&self, url: &str) -> Option<PathBuf> {
        self.sources.as_ref()?.file(url)
    }

    /// The kits, in order. They change through the methods below, which keep
    /// the audio and the files with them.
    #[must_use]
    pub fn kits(&self) -> &[Kit] {
        &self.kits
    }

    /// Sample `sample` of kit `kit`.
    #[must_use]
    pub fn sample(&self, kit: usize, sample: usize) -> Option<&KitSample> {
        self.kits.get(kit)?.samples.get(sample)
    }

    /// Keep the audio of `url` in the user's samples folder (as 32-bit float).
    fn store_audio(&self, url: &str, buffer: &SampleBuffer) -> Result<(), String> {
        self.store_bytes(url, &wav::encode_float(buffer).map_err(|e| format!("{url}: {e}"))?)
    }

    fn store_bytes(&self, url: &str, bytes: &[u8]) -> Result<(), String> {
        let Some(dir) = &self.samples_dir else { return Err("no user data folder for samples".into()) };
        let path = store::sample_path(dir, url).ok_or_else(|| format!("{url}: not a sample path"))?;
        store::write_atomic(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Kit `kit`, to edit its texts and samples (`kit::edit`).
    pub fn kit_mut(&mut self, kit: usize) -> Option<&mut Kit> {
        self.kits.get_mut(kit)
    }

    /// The kits, to move samples between them (`kit::edit`).
    pub fn kits_mut(&mut self) -> &mut [Kit] {
        &mut self.kits
    }

    /// Sample `sample` of kit `kit`, to edit its settings (`kit::edit`).
    pub fn sample_mut(&mut self, kit: usize, sample: usize) -> Option<&mut KitSample> {
        self.kits.get_mut(kit)?.samples.get_mut(sample)
    }

    /// The samples of kit `kit` scaled to the kits' peak (−3 dB), up to the
    /// first whose file cannot be written.
    pub fn normalize(&mut self, kit: usize) -> Result<Normalized, String> {
        let urls: Vec<String> =
            self.kits.get(kit).ok_or("no such kit")?.samples.iter().map(|s| s.path.clone()).collect();
        let mut count = 0;
        for url in urls {
            let Some(buffer) = self.buffers.get(&url) else { continue };
            let Some(louder) = analysis::normalized(buffer) else { continue };
            if let Err(e) = self.store_audio(&url, &louder) {
                return Ok(Normalized { count, failure: Some(e) });
            }
            self.buffers.insert(url, Arc::new(louder));
            count += 1;
        }
        Ok(Normalized { count, failure: None })
    }

    // ─── Files ───────────────────────────────────────────────────────────────
}

#[cfg(test)]
mod tests {
    use ordrumbox_engine::kit::edit::{SampleField, move_sample};
    use std::fs;

    use super::import_export::KIT_FILE;
    use super::*;

    fn set(dir: &Path) -> KitSet {
        let kits = vec![
            Kit {
                name: "a".into(),
                samples: vec![KitSample {
                    key: Some("KICK".into()),
                    display_name: "kick".into(),
                    path: "k.wav".into(),
                    ..KitSample::default()
                }],
                ..Kit::default()
            },
            Kit { name: "b".into(), ..Kit::default() },
        ];
        let bank = SampleBank::from_samples(vec![ordrumbox_engine::kit::BankSample {
            kit: "a".into(),
            sample: kits[0].samples[0].clone(),
            buffer: Arc::new(SampleBuffer::mono(vec![0.25, -0.5, 0.1], 8000)),
        }]);
        KitSet::new(kits, &bank, None, Some(dir.join("kits.json")), Some(dir.join("samples")))
    }

    #[test]
    fn a_sample_goes_to_the_kit_chosen_when_two_share_its_name() {
        let dir = ordrumbox_test_support::scratch_dir("kitset_same_name");
        let mut kits = set(&dir);
        kits.kits[1].name = "a".into();
        let file = dir.join("SnareDrum.wav");
        fs::write(&file, wav::encode_float(&SampleBuffer::mono(vec![0.3; 10], 8000)).unwrap()).unwrap();
        assert_eq!(kits.add_sample(1, &file).unwrap().0, 0);
        assert_eq!([kits.kits[0].samples.len(), kits.kits[1].samples.len()], [1, 1]);
    }

    #[test]
    fn edits_and_files() {
        let dir = ordrumbox_test_support::scratch_dir("kitset");
        let mut kits = set(&dir);
        // The edits themselves are `kit::edit`'s; here, that they reach the saved kits.
        assert!(kits.sample_mut(0, 0).unwrap().set_value(SampleField::Gain, -3.0).is_some());
        assert!(
            kits.kit_mut(0)
                .unwrap()
                .set_text(ordrumbox_engine::kit::edit::KitText::Description, "dry, close-miked")
                .is_some()
        );

        assert_eq!(kits.normalize(0), Ok(Normalized { count: 1, failure: None }));
        // At the kits' peak, -3 dB.
        let louder = kits.buffer("k.wav").unwrap().left().to_vec();
        let peak = ordrumbox_core::num::db_to_gain(ordrumbox_engine::kit::KIT_PEAK_DB) as f32;
        assert!((louder[1] + peak).abs() < 1e-6, "{louder:?}");
        let saved = wav::decode(&fs::read(dir.join("samples").join("k.wav")).unwrap()).unwrap();
        assert_eq!(saved.left(), louder);

        let file = dir.join("SnareDrum.wav");
        fs::write(&file, wav::encode_float(&SampleBuffer::mono(vec![0.3; 10], 8000)).unwrap()).unwrap();
        assert_eq!(kits.add_sample(0, &file).unwrap().0, 1);
        assert_eq!(kits.kits[0].samples[1].key.as_deref(), Some("SNARE"));
        let (bank, errors) = kits.bank();
        assert!(errors.is_empty());
        assert_eq!(bank.samples().len(), 2);

        assert!(move_sample(kits.kits_mut(), 0, 1, 1).is_some());
        assert!(kits.kit_mut(1).unwrap().remove_sample(0).is_some());

        let mapping = dir.join(kits.mapping_file_name(0).unwrap());
        assert!(mapping.ends_with("ordrumbox-drumkit-a.json"));
        kits.export_mapping(0, &mapping).unwrap();
        kits.kits[0].samples.clear();
        assert_eq!(kits.load_mapping(&mapping).unwrap().0, 0);
        assert_eq!(kits.kits[0].samples.len(), 1);
        kits.save().unwrap();
        let saved = store::load_kits(&dir.join("kits.json")).unwrap().unwrap().0;
        assert_eq!((saved[0].name.as_str(), saved[0].samples[0].gain_db), ("a", -3.0));
        assert_eq!(saved[1].removed, ["imported/a/SnareDrum.wav"], "kept, so that the folder does not add it back");
    }

    #[test]
    fn imported_files_of_the_same_name_stay_apart() {
        let dir = ordrumbox_test_support::scratch_dir("kitset-import");
        let mut kits = set(&dir);
        for (folder, level) in [("808", 0.25), ("909", -0.5)] {
            let source = dir.join("sources").join(folder);
            fs::create_dir_all(&source).unwrap();
            fs::write(source.join("kick.wav"), wav::encode_float(&SampleBuffer::mono(vec![level; 4], 8000)).unwrap())
                .unwrap();
            kits.import_folder(&source).unwrap();
        }
        let file = dir.join("sources").join("808").join("kick.wav");
        kits.add_sample(0, &file).unwrap();

        let urls: Vec<&str> = kits.kits.iter().flat_map(|k| k.samples.iter().map(|s| s.path.as_str())).collect();
        assert_eq!(urls, ["k.wav", "imported/a/kick.wav", "imported/808/kick.wav", "imported/909/kick.wav"]);
        for (url, level) in [("imported/808/kick.wav", 0.25), ("imported/909/kick.wav", -0.5)] {
            assert_eq!(kits.buffer(url).unwrap().left()[0], level, "{url}");
            let saved = wav::decode(&fs::read(dir.join("samples").join(url)).unwrap()).unwrap();
            assert_eq!(saved.left()[0], level, "{url}");
        }
    }

    #[test]
    fn a_second_file_of_the_same_name_does_not_write_over_the_first() {
        let dir = ordrumbox_test_support::scratch_dir("kitset-same-name");
        let mut kits = set(&dir);
        let wav_file = |folder: &str, level: f32| {
            let source = dir.join("sources").join(folder);
            fs::create_dir_all(&source).unwrap();
            let file = source.join("kick.wav");
            fs::write(&file, wav::encode_float(&SampleBuffer::mono(vec![level; 4], 8000)).unwrap()).unwrap();
            file
        };
        let (first, second) = (wav_file("808", 0.25), wav_file("909", -0.5));
        assert_eq!(kits.add_sample(0, &first).unwrap().0, 1);
        assert_eq!(kits.add_sample(0, &second).unwrap().0, 2);
        let urls: Vec<&str> = kits.kits[0].samples.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(urls, ["k.wav", "imported/a/kick.wav", "imported/a/2-kick.wav"]);
        assert_eq!(kits.buffer("imported/a/kick.wav").unwrap().left()[0], 0.25);

        // Two kits whose folder names are one ("My Kit", "My_Kit").
        for name in ["My Kit", "My_Kit"] {
            let folder = dir.join("sources").join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::copy(&first, folder.join("kick.wav")).unwrap();
            kits.import_folder(&folder).unwrap();
        }
        let urls: Vec<&str> = kits.kits[2..].iter().map(|k| k.samples[0].path.as_str()).collect();
        assert_eq!(urls, ["imported/My_Kit/kick.wav", "imported/My_Kit/2-kick.wav"]);
        // The same folder again replaces its own kit, over its own files.
        kits.import_folder(&dir.join("sources").join("My Kit")).unwrap();
        assert_eq!(kits.kits[2].samples[0].path, "imported/My_Kit/kick.wav");
    }

    #[test]
    fn a_folder_with_nothing_readable_leaves_the_kit_of_its_name() {
        let dir = ordrumbox_test_support::scratch_dir("kitset-unreadable");
        let mut kits = set(&dir);
        let folder = dir.join("a");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("kick.wav"), b"not a wav").unwrap();
        let error = kits.import_folder(&folder).unwrap_err();
        assert!(error.contains("no sample could be read (not imported: kick.wav: "), "{error}");
        assert_eq!(kits.kits[0].samples.len(), 1, "kit \"a\" kept");
    }

    #[test]
    fn a_kit_goes_out_to_a_folder_with_its_samples_and_comes_back() {
        let dir = ordrumbox_test_support::scratch_dir("kit-folder");
        let mut kits = set(&dir);
        // A second sample of the same file name, from another folder, and the first one twice.
        let snare = Arc::new(SampleBuffer::mono(vec![0.5, -0.25], 8000));
        kits.buffers.insert("other/k.wav".into(), snare.clone());
        let mut second = kits.kits[0].samples[0].clone();
        (second.key, second.path, second.gain_db) = (Some("SNARE".into()), "other/k.wav".into(), -6.0);
        let again = KitSample { key: Some("RIM".into()), ..kits.kits[0].samples[0].clone() };
        kits.kits[0].samples.extend([second, again]);
        let kick = kits.buffer("k.wav").unwrap().clone();

        let out = dir.join("out").join("a");
        let message = kits.export_folder(0, &out).unwrap();
        assert_eq!(message, format!("Exported kit \"a\" with 2 sample(s) to {}", out.display()));
        let mut files: Vec<String> = fs::read_dir(&out).unwrap().map(|e| file_name(&e.unwrap().path())).collect();
        files.sort();
        assert_eq!(files, ["2-k.wav", "k.wav", KIT_FILE]);
        let mapping = ordrumbox_core::json::parse(&fs::read_to_string(out.join(KIT_FILE)).unwrap()).unwrap();
        let paths: Vec<String> =
            Kit::from_mapping_json(&mapping).unwrap().0.samples.into_iter().map(|s| s.path).collect();
        assert_eq!(paths, ["k.wav", "2-k.wav", "k.wav"]);
        assert_eq!(kits.export_folder(0, &out), Err(format!("{} already exists", out.display())));

        // Back in: the kit of its name replaced, the samples copied to the user's
        // samples/, its settings kept.
        kits.kits[0].samples.clear();
        let (index, message) = kits.import_folder(&out).unwrap();
        assert_eq!((index, message.as_str()), (0, "Imported kit \"a\" with 3 sample(s)"));
        let kit = &kits.kits[0];
        let paths: Vec<&str> = kit.samples.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(paths, ["imported/a/k.wav", "imported/a/2-k.wav", "imported/a/k.wav"]);
        assert_eq!((kit.samples[1].key.as_deref(), kit.samples[1].gain_db), (Some("SNARE"), -6.0));
        assert_eq!(kits.buffer("imported/a/2-k.wav").unwrap().left(), snare.left());
        assert_eq!(kits.buffer("imported/a/k.wav").unwrap().left(), kick.left());
        assert!(dir.join("samples").join("imported").join("a").join("2-k.wav").is_file());

        // A kit file naming what is not a file of its folder, or a file not
        // there: left out, and said; nothing readable at all is an error.
        let bad = dir.join("bad");
        fs::create_dir_all(&bad).unwrap();
        fs::copy(out.join("k.wav"), bad.join("k.wav")).unwrap();
        let entry = |path: &str| format!(r#"{{"path":"{path}","key":"KICK"}}"#);
        let kit_file = |entries: &[&str]| {
            let entries: Vec<String> = entries.iter().map(|p| entry(p)).collect();
            fs::write(bad.join(KIT_FILE), format!(r#"{{"name":"bad","samples":[{}]}}"#, entries.join(","))).unwrap();
        };
        kit_file(&["../k.wav", "none.wav", "k.wav"]);
        let (_, message) = kits.import_folder(&bad).unwrap();
        // The missing file with the system's own words for it.
        assert!(
            message.starts_with("Imported kit \"bad\" with 1 sample(s) (not read: ../k.wav, none.wav: "),
            "{message}"
        );
        kit_file(&["../k.wav"]);
        assert!(kits.import_folder(&bad).unwrap_err().ends_with("no sample could be read"));

        // A sample without audio: nothing exported, no folder made.
        kits.kits[0].samples[0].path = "gone.wav".into();
        let none = dir.join("none");
        assert_eq!(kits.export_folder(0, &none), Err("gone.wav: no audio".into()));
        assert!(!none.exists());
    }

    #[test]
    fn a_kit_imported_over_another_keeps_its_own_samples_at_the_next_start() {
        use ordrumbox_engine::{KitFolder, kits_from_folders};
        let dir = ordrumbox_test_support::scratch_dir("kitset_over_shipped");
        let folder = KitFolder { name: "a".into(), paths: vec!["a/kick.wav".into(), "a/snare.wav".into()] };
        let (shipped, _) = kits_from_folders(std::slice::from_ref(&folder), &[], &[], |_| true);
        let samples_dir = Some(dir.join("samples"));
        let mut kits = KitSet::new(shipped.clone(), &SampleBank::default(), None, None, samples_dir);
        let source = dir.join("a");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("kick.wav"), wav::encode_float(&SampleBuffer::mono(vec![0.3; 10], 8000)).unwrap())
            .unwrap();
        kits.import_folder(&source).unwrap();
        // As the next start reads them, from the kits saved.
        let (read, _) = kits_from_folders(&[folder], &shipped, kits.kits(), |_| true);
        assert_eq!(read[0].samples.iter().map(|s| s.path.as_str()).collect::<Vec<_>>(), ["imported/a/kick.wav"]);
    }

    #[test]
    fn a_kit_half_normalized_says_how_many_were() {
        let dir = ordrumbox_test_support::scratch_dir("kitset_half_normalized");
        let mut kits = set(&dir);
        let quiet = Arc::new(SampleBuffer::mono(vec![0.1; 4], 8000));
        kits.buffers.insert("s.wav".into(), quiet.clone());
        kits.kits[0].samples.push(KitSample::from_file("s.wav"));
        // A folder in the way of the second file.
        fs::create_dir_all(dir.join("samples").join("s.wav")).unwrap();
        let done = kits.normalize(0).unwrap();
        assert_eq!(done.count, 1);
        assert!(done.message().starts_with("Normalized 1 sample(s) only: "), "{}", done.message());
        assert_eq!(kits.buffer("s.wav"), Some(&quiet), "as its file");
    }
}
