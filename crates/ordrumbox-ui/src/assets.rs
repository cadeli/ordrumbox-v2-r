//! The `assets` folder (`data/library.json`, `data/demos/*.json`, `data/kits.json`,
//! `data/scales.json`, `data/synth_presets.json`, `kits/**.wav`), found next
//! to the program, in this repository or given by `ORDRUMBOX_ASSETS`, and
//! loaded into the model.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use ordrumbox_core::json;
use ordrumbox_core::{Issue, Library, LoadReport, Scales, Styles};
use ordrumbox_engine::renamed_samples::update_paths;
use ordrumbox_engine::{
    Kit, KitFolder, SampleBank, SynthPresets, kits_from_folders, kits_from_json, update_root_notes,
};
use ordrumbox_logic::demo_catalog::DemoStyle;

use crate::store;
use crate::store::is_wav;

/// Environment variable naming the assets folder.
pub const ENV_VAR: &str = "ORDRUMBOX_ASSETS";

/// What the assets folder holds, loaded: the starter library, the demos,
/// the kits and their samples, the scales, styles and synth presets, and
/// what went wrong reading them.
#[derive(Debug)]
pub struct Assets {
    pub(crate) library: Library,
    pub(crate) report: LoadReport,
    /// The demos, a style per file of `data/demos/`, in file name order.
    pub(crate) demos: Vec<DemoStyle>,
    pub(crate) kits: Vec<Kit>,
    pub(crate) scales: Scales,
    /// Scales of `scales.json` that could not be read (not used).
    pub(crate) scale_issues: Vec<Issue>,
    /// Synth presets (`synth_presets.json`).
    pub(crate) synths: SynthPresets,
    /// Values of `synth_presets.json` a patch cannot read (their defaults played).
    pub(crate) synth_issues: Vec<Issue>,
    /// The styles the drum generation follows (`styles.json`).
    pub(crate) styles: Styles,
    /// Values of `styles.json` that could not be read (their defaults used).
    pub(crate) style_issues: Vec<Issue>,
    pub(crate) bank: SampleBank,
    /// Samples that could not be read or decoded.
    pub(crate) sample_errors: Vec<String>,
    /// Where samples are read from.
    pub(crate) sources: SampleSources,
    /// The user's `kits.json` could not be read: the assets' kits are used
    /// and kit edits are not saved (so as not to overwrite it).
    pub(crate) kits_error: Option<String>,
    /// Kits and samples left out, by source: the user's `kits.json` and the
    /// assets' (malformed), `kits/` (no such file, no folder).
    pub(crate) kit_issues: Vec<(String, Vec<Issue>)>,
    /// Asset files that could not be read (`kits.json`, `scales.json`,
    /// `synth_presets.json`, `styles.json`, `demos/`): what they hold is
    /// missing; a demo file with values repaired.
    pub(crate) errors: Vec<String>,
}

/// Where a sample url is read: the user's samples folder first, then the
/// assets' `kits/`.
#[derive(Debug, Clone)]
pub struct SampleSources {
    pub assets: PathBuf,
    pub user: Option<PathBuf>,
}

impl SampleSources {
    /// The bytes of sample `url` ([`Self::file`]); a path outside both
    /// folders is refused.
    pub fn read(&self, url: &str) -> io::Result<Vec<u8>> {
        match self.file(url) {
            Some(path) => fs::read(path),
            None => Err(io::Error::new(io::ErrorKind::InvalidInput, "unsafe sample path")),
        }
    }

    /// The file sample `url` is read from: the user's, else the assets'
    /// (which may not exist); `None` for a path outside both folders.
    pub fn file(&self, url: &str) -> Option<PathBuf> {
        if let Some(path) = self.user.as_deref().and_then(|dir| store::sample_path(dir, url))
            && path.is_file()
        {
            return Some(path);
        }
        store::sample_path(&self.assets, url)
    }

    /// Whether sample `url` is read from the assets, not from a file of the user's.
    fn is_shipped(&self, url: &str) -> bool {
        self.file(url) == store::sample_path(&self.assets, url)
    }
}

/// Folders searched, in order: `$ORDRUMBOX_ASSETS`, `assets/` next
/// to the program, `assets/` in the working folder, and this repository's
/// `assets/` (for `cargo run` from anywhere in the checkout); and why a
/// place could not be searched (the program's or the working folder unknown).
pub fn candidates() -> (Vec<PathBuf>, Vec<String>) {
    let mut dirs = Vec::new();
    let mut errors = Vec::new();
    if let Some(dir) = env::var_os(ENV_VAR) {
        dirs.push(PathBuf::from(dir));
    }
    match env::current_exe() {
        Ok(exe) => dirs.extend(exe.parent().map(|dir| dir.join("assets"))),
        Err(e) => errors.push(format!("the program's folder: {e}")),
    }
    match env::current_dir() {
        Ok(cwd) => dirs.push(cwd.join("assets")),
        Err(e) => errors.push(format!("the working folder: {e}")),
    }
    dirs.push(checkout_assets());
    (dirs, errors)
}

/// The `assets/` of the checkout this crate was built from.
fn checkout_assets() -> PathBuf {
    // This crate is `crates/ordrumbox-ui`: two folders under the checkout.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.ancestors().nth(2).unwrap_or(manifest).join("assets")
}

/// The first candidate holding `data/library.json`.
pub fn find() -> Option<PathBuf> {
    candidates().0.into_iter().find(|dir| dir.join("data").join(LIBRARY).is_file())
}

/// Asset file `name` of `data`, read and decoded; `None` when it cannot be,
/// the error pushed on `errors`.
fn read_asset<T>(
    data: &Path,
    name: &str,
    errors: &mut Vec<String>,
    decode: impl FnOnce(json::Value) -> Result<T, String>,
) -> Option<T> {
    let path = data.join(name);
    store::load_json(&path)
        .and_then(|v| decode(v).map_err(|e| store::failed_at(&path, e)))
        .map_err(|e| errors.push(e))
        .ok()
}

/// The starter library, the starting point of the user's.
pub const LIBRARY: &str = "library.json";

/// The files of `data` describing the kits, and holding the scales, the
/// synth presets and the styles.
const KITS: &str = "kits.json";
const SCALES: &str = "scales.json";
const SYNTHS: &str = "synth_presets.json";
const STYLES: &str = "styles.json";

/// The folder of `data` holding the demos, a style per file.
pub const DEMOS: &str = "demos";

/// The demo styles of `data/demos/`, in file name order (the file names
/// start with their place); what cannot be read is pushed on `errors`.
fn load_demos(data: &Path, errors: &mut Vec<String>) -> Vec<DemoStyle> {
    let folder = data.join(DEMOS);
    let mut paths: Vec<PathBuf> = match fs::read_dir(&folder) {
        Ok(entries) => entries
            .filter_map(|entry| entry.map(|e| e.path()).map_err(|e| errors.push(store::failed_at(&folder, e))).ok())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect(),
        Err(e) => {
            errors.push(store::failed_at(&folder, e));
            return Vec::new();
        }
    };
    paths.sort();
    let mut styles = Vec::new();
    for path in paths {
        let Ok(value) = store::load_json(&path).map_err(|e| errors.push(e)) else { continue };
        let (library, report) = Library::from_json(&value);
        errors.extend(report.summary(&path.display().to_string()));
        let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        styles.push(DemoStyle::new(library, &stem));
    }
    styles
}

/// The kits as loaded, with what went wrong.
struct LoadedKits {
    kits: Vec<Kit>,
    /// The user's `kits.json` could not be read.
    kits_error: Option<String>,
    /// What each source left out.
    kit_issues: Vec<(String, Vec<Issue>)>,
}

/// The kits: the folders of `kits/` (`sources.assets`) described by
/// `data/kits.json` and the user's `kits.json`
/// ([`ordrumbox_engine::kits_from_folders`]).
fn load_kits(data: &Path, user_kits: Option<PathBuf>, sources: &SampleSources, errors: &mut Vec<String>) -> LoadedKits {
    let mut kit_issues = Vec::new();
    let (mut edited, kits_error) = match user_kits.map(|p| (store::load_kits(&p), p)) {
        Some((Ok(Some((kits, issues))), path)) => {
            kit_issues.push((path.display().to_string(), issues));
            (kits, None)
        }
        Some((Err(e), _)) => (Vec::new(), Some(e)),
        _ => (Vec::new(), None),
    };
    let shipped = read_asset(data, KITS, errors, |v| kits_from_json(&v)).map_or_else(Vec::new, |(kits, issues)| {
        kit_issues.push((KITS.to_owned(), issues));
        kits
    });
    let (folders, mut unreadable) = kit_folders(&sources.assets).unwrap_or_else(|e| {
        errors.push(store::failed_at(&sources.assets, e));
        (Vec::new(), Vec::new())
    });
    let exists = |url: &str| sources.file(url).is_some_and(|path| path.is_file());
    update_paths(&mut edited, exists);
    update_root_notes(&mut edited, &shipped, |url| sources.is_shipped(url));
    let (kits, left_out) = kits_from_folders(&folders, &shipped, &edited, exists);
    unreadable.extend(left_out);
    kit_issues.push(("kits/".to_owned(), unreadable));
    LoadedKits { kits, kits_error, kit_issues }
}

/// The folders of `kits` (hidden ones aside), by name, each with its WAV
/// files as sample paths (`kit/file.wav`), by name; a folder that cannot be
/// read is left out, with an issue named after it, and the others kept. Only
/// a `kits` that cannot be read is an error.
pub fn kit_folders(kits: &Path) -> io::Result<(Vec<KitFolder>, Vec<Issue>)> {
    let mut folders = Vec::new();
    let mut issues = Vec::new();
    for entry in fs::read_dir(kits)? {
        let path = entry?.path();
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        if !path.is_dir() || name.starts_with('.') {
            continue;
        }
        match wav_paths(&path, &name) {
            Ok(paths) => folders.push(KitFolder { name, paths }),
            Err(e) => issues.push(Issue::new(name, format!("cannot be read: {e}"))),
        }
    }
    folders.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((folders, issues))
}

/// The WAV files of kit folder `path`, named `name`, as sample paths
/// (`name/file.wav`), by name.
fn wav_paths(path: &Path, name: &str) -> io::Result<Vec<String>> {
    let mut paths = Vec::new();
    for file in fs::read_dir(path)? {
        let file = file?.path();
        if file.is_file()
            && is_wav(&file)
            && let Some(file_name) = file.file_name()
        {
            paths.push(format!("{name}/{}", file_name.to_string_lossy()));
        }
    }
    paths.sort();
    Ok(paths)
}

/// Load everything, the user's `kits.json` and samples folder first when
/// given (`None`: the assets' only); only an unreadable `library.json` is
/// fatal.
pub fn load(dir: &Path, user_kits: Option<PathBuf>, user_samples: Option<PathBuf>) -> Result<Assets, String> {
    let data = dir.join("data");
    let (library, report) = Library::from_json(&store::load_json(&data.join(LIBRARY))?);
    let mut errors = Vec::new();
    let demos = load_demos(&data, &mut errors);
    let sources = SampleSources { assets: dir.join("kits"), user: user_samples };
    let LoadedKits { kits, kits_error, kit_issues } = load_kits(&data, user_kits, &sources, &mut errors);
    let scales_json = read_asset(&data, SCALES, &mut errors, Ok);
    let synths = read_asset(&data, SYNTHS, &mut errors, |v| SynthPresets::from_json(&v)).unwrap_or_default();
    let synth_issues = synths.issues();
    let (scales, scale_issues) = scales_json.as_ref().map(Scales::from_json).unwrap_or_default();
    let (styles, style_issues) =
        read_asset(&data, STYLES, &mut errors, |v| Ok(Styles::from_json(&v))).unwrap_or_default();
    let (bank, sample_errors) = SampleBank::load(&kits, |url| sources.read(url));
    Ok(Assets {
        library,
        report,
        demos,
        kits,
        scales,
        synths,
        synth_issues,
        scale_issues,
        styles,
        style_issues,
        bank,
        sample_errors,
        sources,
        kits_error,
        kit_issues,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use ordrumbox_engine::TrackSound;
    use ordrumbox_engine::assign::assign_track;

    use super::*;

    /// This repository's `assets/`, without the user's kits and samples.
    fn repository_assets() -> Assets {
        load(&checkout_assets(), None, None).unwrap()
    }

    #[test]
    fn the_assets_load_without_an_error() {
        let assets = repository_assets();
        assert_eq!(assets.errors, Vec::<String>::new());
        assert_eq!(assets.kits_error, None);
        assert!(assets.kit_issues.iter().all(|(_, issues)| issues.is_empty()), "{:#?}", assets.kit_issues);
        assert_eq!(assets.report.issues, Vec::new());
        assert_eq!(assets.report.dropped_clips, Vec::new());
        assert_eq!(assets.style_issues, Vec::new());
        assert_eq!(assets.scale_issues, Vec::new());
        assert_eq!(assets.synth_issues, Vec::new());
        assert!(!assets.library.patterns.is_empty());
        assert!(assets.demos.iter().all(|style| !style.library().patterns.is_empty()));
        assert!(!assets.demos.is_empty() && !assets.kits.is_empty());
        assert!(!assets.synths.is_empty());
        assert!(assets.scales.names().next().is_some());
    }

    #[test]
    fn kits_saved_by_an_earlier_release_take_the_root_notes_shipped_since() {
        let dir = ordrumbox_test_support::scratch_dir("kits-former-roots");
        let (bass, replaced) = ("vintage60/bass-c3.wav", "8bits/bass-c3.wav");
        let mut kits = repository_assets().kits;
        for sample in kits.iter_mut().flat_map(|kit| &mut kit.samples) {
            if [bass, replaced].contains(&sample.path.as_str()) {
                (sample.root_midi, sample.gain_db) = (Some(48.0), -3.0);
            }
        }
        let (saved, samples) = (dir.join("kits.json"), dir.join("samples"));
        store::save_kits(&saved, &kits).unwrap();
        fs::create_dir_all(samples.join("8bits")).unwrap();
        fs::copy(checkout_assets().join("kits").join(bass), samples.join(replaced)).unwrap();

        let loaded = load(&checkout_assets(), Some(saved), Some(samples)).unwrap();
        let sample = |path: &str| &loaded.bank.get(loaded.bank.find_path(path).unwrap()).unwrap().sample;
        assert_eq!((sample(bass).root_midi, sample(bass).gain_db), (Some(36.0), -3.0), "the user's gain stays");
        assert_eq!(sample(replaced).root_midi, Some(48.0), "a file of the user's keeps its note");
    }

    #[test]
    fn a_track_and_a_kit_saved_before_a_sample_was_renamed_still_find_it() {
        let dir = ordrumbox_test_support::scratch_dir("kits-former-paths");
        let (former, now) = ("electro/cow.wav", "electro/cow-c5.wav");
        let mut kits = repository_assets().kits;
        for sample in kits.iter_mut().flat_map(|kit| &mut kit.samples).filter(|s| s.path == now) {
            (sample.path, sample.gain_db) = (former.to_owned(), -3.0);
        }
        let saved = dir.join("kits.json");
        store::save_kits(&saved, &kits).unwrap();

        let loaded = load(&checkout_assets(), Some(saved), None).unwrap();
        let sample = &loaded.bank.get(loaded.bank.find_path(former).unwrap()).unwrap().sample;
        assert_eq!((sample.path.as_str(), sample.gain_db), (now, -3.0));
        let count = loaded.kits.iter().flat_map(|kit| &kit.samples).filter(|s| s.path == now).count();
        assert_eq!(count, 1, "not added again beside the user's");
    }

    #[cfg(unix)]
    #[test]
    fn a_kit_folder_that_cannot_be_read_leaves_the_others() {
        use std::os::unix::fs::PermissionsExt as _;
        let kits = ordrumbox_test_support::scratch_dir("kit-folders-unreadable");
        for name in ["a", "b"] {
            fs::create_dir_all(kits.join(name)).unwrap();
            fs::write(kits.join(name).join("kick.wav"), "wav").unwrap();
        }
        fs::set_permissions(kits.join("b"), fs::Permissions::from_mode(0o000)).unwrap();
        // Root reads it all the same: nothing to see then.
        let is_root = fs::read_dir(kits.join("b")).is_ok();
        let (folders, issues) = kit_folders(&kits).unwrap();
        fs::set_permissions(kits.join("b"), fs::Permissions::from_mode(0o755)).unwrap();
        if is_root {
            return;
        }
        assert_eq!(folders.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["a"]);
        assert_eq!(folders[0].paths, ["a/kick.wav"]);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].at, "b");
    }

    #[test]
    fn every_demo_track_has_a_sound() {
        let assets = repository_assets();
        assert_eq!(assets.sample_errors, Vec::<String>::new());
        // The kit the app starts with.
        let kit = &assets.kits[0].name;
        let demos = assets.demos.iter().map(DemoStyle::library);
        for pattern in std::iter::once(&assets.library).chain(demos).flat_map(|library| &library.patterns) {
            for track in &pattern.tracks {
                let sound = assign_track(track, &assets.bank, kit, &assets.synths, &mut |_| 0);
                assert_ne!(sound, TrackSound::None, "pattern {:?}, track {}", pattern.name, track.name);
            }
        }
    }

    #[test]
    fn the_starter_library_is_among_the_demos() {
        let assets = repository_assets();
        let in_demos = |id: &str| assets.demos.iter().any(|style| style.library().pattern(id).is_some());
        for pattern in &assets.library.patterns {
            assert!(in_demos(&pattern.id), "starter pattern {} is in no demo style", pattern.id);
        }
        for song in &assets.library.songs {
            assert!(assets.demos.iter().any(|style| style.library().song_index(&song.id).is_some()), "{}", song.id);
        }
    }

    #[test]
    fn no_two_demos_share_an_id() {
        let assets = repository_assets();
        let mut ids = std::collections::HashSet::new();
        for library in assets.demos.iter().map(DemoStyle::library) {
            for id in library.patterns.iter().map(|p| &p.id).chain(library.songs.iter().map(|s| &s.id)) {
                assert!(ids.insert(id.clone()), "{id} is in two demo files");
            }
        }
    }
}
