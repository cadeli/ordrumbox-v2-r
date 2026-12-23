//! The user's own files through the menus: backed up, reset, restored, the
//! folder changed; and the update check that notes its date beside them.
//!
//! These read and write the user data folder itself, which the system's
//! variables name: each test runs again in a process of its own, whose
//! variables name a scratch folder ([`in_own_user_folder`]).

use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::{env, fs, iter};

use super::super::{LibrarySource, OverlayKey, Session, no_output};
use crate::menu::Command;
use crate::picker::Outcome;
use crate::waker::Waker;
use crate::{store, user_data};
use ordrumbox_test_support::scratch_dir;

/// Set in the process of a test's own: the folder it lives in.
const OWN_HOME: &str = "ORDRUMBOX_TEST_HOME";

/// Run `test`, the test called `name` in this module, where the default user
/// data folder is a new one, inside the folder `test` is given: in a process
/// of its own, as a variable cannot be set safely in one that runs threads.
fn in_own_user_folder(name: &str, test: impl FnOnce(&Path)) {
    if let Some(home) = env::var_os(OWN_HOME).map(PathBuf::from) {
        let folder = store::default_dir().unwrap();
        assert!(folder.starts_with(&home), "{} would be the user's own", folder.display());
        test(&home);
        return;
    }
    let home = scratch_dir(&format!("home-{name}"));
    let module = module_path!().split_once("::").unwrap().1;
    let path = env::var_os("PATH").unwrap_or_default();
    let output = Process::new(env::current_exe().unwrap())
        .args([&format!("{module}::{name}"), "--exact", "--nocapture"])
        .envs(["HOME", "APPDATA", "XDG_DATA_HOME", OWN_HOME].map(|variable| (variable, &*home)))
        .env_remove(store::ENV_VAR)
        // Programs are looked for in that folder first: a test may put its own there.
        .env("PATH", env::join_paths(iter::once(home.to_path_buf()).chain(env::split_paths(&path))).unwrap())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{said}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The app started on the user's files.
fn start() -> Session {
    Session::load(Box::new(no_output), LibrarySource::UserFile)
}

/// The app started, the pattern shown named `name` and saved, as the app does on quit.
fn start_with_pattern(name: &str) -> Session {
    let mut s = start();
    rename(&mut s, name);
    s
}

fn rename(s: &mut Session, name: &str) {
    s.editor.rename_pattern(s.pattern_index, name).unwrap();
    s.edited();
    s.write_pending();
}

fn shown_pattern(s: &Session) -> &str {
    s.pattern().and_then(|p| p.name.as_deref()).unwrap_or_default()
}

/// The user's yes to the notice open: the other button, then ENTER.
fn say_yes(s: &mut Session) {
    assert!(s.notice_confirm_open(), "nothing asked: {}", s.message);
    s.overlay_key(OverlayKey::Move(1));
    s.overlay_key(OverlayKey::Enter);
}

/// `command` of the menus, and folder `dir` picked for it.
fn run_picking(s: &mut Session, command: Command, dir: &Path) {
    s.run(command);
    s.picker_outcome(Outcome::Picked(dir.to_path_buf()));
}

/// The only folder in `dir`.
fn only_folder(dir: &Path) -> PathBuf {
    let folders: Vec<PathBuf> = fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()).collect();
    assert_eq!(folders.len(), 1, "{folders:?}");
    folders[0].clone()
}

#[test]
fn a_factory_reset_starts_afresh_and_a_restore_brings_the_work_back() {
    in_own_user_folder("a_factory_reset_starts_afresh_and_a_restore_brings_the_work_back", |_| {
        let folder = store::default_dir().unwrap();
        let mut s = start_with_pattern("mine");
        s.set_master_value("volume", 0.5);
        s.write_pending();
        let volume = |s: &Session| crate::master::SECTION.get(&s.output_panel.master(), "volume");
        let saved = fs::read(folder.join(store::FILE_NAME)).unwrap();

        // ENTER alone keeps everything.
        s.run(Command::FactoryReset);
        s.overlay_key(OverlayKey::Enter);
        assert_eq!(shown_pattern(&s), "mine");
        assert_eq!(fs::read(folder.join(store::FILE_NAME)).unwrap(), saved);

        s.run(Command::FactoryReset);
        say_yes(&mut s);
        assert!(s.message.starts_with("factory settings restored ("), "{}", s.message);
        assert_ne!(shown_pattern(&s), "mine");
        assert_ne!(volume(&s), 0.5);
        assert!(user_data::present(&folder).is_empty(), "a first start again");
        let moved = only_folder(&folder.join(user_data::BACKUPS_DIR));
        assert_eq!(fs::read(moved.join(store::FILE_NAME)).unwrap(), saved, "nothing is lost");

        // Work done since, then the files from before the reset restored.
        rename(&mut s, "since");
        run_picking(&mut s, Command::RestoreUserData, &moved);
        say_yes(&mut s);
        assert!(s.message.starts_with("restored from "), "{}", s.message);
        assert_eq!((shown_pattern(&s), volume(&s)), ("mine", 0.5));
        // The work since is kept aside too, and the next start finds what was restored.
        let aside: Vec<String> = fs::read_dir(folder.join(user_data::BACKUPS_DIR))
            .unwrap()
            .map(|entry| fs::read_to_string(entry.unwrap().path().join(store::FILE_NAME)).unwrap())
            .collect();
        assert_eq!(aside.iter().filter(|text| text.contains("\"since\"")).count(), 1);
        assert_eq!(shown_pattern(&start()), "mine");
    });
}

#[test]
fn a_backup_holds_the_last_edits_and_is_restored() {
    in_own_user_folder("a_backup_holds_the_last_edits_and_is_restored", |home| {
        let mut s = start_with_pattern("mine");
        // An edit the autosave has not written yet.
        s.editor.rename_pattern(s.pattern_index, "last edit").unwrap();
        s.edited();
        let backups = home.join("elsewhere");
        fs::create_dir_all(&backups).unwrap();
        run_picking(&mut s, Command::BackUpUserData, &backups);
        assert!(s.message.starts_with("user data backed up to "), "{}", s.message);

        rename(&mut s, "worse");
        run_picking(&mut s, Command::RestoreUserData, &only_folder(&backups));
        say_yes(&mut s);
        assert_eq!(shown_pattern(&s), "last edit", "{}", s.message);
    });
}

#[test]
fn another_user_folder_takes_the_files_and_every_later_edit() {
    in_own_user_folder("another_user_folder_takes_the_files_and_every_later_edit", |home| {
        let default = store::default_dir().unwrap();
        let other = home.join("other");
        fs::create_dir_all(&other).unwrap();
        let mut s = start_with_pattern("mine");
        s.start_mcp(Waker::new(|| {}));

        run_picking(&mut s, Command::ChangeUserFolder, &other);
        say_yes(&mut s);
        assert!(s.message.contains("(copied: library.json"), "{}", s.message);
        assert_eq!(shown_pattern(&s), "mine");
        let endpoint = |dir: &Path| fs::read(dir.join("mcp.json")).unwrap();
        assert_eq!(endpoint(&other), endpoint(&default), "an MCP client finds the app from the new folder");

        // Edits go to the new folder, found again at the next start; the old one is left as it was.
        rename(&mut s, "in the other");
        let library = |dir: &Path| fs::read_to_string(dir.join(store::FILE_NAME)).unwrap();
        assert!(library(&other).contains("\"in the other\""));
        assert!(library(&default).contains("\"mine\"") && !library(&default).contains("\"in the other\""));
        let mut s = start();
        assert_eq!(shown_pattern(&s), "in the other");

        // Back to the default folder: its own files are used, not written over.
        s.run(Command::DefaultUserFolder);
        say_yes(&mut s);
        assert!(s.message.ends_with("(its own files)"), "{}", s.message);
        assert_eq!(shown_pattern(&s), "mine");
        s.run(Command::DefaultUserFolder);
        assert!(s.message.ends_with("is already the user data folder"), "{}", s.message);

        // A folder chosen that is gone: said, and nothing is written in its place.
        run_picking(&mut s, Command::ChangeUserFolder, &other);
        say_yes(&mut s);
        fs::remove_dir_all(&other).unwrap();
        let s = start();
        assert!(s.status.iter().any(|line| line.contains("not found (chosen in the app")), "{:?}", s.status);
        assert!(!other.exists());
    });
}

/// GitHub is not asked: the `curl` found is a script that answers for it.
#[cfg(unix)]
#[test]
fn a_newer_release_is_told_at_start_once_a_day_and_from_help() {
    use std::os::unix::fs::PermissionsExt as _;

    /// `curl` of `folder` answers `body` with HTTP status `status`.
    fn answer(folder: &Path, body: &str, status: u32) {
        let curl = folder.join("curl");
        fs::write(&curl, format!("#!/bin/sh\nprintf '%s\\nHTTP status {status}' '{body}'\n")).unwrap();
        fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Wait for the check under way; whether there is something to show.
    fn finish(s: &mut Session) -> bool {
        let started = std::time::Instant::now();
        while s.updates.is_checking() {
            if s.poll_updates() {
                return true;
            }
            assert!(started.elapsed().as_secs() < 20, "the check does not end");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }

    in_own_user_folder("a_newer_release_is_told_at_start_once_a_day_and_from_help", |home| {
        // `in_own_user_folder` puts this folder first on the PATH.
        let newer =
            r#"{"tag_name":"v999.0.0","html_url":"https://github.com/cadeli/ordrumbox-v2-r/releases/tag/v999.0.0"}"#;
        answer(home, newer, 200);
        let mut s = start();
        s.start_updates(Waker::new(|| {}));
        assert!(finish(&mut s));
        assert!(s.status.iter().any(|line| line.contains("v999.0.0 is available")), "{:?}", s.status);
        assert!(s.updates.newer_release().is_some(), "Help > Download has its page");

        // Started again the same day: not asked. From Help: always asked, and answered.
        let mut s = start();
        s.start_updates(Waker::new(|| {}));
        assert!(!s.updates.is_checking());
        let current = newer.replace("v999.0.0", concat!("v", env!("CARGO_PKG_VERSION")));
        for (body, status, told) in [
            (current.as_str(), 200, "is up to date"),
            ("", 404, "no release published yet"),
            ("", 500, "GitHub answered HTTP 500"),
        ] {
            answer(home, body, status);
            s.run(Command::CheckUpdates);
            assert_eq!(s.message, "checking for updates...");
            assert!(finish(&mut s));
            assert!(s.message.contains(told), "{}", s.message);
        }
        assert!(s.updates.newer_release().is_none());
        s.run(Command::DownloadPage);
        assert_eq!(s.message, "no newer version found: Help > Check for updates");
    });
}
