//! The user data folder as a whole: shown by the system, its files backed up
//! to a folder of their own and restored from one, moved aside before a
//! factory reset or a restore, copied to another folder chosen in the app.
//!
//! The user's work is [`FILES`] and [`FOLDERS`]. The rest of the folder is
//! not: `mcp.json` is the running app's address, `exports/` what the app
//! wrote out, `backups/` the files moved aside.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

use crate::store;

/// The files of the user's work, in the user data folder.
pub const FILES: [&str; 5] =
    [store::FILE_NAME, store::KITS_FILE, store::SETTINGS_FILE, store::SYNTHS_FILE, store::OLD_SYNTHS_FILE];
/// The folders of the user's work, in the user data folder.
pub const FOLDERS: [&str; 2] = ["samples", "songs"];
/// Where, in the user data folder, the files moved aside go.
pub const BACKUPS_DIR: &str = "backups";
/// The start of the name of a backup's folder.
const BACKUP_PREFIX: &str = "orDrumbox-backup-";

/// Folder `dir` shown by the system (the Finder, the Explorer), made first
/// when the app has written nothing to it yet.
pub fn open(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    crate::process::open_with_system(dir)
}

/// The user's files found in `dir`, by name (a folder's ends in `/`).
pub fn present(dir: &Path) -> Vec<String> {
    let files = FILES.iter().filter(|name| dir.join(name).is_file()).map(|name| (*name).to_owned());
    let folders = FOLDERS.iter().filter(|name| dir.join(name).is_dir()).map(|name| format!("{name}/"));
    files.chain(folders).collect()
}

/// Copy the user's files of `from` into `to` (made if needed), over the
/// ones of the same name; their names. A `to` inside one of the folders
/// copied is refused before anything is copied: it would copy itself. A copy
/// that fails half way takes away what it put in `to`: some of the files
/// there would pass for all of them.
pub fn copy_files(from: &Path, to: &Path) -> io::Result<Vec<String>> {
    let names = present(from);
    if let Some(folder) = folder_holding(from, to)? {
        let message = format!("{} is inside {}, which is copied", to.display(), folder.display());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    let mut added = Vec::new();
    for name in &names {
        let name = name.trim_end_matches('/');
        let target = to.join(name);
        // A link that leads nowhere is there too: the user's, not the copy's.
        if fs::symlink_metadata(&target).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
            added.push(target.clone());
        }
        if let Err(e) = copy(&from.join(name), &target, &mut Vec::new()) {
            return Err(io::Error::new(e.kind(), format!("{e}{}", take_away(&added))));
        }
    }
    Ok(names)
}

/// The folder of the user's work of `dir` that `path` is in, links resolved.
fn folder_holding(dir: &Path, path: &Path) -> io::Result<Option<PathBuf>> {
    let path = resolved(path)?;
    for folder in FOLDERS.iter().map(|name| dir.join(name)).filter(|folder| folder.is_dir()) {
        let folder = folder.canonicalize()?;
        if path.starts_with(&folder) {
            return Ok(Some(folder));
        }
    }
    Ok(None)
}

/// Remove `paths`, files or folders a copy that failed has made; what a
/// message adds for those that could not be.
fn take_away(paths: &[PathBuf]) -> String {
    let left: Vec<String> = paths
        .iter()
        .filter_map(|path| {
            let removed = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
            match removed {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Some(store::failed_at(path, e)),
                _ => None,
            }
        })
        .collect();
    if left.is_empty() { String::new() } else { format!(" (left half copied: {})", left.join(", ")) }
}

/// Copy file or folder `from` to `to`, folders with everything inside.
/// `copying` holds the folders being copied, resolved, from the top down: a
/// link that leads back to one of them is an error, not a copy without end.
fn copy(from: &Path, to: &Path, copying: &mut Vec<PathBuf>) -> io::Result<()> {
    if !from.is_dir() {
        return store::write_atomic(to, fs::read(from)?);
    }
    let folder = from.canonicalize()?;
    if copying.contains(&folder) {
        let message = format!("{}: a link back to {}, which is being copied", from.display(), folder.display());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    copying.push(folder);
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        copy(&entry.path(), &to.join(entry.file_name()), copying)?;
    }
    copying.pop();
    Ok(())
}

/// `path` with links and `..` resolved, as far as it exists: the part that
/// does not exist yet is added as written.
fn resolved(path: &Path) -> io::Result<PathBuf> {
    let mut existing = path;
    let mut missing = Vec::new();
    loop {
        match existing.canonicalize() {
            Ok(found) => return Ok(missing.iter().rev().fold(found, |path, part| path.join(part))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(io::Error::new(e.kind(), format!("{}: {e}", existing.display()))),
        }
        let (Some(parent), Some(name)) = (existing.parent(), existing.file_name()) else {
            return Ok(path.to_path_buf());
        };
        missing.push(name);
        existing = parent;
    }
}

/// Back the user's files of `dir` up to folder `to`, which must not exist
/// yet; their names. Nothing to back up is an error, and no folder is made;
/// nor is one left by a copy that fails.
pub fn back_up(dir: &Path, to: &Path) -> io::Result<Vec<String>> {
    if present(dir).is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("no user files in {}", dir.display())));
    }
    if to.exists() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} already exists", to.display())));
    }
    copy_files(dir, to).map_err(|e| match fs::remove_dir(to) {
        Ok(()) => e,
        Err(left) if left.kind() == io::ErrorKind::NotFound => e,
        Err(left) => io::Error::new(e.kind(), format!("{e} ({} left: {left})", to.display())),
    })
}

/// The name of the folder of a backup made at `stamp`.
pub fn backup_name(stamp: &str) -> String {
    format!("{BACKUP_PREFIX}{stamp}")
}

/// The user's files moved aside: the folder they are in now, and their names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedAside {
    pub folder: PathBuf,
    pub names: Vec<String>,
}

/// Move the user's files of `dir` to `backups/<stamp>-<why>` in `dir`
/// (another name if that one is taken): the app then starts as at the
/// first start, and nothing is lost. `None` when there were none.
pub fn move_aside(dir: &Path, stamp: &str, why: &str) -> io::Result<Option<MovedAside>> {
    let names = present(dir);
    if names.is_empty() {
        return Ok(None);
    }
    let backups = dir.join(BACKUPS_DIR);
    let mut folder = backups.join(format!("{stamp}-{why}"));
    let mut n = 2;
    while folder.exists() {
        folder = backups.join(format!("{stamp}-{why}-{n}"));
        n += 1;
    }
    fs::create_dir_all(&folder)?;
    for (moved, name) in names.iter().enumerate() {
        let name = name.trim_end_matches('/');
        // Inside the same folder: a rename, never a copy.
        if let Err(e) = fs::rename(dir.join(name), folder.join(name)) {
            let undone = move_back(dir, &folder, &names[..moved]);
            return Err(io::Error::new(e.kind(), format!("{}: {e}{undone}", dir.join(name).display())));
        }
    }
    Ok(Some(MovedAside { folder, names }))
}

/// Files `names` moved from `dir` to `folder` put back, after a move that
/// failed half way or a restore that failed; what a message adds for where the files are.
fn move_back(dir: &Path, folder: &Path, names: &[String]) -> String {
    let left: Vec<String> = names
        .iter()
        .map(|name| name.trim_end_matches('/'))
        .filter_map(|name| fs::rename(folder.join(name), dir.join(name)).err().map(|e| format!("{name}: {e}")))
        .collect();
    if !left.is_empty() {
        return format!(" (still in {}: {})", folder.display(), left.join(", "));
    }
    match fs::remove_dir(folder) {
        Ok(()) => " (nothing moved)".to_owned(),
        Err(e) => format!(" (nothing moved; empty folder {} left: {e})", folder.display()),
    }
}

/// What a restore did: the files that were there, moved aside, and the names restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    pub aside: Option<MovedAside>,
    pub names: Vec<String>,
}

/// Put the user's files of `backup` in the place of those of `dir`, which
/// are moved aside first ([`move_aside`], `before-restore`), and put back
/// when the copy fails. A folder without user files, `dir` itself, or a
/// folder that would be moved aside with them, is refused and nothing is moved.
pub fn restore(backup: &Path, dir: &Path, stamp: &str) -> Result<Restored, String> {
    if store::same_folder(backup, dir) {
        return Err("this is the user data folder itself, not a backup".into());
    }
    if present(backup).is_empty() {
        return Err(format!("no orDrumbox user files in {}", backup.display()));
    }
    if let Some(folder) = folder_holding(dir, backup).map_err(|e| e.to_string())? {
        return Err(format!(
            "{} is inside {}, which the restore replaces: move the backup elsewhere first",
            backup.display(),
            folder.display()
        ));
    }
    let aside = move_aside(dir, stamp, "before-restore").map_err(|e| format!("{}: {e}", dir.display()))?;
    let names = copy_files(backup, dir).map_err(|e| match &aside {
        Some(aside) => format!("{e}{}", move_back(dir, &aside.folder, &aside.names)),
        None => e.to_string(),
    })?;
    Ok(Restored { aside, names })
}

/// Now, as [`stamp`] writes it.
pub fn now_stamp() -> String {
    stamp(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

/// `secs` after 1970-01-01 UTC as `YYYYMMDD-HHMMSS` (UTC): names that sort by date.
pub fn stamp(secs: u64) -> String {
    let (days, time) = (secs / 86_400, secs % 86_400);
    let (year, month, day) = civil_date(days as i64);
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}", time / 3600, time / 60 % 60, time % 60)
}

/// The date `days` after 1970-01-01 (proleptic Gregorian calendar).
fn civil_date(days: i64) -> (i64, u32, u32) {
    // Howard Hinnant's `civil_from_days`: eras of 400 years from 0000-03-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_test_support::{ScratchDir, scratch_dir};

    /// A user data folder with every kind of file, and what is not the user's work.
    fn user_folder(name: &str) -> ScratchDir {
        let dir = scratch_dir(&format!("user-data-{name}"));
        fs::create_dir_all(dir.join("samples").join("imported").join("a")).unwrap();
        fs::create_dir_all(dir.join("songs")).unwrap();
        fs::create_dir_all(dir.join("exports")).unwrap();
        fs::write(dir.join("library.json"), "{\"mine\":1}").unwrap();
        fs::write(dir.join("kits.json"), "[]").unwrap();
        fs::write(dir.join("settings.json"), "{}").unwrap();
        fs::write(dir.join("generated_sounds.json"), "{}").unwrap();
        fs::write(dir.join("mcp.json"), "{}").unwrap();
        fs::write(dir.join("samples").join("imported").join("a").join("kick.wav"), "wav").unwrap();
        fs::write(dir.join("songs").join("a.odbox"), "{}").unwrap();
        fs::write(dir.join("exports").join("e.wav"), "e").unwrap();
        dir
    }

    #[test]
    fn stamps_are_utc_dates_that_sort() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(951_782_400), "20000229-000000");
        assert_eq!(stamp(1_793_884_505), "20261105-131505");
        assert_eq!(stamp(4_107_542_399), "21000228-235959");
        assert!(stamp(1_000_000_000) < stamp(1_000_000_001));
    }

    #[test]
    fn a_backup_holds_the_users_work_and_nothing_else() {
        let dir = user_folder("backup");
        let to = dir.join("out").join(backup_name("20261105-115505"));
        let names = back_up(&dir, &to).unwrap();
        assert_eq!(
            names,
            ["library.json", "kits.json", "settings.json", "generated_sounds.json", "samples/", "songs/"]
        );
        assert_eq!(fs::read_to_string(to.join("library.json")).unwrap(), "{\"mine\":1}");
        assert_eq!(fs::read_to_string(to.join("samples/imported/a/kick.wav")).unwrap(), "wav");
        assert!(to.join("songs").join("a.odbox").is_file());
        assert!(!to.join("mcp.json").exists() && !to.join("exports").exists());
        // The folder is left as it was.
        assert_eq!(present(&dir), names);
        // Never over another backup, never an empty one.
        assert_eq!(back_up(&dir, &to).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        let empty = scratch_dir("user-data-backup-empty");
        assert_eq!(back_up(&empty, &empty.join("b")).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(!empty.join("b").exists());
    }

    #[test]
    fn files_moved_aside_are_kept_in_backups() {
        let dir = user_folder("aside");
        let aside = move_aside(&dir, "20261105-115505", "reset").unwrap().unwrap();
        assert_eq!(aside.folder, dir.join("backups").join("20261105-115505-reset"));
        assert_eq!(aside.names.len(), 6);
        assert!(present(&dir).is_empty());
        assert_eq!(present(&aside.folder), aside.names);
        // What is not the user's work stays.
        assert!(dir.join("exports").join("e.wav").is_file() && dir.join("mcp.json").is_file());
        // Nothing left: nothing moved. Another the same second: a name of its own.
        assert_eq!(move_aside(&dir, "20261105-115505", "reset").unwrap(), None);
        fs::write(dir.join("kits.json"), "[]").unwrap();
        let again = move_aside(&dir, "20261105-115505", "reset").unwrap().unwrap();
        assert_eq!(again.folder, dir.join("backups").join("20261105-115505-reset-2"));
    }

    #[test]
    fn a_move_aside_stopped_half_way_puts_back_what_it_moved_or_says_where() {
        let dir = user_folder("aside-half");
        let folder = dir.join("backups").join("x");
        fs::create_dir_all(&folder).unwrap();
        for name in ["library.json", "kits.json"] {
            fs::rename(dir.join(name), folder.join(name)).unwrap();
        }
        let moved = ["library.json".to_owned(), "kits.json".to_owned()];
        assert_eq!(move_back(&dir, &folder, &moved), " (nothing moved)");
        assert!(dir.join("library.json").is_file() && !folder.exists());

        // One that cannot go back (a folder in its place): where it is is said.
        fs::create_dir_all(&folder).unwrap();
        fs::rename(dir.join("kits.json"), folder.join("kits.json")).unwrap();
        fs::create_dir_all(dir.join("kits.json").join("in the way")).unwrap();
        let message = move_back(&dir, &folder, &moved[1..]);
        assert!(message.starts_with(&format!(" (still in {}: kits.json: ", folder.display())), "{message}");
        assert!(folder.join("kits.json").is_file());
    }

    #[test]
    fn a_restore_puts_the_backup_in_place_and_keeps_what_was_there() {
        let dir = user_folder("restore");
        let backup = scratch_dir("user-data-restore-backup");
        fs::write(backup.join("library.json"), "{\"backup\":1}").unwrap();
        fs::create_dir_all(backup.join("songs")).unwrap();
        fs::write(backup.join("songs").join("b.odbox"), "{}").unwrap();

        let restored = restore(&backup, &dir, "20261105-115505").unwrap();
        assert_eq!(restored.names, ["library.json", "songs/"]);
        assert_eq!(fs::read_to_string(dir.join("library.json")).unwrap(), "{\"backup\":1}");
        assert!(dir.join("songs").join("b.odbox").is_file() && !dir.join("songs").join("a.odbox").exists());
        // Only what the backup holds: the kits it has not are the shipped ones again.
        assert!(!dir.join("kits.json").exists());
        let aside = restored.aside.unwrap();
        assert_eq!(aside.folder, dir.join("backups").join("20261105-115505-before-restore"));
        assert_eq!(fs::read_to_string(aside.folder.join("library.json")).unwrap(), "{\"mine\":1}");

        // Not a backup, or the folder itself: refused, nothing moved.
        let empty = scratch_dir("user-data-restore-empty");
        assert!(restore(&empty, &dir, "x").unwrap_err().starts_with("no orDrumbox user files"));
        assert!(restore(&dir, &dir, "x").is_err());
        assert_eq!(fs::read_to_string(dir.join("library.json")).unwrap(), "{\"backup\":1}");
    }

    #[test]
    fn a_copy_into_a_folder_it_copies_is_refused() {
        let dir = user_folder("copy-inside");
        let inside = dir.join("songs").join("backup");
        assert_eq!(back_up(&dir, &inside).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert!(!inside.exists());
        // Next to the folders copied, in the user data folder itself, is fine.
        assert_eq!(back_up(&dir, &dir.join("my-backup")).unwrap().len(), 6);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_back_to_a_folder_being_copied_is_an_error() {
        let dir = user_folder("copy-loop");
        std::os::unix::fs::symlink(&*dir, dir.join("samples").join("loop")).unwrap();
        let out = scratch_dir("user-data-copy-loop-to");
        let to = out.join("b");
        let error = back_up(&dir, &to).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{error}");
        assert!(!to.exists(), "no half backup is left");

        // Copied to a folder that is there: it holds none of the files, so none seems used already.
        fs::write(out.join("notes.txt"), "mine").unwrap();
        copy_files(&dir, &out).unwrap_err();
        assert!(present(&out).is_empty());
        assert!(out.join("notes.txt").is_file());

        // Restored: the files moved aside come back.
        let mine = user_folder("restore-loop");
        let error = restore(&dir, &mine, "x").unwrap_err();
        assert!(error.ends_with(" (nothing moved)"), "{error}");
        assert_eq!(present(&mine).len(), 6);
        assert!(mine.join("samples/imported/a/kick.wav").is_file() && !mine.join("backups/x-before-restore").exists());
    }

    #[test]
    fn a_backup_kept_among_the_files_it_replaces_is_refused() {
        let dir = user_folder("restore-inside");
        let backup = dir.join("songs").join("my-backup");
        fs::create_dir_all(&backup).unwrap();
        fs::write(backup.join("library.json"), "{\"backup\":1}").unwrap();
        assert!(restore(&backup, &dir, "x").unwrap_err().contains("move the backup elsewhere first"));
        assert_eq!(present(&dir).len(), 6);
        assert!(!dir.join("backups").exists());
    }

    #[test]
    fn copied_files_replace_those_of_the_same_name_only() {
        let from = user_folder("copy-from");
        let to = scratch_dir("user-data-copy-to");
        fs::write(to.join("kits.json"), "old").unwrap();
        fs::write(to.join("notes.txt"), "mine").unwrap();
        assert_eq!(copy_files(&from, &to).unwrap().len(), 6);
        assert_eq!(fs::read_to_string(to.join("kits.json")).unwrap(), "[]");
        assert_eq!(fs::read_to_string(to.join("notes.txt")).unwrap(), "mine");
        assert!(store::same_folder(&to, &to.join(".")));
        assert!(!store::same_folder(&to, &from));
    }
}
