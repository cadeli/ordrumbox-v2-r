//! The kits of a kits folder, read from disk as the app reads them: one folder
//! per kit, its WAV files its samples, described by `kits.json`.

use std::fmt::Display;
use std::fs;
use std::path::Path;

use ordrumbox_engine::{Kit, KitFolder, KitsRead, kits_from_folders};

/// The extension of a sample file, in any case.
pub const WAV_EXTENSION: &str = "wav";

/// Whether `file` is named as a WAV file.
#[must_use]
pub fn is_wav(file: &Path) -> bool {
    file.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(WAV_EXTENSION))
}

/// The WAV files of `folder`, as paths `kit/file` under the kits folder, sorted.
fn kit_folder(folder: &Path) -> Result<KitFolder, String> {
    let name = folder.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let mut paths = Vec::new();
    for entry in fs::read_dir(folder).map_err(failed_at(folder))? {
        let file = entry.map_err(failed_at(folder))?.file_name();
        if is_wav(Path::new(&file)) {
            paths.push(format!("{name}/{}", file.to_string_lossy()));
        }
    }
    paths.sort();
    Ok(KitFolder { name, paths })
}

/// The kit folders of `root` and their samples, as the app reads them
/// (the WAV files of each folder, not of its subfolders), by name.
pub fn kit_folders(root: &Path) -> Result<Vec<KitFolder>, String> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(root).map_err(failed_at(root))? {
        let path = entry.map_err(failed_at(root))?.path();
        if path.is_dir() {
            folders.push(kit_folder(&path)?);
        }
    }
    folders.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(folders)
}

/// The kits of the folders of `root`, as `described` (the kits of `kits.json`)
/// describes them, and what of them could not be used.
pub fn read_kits(root: &Path, described: &[Kit]) -> Result<KitsRead, String> {
    let folders = kit_folders(root)?;
    Ok(kits_from_folders(&folders, described, &[], |path| root.join(path).is_file()))
}

/// What a failure on `path` says: the path, then why.
pub fn failed_at<E: Display>(path: &Path) -> impl Fn(E) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}
