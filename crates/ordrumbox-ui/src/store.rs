//! The user's files, kept in the user data folder — the library (`library.json`, `song.json` format,
//! written a moment after each edit and on quit, with the synth presets
//! edited), the kits once edited
//! (`kits.json`, `drumkits.json` format) and the samples added or changed
//! (`samples/`). The assets are only the starting point, never written.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use ordrumbox_core::json;
use ordrumbox_core::{Library, LoadReport};
use ordrumbox_engine::{Kit, KitsRead, SynthPresets, kits_from_json, kits_to_json};

/// Environment variable naming the library file (overrides the default place).
pub const ENV_VAR: &str = "ORDRUMBOX_LIBRARY";
pub const FILE_NAME: &str = "library.json";
/// The settings file's name, in the user data folder.
pub const SETTINGS_FILE: &str = "settings.json";
/// The edited kits' file name, in the user data folder.
pub const KITS_FILE: &str = "kits.json";

/// The folder of the samples added or changed, in the user data folder.
pub const SAMPLES_FOLDER: &str = "samples";
/// The folder of the projects, named from the time they were called songs, in
/// the user data folder.
pub const PROJECTS_FOLDER: &str = "songs";

/// The path environment variable `name` holds; none when it is empty.
pub fn path_variable(name: &str) -> Option<PathBuf> {
    env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from)
}

/// The default user data folder, where the folder chosen in the app is noted:
/// `%APPDATA%\orDrumbox` (Windows), `~/Library/Application Support/orDrumbox`
/// (macOS), `$XDG_DATA_HOME/ordrumbox` or `~/.local/share/ordrumbox` (others).
pub fn default_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        path_variable("APPDATA").map(|d| d.join("orDrumbox"))
    } else if cfg!(target_os = "macos") {
        path_variable("HOME").map(|h| h.join("Library").join("Application Support").join("orDrumbox"))
    } else {
        path_variable("XDG_DATA_HOME")
            .or_else(|| path_variable("HOME").map(|h| h.join(".local").join("share")))
            .map(|d| d.join("ordrumbox"))
    }
}

/// The library file `$ORDRUMBOX_LIBRARY` names, if it is set.
pub fn env_library() -> Option<PathBuf> {
    path_variable(ENV_VAR)
}

/// Where the library is saved: the file `$ORDRUMBOX_LIBRARY` names, else
/// `library.json` in the folder chosen in the app, else in the default
/// folder. `None` when the folder chosen cannot be used ([`location_problem`]).
pub fn path() -> Option<PathBuf> {
    if let Some(file) = env_library() {
        return Some(file);
    }
    let default = default_dir()?;
    match chosen_dir_in(&default) {
        Ok(Some(dir)) => Some(dir.join(FILE_NAME)),
        Ok(None) => Some(default.join(FILE_NAME)),
        // Reported by `location_problem`, at start.
        Err(_) => None,
    }
}

/// In the default folder: the user data folder chosen in the app, when it
/// is another one (`{"userFolder": "<path>"}`).
const LOCATION_FILE: &str = "location.json";
const LOCATION_KEY: &str = "userFolder";

/// Why the user data folder chosen in the app cannot be used, if it cannot.
pub fn location_problem() -> Option<String> {
    if env_library().is_some() {
        return None;
    }
    chosen_dir_in(&default_dir()?).err()
}

/// The folder chosen in the app, noted in `default`; `None` when none is.
/// One that is not there any more (a drive not plugged in) is an error:
/// files are never written to a folder made in its place.
fn chosen_dir_in(default: &Path) -> Result<Option<PathBuf>, String> {
    let path = default.join(LOCATION_FILE);
    let Some(text) = read_if_present(&path)? else {
        return Ok(None);
    };
    let value = json::parse(&text).map_err(|e| failed_at(&path, e))?;
    let dir = value
        .get(LOCATION_KEY)
        .and_then(json::Value::as_str)
        .filter(|d| !d.is_empty())
        .ok_or_else(|| format!("{}: no \"{LOCATION_KEY}\"", path.display()))?;
    let dir = PathBuf::from(dir);
    if !dir.is_dir() {
        return Err(format!(
            "user data folder {} not found (chosen in the app, noted in {})",
            dir.display(),
            path.display()
        ));
    }
    Ok(Some(dir))
}

/// The text of the file at `path`; `None` when there is none. Any other
/// failure is an error naming the file.
fn read_if_present(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(failed_at(path, e)),
    }
}

/// Whether the JSON file at `path` is a project (a kit mapping is not); a
/// file unreadable or not JSON is an error naming it.
pub fn is_project_file(path: &Path) -> Result<bool, String> {
    load_json(path).map(|value| Library::is_project_record(&value))
}

/// The JSON of the file at `path` (the MCP endpoint file, `mcp.json`, for
/// one); an error naming it when it is missing or cannot be read or parsed.
pub fn load_json(path: &Path) -> Result<json::Value, String> {
    let text = fs::read_to_string(path).map_err(|e| failed_at(path, e))?;
    json::parse(&text).map_err(|e| failed_at(path, e))
}

/// `a` and `b` are the same folder (compared as written when one cannot be resolved).
pub fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Use `dir` as the user data folder from now on (at the next load): noted
/// in the default folder, or the note removed when `dir` is the default.
pub fn choose_dir(dir: &Path) -> Result<(), String> {
    let default = default_dir().ok_or("no default user data folder to note the choice in")?;
    choose_dir_in(&default, dir)
}

fn choose_dir_in(default: &Path, dir: &Path) -> Result<(), String> {
    let path = default.join(LOCATION_FILE);
    if same_folder(dir, default) {
        return match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(failed_at(&path, e)),
        };
    }
    let text = dir.to_str().ok_or_else(|| format!("{}: not a UTF-8 path, cannot be noted", dir.display()))?;
    let mut record = json::Object::new();
    record.insert(LOCATION_KEY, json::Value::from(text));
    write_atomic(&path, json::Value::Object(record).to_file_text()).map_err(|e| failed_at(&path, e))
}

/// Where WAV exports go: `exports` in the user data folder (next to the
/// library file when `$ORDRUMBOX_LIBRARY` names one).
pub fn exports_dir() -> Option<PathBuf> {
    Some(path()?.parent()?.join("exports"))
}

/// The user data folder (the library's folder).
pub fn user_dir() -> Option<PathBuf> {
    Some(path()?.parent()?.to_path_buf())
}

/// Where projects are saved ([`PROJECTS_FOLDER`]).
pub fn projects_dir() -> Option<PathBuf> {
    Some(user_dir()?.join(PROJECTS_FOLDER))
}

/// The longest file name made of a name, in bytes: the systems take 255, an
/// extension and a prefix included.
const MAX_NAME_BYTES: usize = 200;

/// A project, pattern or kit name as a file or folder name: what is not a
/// letter (of any alphabet), a digit, `_` or `-` becomes `_`; cut at
/// [`MAX_NAME_BYTES`]. Two names can give the same one: what writes a file
/// checks that it replaces the right one.
pub fn safe_name(name: &str) -> String {
    let mut safe = String::with_capacity(name.len());
    for c in name.chars() {
        let c = if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' };
        if safe.len() + c.len_utf8() > MAX_NAME_BYTES {
            break;
        }
        safe.push(c);
    }
    safe
}

/// The project files of `dir` (`.odbox`), by name; none when `dir` does not
/// exist yet.
pub fn list_projects(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut projects = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("odbox")) {
            projects.push(path);
        }
    }
    projects.sort();
    Ok(projects)
}

/// Write a project file (through a temporary file).
pub fn save_project(path: &Path, record: &json::Value) -> io::Result<()> {
    write_atomic(path, record.to_file_text())
}

/// The app settings (`settings.json`: `master`, the master bus; `updates`,
/// the update check).
pub fn settings_path() -> Option<PathBuf> {
    Some(user_dir()?.join(SETTINGS_FILE))
}

/// The settings of the settings file at `path`; none when it does not
/// exist yet. A file that cannot be read, or is not a JSON object, is an error.
pub fn load_settings(path: &Path) -> Result<json::Object, String> {
    let Some(text) = read_if_present(path)? else {
        return Ok(json::Object::new());
    };
    json::parse(&text)
        .map_err(|e| failed_at(path, e))?
        .as_object()
        .cloned()
        .ok_or_else(|| format!("{}: not a JSON object", path.display()))
}

/// Setting `key` of the settings file, if it has one (an unreadable file is an error).
pub fn load_setting(path: &Path, key: &str) -> Result<Option<json::Value>, String> {
    Ok(load_settings(path)?.get(key).cloned())
}

/// Write setting `key`, keeping the file's other settings ([`save_settings`]).
pub fn save_setting(path: &Path, key: &str, value: json::Value) -> io::Result<()> {
    save_settings(path, [(key, value)])
}

/// Write the settings `changed`, each a key and its value, in one go,
/// keeping the file's others. A file that cannot be read or is not a JSON
/// object is an error, never written over.
pub fn save_settings<'a>(path: &Path, changed: impl IntoIterator<Item = (&'a str, json::Value)>) -> io::Result<()> {
    let mut settings = load_settings(path)
        .map_err(|why| io::Error::new(io::ErrorKind::InvalidData, format!("{why}, not written over")))?;
    for (key, value) in changed {
        settings.insert(key, value);
    }
    write_atomic(path, json::Value::Object(settings).to_file_text())
}

/// Where the running app tells `ordrumbox --mcp` how to reach it
/// (`mcp_link.rs`): its port and the token a connection must give.
pub fn mcp_endpoint_path() -> Option<PathBuf> {
    Some(user_dir()?.join("mcp.json"))
}

/// The file earlier versions saved the synth presets edited in, for every library.
pub const SYNTHS_FILE: &str = "synth_presets.json";

/// Where earlier versions saved the synth presets edited, for every library:
/// read for a library saved without its own, never written.
pub fn synths_path() -> Option<PathBuf> {
    Some(user_dir()?.join(SYNTHS_FILE))
}

/// Where still older versions saved them: read when there is no
/// `synth_presets.json`.
pub const OLD_SYNTHS_FILE: &str = "generated_sounds.json";

/// The synth presets file to read: the current one, else an older save.
pub fn saved_synths_path() -> Option<PathBuf> {
    let current = synths_path()?;
    let old = current.with_file_name(OLD_SYNTHS_FILE);
    Some(if !current.exists() && old.is_file() { old } else { current })
}

/// The synth presets of a presets file, if there is one (an unreadable file is an error).
pub fn load_synths(path: &Path) -> Result<Option<SynthPresets>, String> {
    load_present(path, |text| json::parse(text).map_err(|e| e.to_string()).and_then(|v| SynthPresets::from_json(&v)))
}

/// The file at `path` read by `read`: `None` when there is no such file, the
/// path in the message of one that cannot be read.
fn load_present<T, E: std::fmt::Display>(
    path: &Path,
    read: impl FnOnce(&str) -> Result<T, E>,
) -> Result<Option<T>, String> {
    let Some(text) = read_if_present(path)? else {
        return Ok(None);
    };
    read(&text).map(Some).map_err(|e| failed_at(path, e))
}

/// The name of the file at `path`, as a message shows it (empty when the
/// path has none).
#[must_use]
pub fn shown_file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The extension of `path`, in lower case (empty when it has none): what
/// tells a file's kind, whatever its case.
#[must_use]
pub fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// The message of a file that could not be read or written: `what`, the
/// file, then why (`not exported: /a/b.wav: …`).
#[must_use]
pub fn failed(what: &str, path: &Path, e: impl std::fmt::Display) -> String {
    format!("{what}: {}", failed_at(path, e))
}

/// Why the file at `path` could not be read or written, after its path.
#[must_use]
pub fn failed_at(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

/// Write a presets file (the synth editor's export).
pub fn save_synths(path: &Path, synths: &SynthPresets) -> io::Result<()> {
    write_atomic(path, synths.to_json().to_file_text())
}

/// The kits, once edited.
pub fn kits_path() -> Option<PathBuf> {
    Some(user_dir()?.join(KITS_FILE))
}

/// Samples added, replaced or normalized, by url (they win over the assets').
pub fn samples_dir() -> Option<PathBuf> {
    Some(user_dir()?.join(SAMPLES_FOLDER))
}

/// Where a sample url lives under `dir`: `None` for an absolute url or one
/// going up (`..`), never written.
pub fn sample_path(dir: &Path, url: &str) -> Option<PathBuf> {
    let relative = Path::new(url);
    let safe = relative.components().all(|c| matches!(c, std::path::Component::Normal(_)));
    (safe && !url.is_empty()).then(|| dir.join(relative))
}

/// The saved kits, if there are some, with the kits and samples skipped (to
/// be shown). An unreadable file is an error.
pub fn load_kits(path: &Path) -> Result<Option<KitsRead>, String> {
    load_present(path, |text| json::parse(text).map_err(|e| e.to_string()).and_then(|v| kits_from_json(&v)))
}

/// Write the kits (through a temporary file).
pub fn save_kits(path: &Path, kits: &[Kit]) -> io::Result<()> {
    write_atomic(path, kits_to_json(kits).to_file_text())
}

/// Write `path` through a temporary file next to it (`<name>.tmp`), flushed
/// to the disk and then renamed over it: a crash never leaves it half
/// written. The folder is made if needed. On a failure the temporary file is
/// removed, and the error says if it could not be. A link stays one: the file
/// it leads to is written. A file replaced keeps its rights (Unix).
pub fn write_atomic(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let target = link_target(path)?;
    let access = access_of(&target)?;
    write_through(&target, contents.as_ref(), access)
}

/// The file to write for `path`: where it leads when it is a link. A link
/// that leads nowhere is an error, not a file made in its place.
fn link_target(path: &Path) -> io::Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(found) if found.is_symlink() => path
            .canonicalize()
            .map_err(|e| io::Error::new(e.kind(), format!("a link to a file that cannot be found: {e}"))),
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(path.to_path_buf()),
    }
}

/// The rights to write `path` with: those it has, the system's for a new file.
#[cfg(unix)]
fn access_of(path: &Path) -> io::Result<Access> {
    use std::os::unix::fs::PermissionsExt as _;
    match fs::metadata(path) {
        Ok(found) => Ok(Access::Only(found.permissions().mode())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Access::Shared),
        Err(e) => Err(e),
    }
}

/// Windows: a file takes the rights of its folder.
#[cfg(not(unix))]
#[expect(unused_variables, reason = "the same signature as on Unix, which reads the file")]
fn access_of(path: &Path) -> io::Result<Access> {
    Ok(Access::Shared)
}

/// [`write_atomic`], for a file that only the user may read (a secret, such
/// as the MCP token): `0600` on Unix. On Windows the file takes the rights of
/// its folder; the user data folder, under `%APPDATA%`, is the user's own.
pub fn write_private(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    write_through(path, contents.as_ref(), Access::PRIVATE)
}

/// Who may read a file written by [`write_through`].
#[derive(Clone, Copy, Debug)]
enum Access {
    /// The system's default rights.
    Shared,
    /// Those of these mode bits (Unix), whatever the system's default.
    #[cfg_attr(not(unix), expect(dead_code, reason = "read on Unix only"))]
    Only(u32),
}

impl Access {
    /// Read and write for the user, nothing for the others.
    const PRIVATE: Self = Self::Only(0o600);
}

/// The file [`write_atomic`] writes before it takes the place of `path`:
/// `<path>.tmp`, beside it.
#[must_use]
pub fn temporary_of(path: &Path) -> PathBuf {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    PathBuf::from(temporary)
}

/// What [`write_atomic`] and [`write_private`] do.
fn write_through(path: &Path, contents: &[u8], access: Access) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = temporary_of(path);
    let written = write_synced(&temporary, contents, access).and_then(|()| fs::rename(&temporary, path));
    written.map_err(|error| match fs::remove_file(&temporary) {
        Ok(()) => error,
        Err(cleanup) if cleanup.kind() == io::ErrorKind::NotFound => error,
        Err(cleanup) => io::Error::new(error.kind(), format!("{error} ({} left: {cleanup})", temporary.display())),
    })
}

/// Write `bytes` to a new file at `path`, and wait until they are on the disk.
fn write_synced(path: &Path, bytes: &[u8], access: Access) -> io::Result<()> {
    let mut file = create(path, access)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// An empty file at `path` with the rights `access` asks, from the start:
/// no one can open a private one in between and read it later.
#[cfg(unix)]
fn create(path: &Path, access: Access) -> io::Result<fs::File> {
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
    match access {
        Access::Shared => fs::File::create(path),
        Access::Only(mode) => {
            let file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(mode).open(path)?;
            // A temporary file left behind keeps the rights it had, and the system narrows those of a new one.
            file.set_permissions(fs::Permissions::from_mode(mode))?;
            Ok(file)
        }
    }
}

/// Windows: the file takes the rights of its folder ([`write_private`]).
#[cfg(not(unix))]
#[expect(unused_variables, reason = "the same signature as on Unix, where both are read")]
fn create(path: &Path, access: Access) -> io::Result<fs::File> {
    fs::File::create(path)
}

/// The saved library, if there is one, with what loading it repaired (to be
/// shown). A file that cannot be read or parsed is an error (the caller must
/// not overwrite it), and so is one that is no library at all (`[]`).
pub fn load(path: &Path) -> Result<Option<(Library, LoadReport)>, String> {
    load_library(path, |value| value.as_object().is_some())
}

/// A library file the user chose, as [`load`]: any other JSON file (one
/// without a list of patterns) is an error too, not an empty library.
pub fn load_chosen(path: &Path) -> Result<Option<(Library, LoadReport)>, String> {
    load_library(path, Library::is_project_record)
}

/// The library of the file at `path`, whose JSON `is_library` takes.
fn load_library(
    path: &Path,
    is_library: impl FnOnce(&json::Value) -> bool,
) -> Result<Option<(Library, LoadReport)>, String> {
    load_present(path, |text| {
        let value = json::parse(text).map_err(|e| e.to_string())?;
        if is_library(&value) { Ok(Library::from_json(&value)) } else { Err("not a library file".to_owned()) }
    })
}

/// Write `library` to `path` through a temporary file, so a crash never
/// leaves half a file.
pub fn save(path: &Path, library: &Library) -> io::Result<()> {
    write_atomic(path, library.to_file_text())
}

/// Whether `path` is named as a WAV file.
pub(crate) fn is_wav(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_then_load() {
        let dir = ordrumbox_test_support::scratch_dir("store");
        let path = dir.join("sub").join(FILE_NAME);
        assert_eq!(load(&path), Ok(None));
        let (library, _) = Library::parse(r#"{"bpm":99,"patterns":[{"name":"p"}]}"#).unwrap();
        save(&path, &library).unwrap();
        assert_eq!(load(&path).unwrap().unwrap().0.bpm, 99.0);
        // Neither text that is not JSON nor another JSON file: not saved over.
        for other in ["{", "[]", "null"] {
            fs::write(&path, other).unwrap();
            assert!(load(&path).is_err(), "{other}");
        }
    }

    #[test]
    fn a_write_that_fails_leaves_no_temporary_file() {
        let dir = ordrumbox_test_support::scratch_dir("write-atomic");
        let path = dir.join("library.json");
        // A folder in the way: the rename fails, the file written is cleaned up.
        fs::create_dir_all(&path).unwrap();
        assert!(write_atomic(&path, "{}").is_err());
        assert!(!dir.join("library.json.tmp").exists());
        fs::remove_dir(&path).unwrap();
        write_atomic(&path, "{}").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        assert!(!dir.join("library.json.tmp").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_written_again_keeps_its_link_and_its_rights() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let dir = ordrumbox_test_support::scratch_dir("write-link");
        let (synced, path) = (dir.join("synced").join("mine.json"), dir.join("library.json"));
        write_atomic(&synced, "1").unwrap();
        fs::set_permissions(&synced, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&synced, &path).unwrap();

        write_atomic(&path, "2").unwrap();
        assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&synced).unwrap(), "2");
        assert_eq!(fs::metadata(&synced).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!temporary_of(&synced).exists() && !temporary_of(&path).exists());

        // The file it leads to is gone (a drive unplugged): said, the link kept.
        fs::remove_file(&synced).unwrap();
        assert!(write_atomic(&path, "3").unwrap_err().to_string().starts_with("a link to a file"));
        assert!(fs::symlink_metadata(&path).unwrap().is_symlink() && !synced.exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_private_file_is_the_users_alone() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = ordrumbox_test_support::scratch_dir("write-private");
        let path = dir.join("mcp.json");
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        write_private(&path, "{}").unwrap();
        assert_eq!(mode(&path), 0o600);
        // Written again over a file anyone could read: the new one is private.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        write_private(&path, "{}").unwrap();
        assert_eq!(mode(&path), 0o600);
    }

    #[test]
    fn song_files() {
        assert_eq!(safe_name("My song #1 é"), "My_song__1_é");
        assert_ne!(safe_name("東京"), safe_name("大阪"));
        assert_eq!(safe_name("../a:b"), "___a_b");
        // Cut between two letters, short enough for every system.
        assert_eq!(safe_name(&"京".repeat(100)), "京".repeat(66));
        let dir = ordrumbox_test_support::scratch_dir("store-songs");
        assert!(list_projects(&dir).unwrap().is_empty());
        save_project(&dir.join("b.odbox"), &json::parse(r#"{"name":"b"}"#).unwrap()).unwrap();
        save_project(&dir.join("a.odbox"), &json::parse(r#"{"name":"a"}"#).unwrap()).unwrap();
        fs::write(dir.join("c.json"), "{}").unwrap();
        assert_eq!(list_projects(&dir).unwrap(), [dir.join("a.odbox"), dir.join("b.odbox")]);
    }

    #[test]
    fn a_setting_keeps_the_other_settings() {
        let dir = ordrumbox_test_support::scratch_dir("settings");
        let path = dir.join("settings.json");
        assert_eq!(load_setting(&path, "master"), Ok(None));
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, r#"{"colorScheme":3,"master":{"volume":0.5}}"#).unwrap();
        assert_eq!(load_setting(&path, "master").unwrap().unwrap().to_json(), r#"{"volume":0.5}"#);
        save_setting(&path, "updates", json::Value::from(true)).unwrap();
        assert_eq!(load_setting(&path, "updates"), Ok(Some(json::Value::from(true))));
        assert!(fs::read_to_string(&path).unwrap().contains("\"colorScheme\": 3"));
        let changed = [("updates", json::Value::from(false)), ("binaural", json::Value::from(true))];
        save_settings(&path, changed).unwrap();
        let text = r#"{"colorScheme":3,"master":{"volume":0.5},"updates":false,"binaural":true}"#;
        assert_eq!(json::Value::Object(load_settings(&path).unwrap()).to_json(), text);
        fs::write(&path, "{").unwrap();
        assert!(save_setting(&path, "updates", json::Value::Null).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{");
        assert!(load_settings(&path).is_err(), "a file that does not parse");
        fs::write(&path, "[1]").unwrap();
        assert!(load_settings(&path).is_err(), "a file that is not an object");
    }

    #[test]
    fn sample_paths_stay_inside() {
        let dir = Path::new("/data/samples");
        assert_eq!(sample_path(dir, "real/kick.wav"), Some(dir.join("real").join("kick.wav")));
        assert_eq!(sample_path(dir, "../x.wav"), None);
        assert_eq!(sample_path(dir, "/etc/x.wav"), None);
        assert_eq!(sample_path(dir, ""), None);
    }

    #[test]
    fn the_folder_chosen_is_noted_in_the_default_one() {
        let default = ordrumbox_test_support::scratch_dir("location");
        let chosen = default.join("elsewhere");
        fs::create_dir_all(&chosen).unwrap();
        assert_eq!(chosen_dir_in(&default), Ok(None));
        choose_dir_in(&default, &chosen).unwrap();
        assert_eq!(chosen_dir_in(&default), Ok(Some(chosen.clone())));
        // A folder gone (a drive unplugged) is not made again: an error.
        fs::remove_dir(&chosen).unwrap();
        assert!(chosen_dir_in(&default).unwrap_err().contains("not found"));
        // Back to the default: the note goes.
        choose_dir_in(&default, &default).unwrap();
        assert!(!default.join(LOCATION_FILE).exists());
        assert_eq!(chosen_dir_in(&default), Ok(None));
        fs::write(default.join(LOCATION_FILE), "{").unwrap();
        assert!(chosen_dir_in(&default).is_err());
    }
}

#[cfg(test)]
mod files_tests;
