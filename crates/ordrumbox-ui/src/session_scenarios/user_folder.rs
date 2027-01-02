//! The user's own files through the menus: backed up, reset, restored, the
//! folder changed; and the update check that notes its date beside them.
//!
//! These read and write the user data folder itself, which the system's
//! variables name: each test runs again in a process of its own, whose
//! variables name a scratch folder ([`in_own_user_folder`]).

use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::sync::{Arc, Mutex, Weak};
use std::{env, fs, iter};

use super::super::{LibrarySource, Session, no_output};
use crate::audio_output::{AudioOutput, StartOutput};
use crate::command::Command;
use crate::overlay_key::OverlayKey;
use crate::panel::Step;
use crate::picker::Outcome;
use ordrumbox_engine::{Controller, SampleBank};
use ordrumbox_system::Waker;
use ordrumbox_system::{single_instance, store, user_data};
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
    s.write_pending().unwrap();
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
        s.write_pending().unwrap();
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
        assert!(s.take_midi_change(), "the ports the settings restored choose are opened");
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
        drop(s);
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
        drop(s);
        fs::remove_dir_all(&other).unwrap();
        let s = start();
        assert!(s.status.iter().any(|line| line.contains("not found (chosen in the app")), "{:?}", s.status);
        assert!(!other.exists());
    });
}

#[test]
fn a_folder_another_window_uses_is_refused_and_the_one_chosen_is_held() {
    in_own_user_folder("a_folder_another_window_uses_is_refused_and_the_one_chosen_is_held", |home| {
        let other = home.join("other");
        fs::create_dir_all(&other).unwrap();
        let mut s = start_with_pattern("mine");
        let window = single_instance::claim_folder(&other).unwrap();
        run_picking(&mut s, Command::ChangeUserFolder, &other);
        say_yes(&mut s);
        assert!(s.message.starts_with("folder not changed: another orDrumbox uses "), "{}", s.message);
        assert!(user_data::present(&other).is_empty());
        assert_eq!(store::user_dir(), store::default_dir());

        // That window closed: the folder is this one's, until it ends.
        drop(window);
        run_picking(&mut s, Command::ChangeUserFolder, &other);
        say_yes(&mut s);
        assert_eq!(store::user_dir().as_deref(), Some(&*other), "{}", s.message);
        assert!(single_instance::claim_folder(&other).is_err());
        drop(s);
        assert!(single_instance::claim_folder(&other).is_ok());
    });
}

#[test]
fn edits_that_cannot_be_written_stop_what_would_lose_them() {
    in_own_user_folder("edits_that_cannot_be_written_stop_what_would_lose_them", |home| {
        let folder = store::default_dir().unwrap();
        let library = folder.join(store::FILE_NAME);
        let backups = home.join("elsewhere");
        fs::create_dir_all(&backups).unwrap();
        let mut s = start_with_pattern("mine");
        run_picking(&mut s, Command::BackUpUserData, &backups);
        let backup = only_folder(&backups);

        // A folder in the place of the library file: it cannot be written.
        fs::remove_file(&library).unwrap();
        fs::create_dir(&library).unwrap();
        s.editor.rename_pattern(s.pattern_index, "last edit").unwrap();
        s.edited();
        s.restore_user_data_now(&backup);
        assert!(s.message.starts_with("not restored: library not saved: "), "{}", s.message);
        s.change_user_folder_now(&home.join("other"));
        assert!(s.message.starts_with("folder not changed: library not saved: "), "{}", s.message);
        s.back_up_user_data(&backups.join("again"));
        assert!(s.message.starts_with("not backed up: library not saved: "), "{}", s.message);
        s.factory_reset();
        assert!(s.message.starts_with("factory reset not done: library not saved: "), "{}", s.message);
        assert_eq!(shown_pattern(&s), "last edit");
        assert!(!home.join("other").exists() && !folder.join(user_data::BACKUPS_DIR).exists());

        // A library that cannot be read: its session's edits are in no file, which the notice says.
        fs::remove_dir(&library).unwrap();
        fs::write(&library, "{").unwrap();
        let mut s = start();
        let warned = |s: &Session| s.notice_choice().unwrap().lines.iter().any(|line| line.contains("will be lost"));
        run_picking(&mut s, Command::RestoreUserData, &backup);
        assert!(!warned(&s), "nothing edited yet");
        s.overlay_key(OverlayKey::Escape);
        s.editor.rename_pattern(s.pattern_index, "in memory").unwrap();
        s.edited();
        s.run(Command::FactoryReset);
        assert!(warned(&s));
        s.overlay_key(OverlayKey::Escape);
        run_picking(&mut s, Command::RestoreUserData, &backup);
        assert!(warned(&s));
        say_yes(&mut s);
        assert_eq!(shown_pattern(&s), "mine", "{}", s.message);
    });
}

#[test]
fn another_sound_output_never_costs_the_last_edits() {
    in_own_user_folder("another_sound_output_never_costs_the_last_edits", |_| {
        let library = store::default_dir().unwrap().join(store::FILE_NAME);
        let choose_output = |s: &mut Session, step: Step| {
            s.offer_devices(|| Ok(vec!["Speakers".into(), "Headphones".into()]));
            s.run(Command::Preferences);
            s.overlay_key(OverlayKey::Side(step));
            // Past the colour scheme, the text size, the toasts and Cancel, to OK.
            s.overlay_key(OverlayKey::Move(5));
            s.overlay_key(OverlayKey::Enter);
        };
        let mut s = start_with_pattern("mine");
        fs::remove_file(&library).unwrap();
        fs::create_dir(&library).unwrap();
        s.editor.rename_pattern(s.pattern_index, "last edit").unwrap();
        s.edited();
        choose_output(&mut s, Step::Next);
        assert!(s.message.contains(" from the next start (library not saved: "), "{}", s.message);
        assert_eq!(shown_pattern(&s), "last edit");

        // Once it can be written, the session is loaded again with the edit in it.
        fs::remove_dir(&library).unwrap();
        choose_output(&mut s, Step::Next);
        assert!(s.message.starts_with("audio output: "), "{}", s.message);
        assert!(!s.message.contains("next start"), "{}", s.message);
        assert_eq!((shown_pattern(&s), s.editor.revision()), ("last edit", 0), "loaded again");

        // Edits that no file holds: the output waits for the next start too.
        fs::write(&library, "{").unwrap();
        let mut s = start();
        s.editor.rename_pattern(s.pattern_index, "in memory").unwrap();
        s.edited();
        choose_output(&mut s, Step::Previous);
        assert!(s.message.contains("your edits are in no file"), "{}", s.message);
        assert_eq!(shown_pattern(&s), "in memory");
    });
}

#[test]
fn toasts_turned_off_stay_off_at_the_next_start() {
    in_own_user_folder("toasts_turned_off_stay_off_at_the_next_start", |_| {
        let mut s = start();
        assert!(!s.flash.is_hidden);
        s.run(Command::Preferences);
        // The toasts, past the colour scheme and the text size; then past Cancel, to OK.
        s.overlay_key(OverlayKey::Move(2));
        s.overlay_key(OverlayKey::Side(Step::Previous));
        s.overlay_key(OverlayKey::Move(2));
        s.overlay_key(OverlayKey::Enter);
        assert_eq!((s.message(), s.flash.is_hidden), ("preferences kept", true));

        let mut s = start();
        assert!(s.flash.is_hidden, "kept by Preferences");
        s.run(Command::ToggleToasts);
        assert_eq!(s.message(), "toasts on");
        assert!(!start().flash.is_hidden, "kept by View > Toasts");

        set_setting("toasts", "3");
        let s = start();
        assert!(!s.flash.is_hidden);
        let told = "settings.json: toasts: 3 is not true or false, toasts shown";
        assert!(s.status.iter().any(|line| line == told), "{:?}", s.status);
    });
}

#[test]
fn preferences_kept_as_they_are_try_the_midi_ports_again() {
    in_own_user_folder("preferences_kept_as_they_are_try_the_midi_ports_again", |_| {
        let mut s = start();
        s.offer_midi_outputs(|| Ok(vec!["Synth".into()]));
        s.take_midi_change();
        s.run(Command::Preferences);
        // Past the MIDI output, its clock, the three settings of the window and Cancel, to OK.
        s.overlay_key(OverlayKey::Move(6));
        s.overlay_key(OverlayKey::Enter);
        assert_eq!(s.message(), "preferences kept");
        assert!(s.take_midi_change(), "the program opens those that failed");
    });
}

/// A sound output that writes when it opens and closes, and whether the
/// engine's controller, which holds the samples it plays, is then still there.
#[derive(Debug)]
struct TracedOutput {
    trace: Arc<Mutex<Vec<&'static str>>>,
    bank: Weak<SampleBank>,
}

impl AudioOutput for TracedOutput {
    fn device(&self) -> &str {
        "traced"
    }

    fn sample_rate(&self) -> u32 {
        8000
    }

    fn take_error(&self) -> Option<String> {
        None
    }
}

impl Drop for TracedOutput {
    fn drop(&mut self) {
        let is_held = self.bank.strong_count() > 0;
        self.trace.lock().unwrap().push(if is_held { "closed" } else { "closed after the samples" });
    }
}

#[test]
fn a_session_loaded_again_closes_its_sound_output_before_it_opens_another() {
    in_own_user_folder("a_session_loaded_again_closes_its_sound_output_before_it_opens_another", |_| {
        let trace = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&trace);
        let start_output: StartOutput = Box::new(move |bank, scales, synths| {
            shared.lock().unwrap().push("opened");
            let output = TracedOutput { trace: Arc::clone(&shared), bank: Arc::downgrade(&bank) };
            // The audio side goes: what is left of the samples is the session's.
            let (controller, _audio) = Controller::new(8000.0, bank, scales, synths);
            Ok((Box::new(output) as Box<dyn AudioOutput>, controller))
        });
        let mut s = Session::load(start_output, LibrarySource::UserFile);
        // The offline renders' samples: the controller's are then the last ones.
        s.render = None;
        s.reload("again".into());
        s.render = None;
        drop(s);
        assert_eq!(*trace.lock().unwrap(), ["opened", "closed", "opened", "closed"]);
    });
}

#[test]
fn a_crash_after_a_change_of_folder_is_reported_in_the_new_one() {
    in_own_user_folder("a_crash_after_a_change_of_folder_is_reported_in_the_new_one", |home| {
        let other = home.join("other");
        fs::create_dir_all(&other).unwrap();
        let mut s = start_with_pattern("mine");
        s.keep_crash_log(ordrumbox_system::crash_log::install(crate::BUILD));
        run_picking(&mut s, Command::ChangeUserFolder, &other);
        say_yes(&mut s);
        assert!(std::thread::spawn(|| panic!("the test's crash")).join().is_err());
        assert!(fs::read_to_string(other.join("crash.txt")).unwrap().contains("the test's crash"));
        assert!(!store::default_dir().unwrap().join("crash.txt").exists());
    });
}

#[test]
fn a_library_held_in_memory_leaves_the_users_files_alone() {
    in_own_user_folder("a_library_held_in_memory_leaves_the_users_files_alone", |home| {
        drop(start_with_pattern("mine"));
        let folder = store::default_dir().unwrap();
        let before = user_data::present(&folder);
        let mut s = Session::load(Box::new(no_output), LibrarySource::Text("{}".into()));
        s.factory_reset();
        s.restore_user_data_now(&folder);
        s.change_user_folder_now(&home.join("other"));
        assert!(s.message.starts_with("no user data folder"), "{}", s.message);
        assert_eq!(user_data::present(&folder), before);
        assert!(!folder.join(user_data::BACKUPS_DIR).exists() && !home.join("other").exists());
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

/// The setting `key` of the user's settings file set to the JSON `value`.
fn set_setting(key: &str, value: &str) {
    let value = ordrumbox_core::json::parse(value).unwrap();
    store::save_setting(&store::settings_path().unwrap(), key, value).unwrap();
}

#[test]
fn new_demos_keep_the_place_and_wait_for_a_library_that_can_be_read() {
    in_own_user_folder("new_demos_keep_the_place_and_wait_for_a_library_that_can_be_read", |_| {
        let mut s = start_with_pattern("mine");
        s.add_new_demos();
        // The library of an earlier version, left on its second pattern: the last demo was not there.
        let last = s.editor.library().patterns.last().unwrap().id.clone();
        s.pattern_index = 1;
        let shown = shown_pattern(&s).to_owned();
        s.save_at_exit().unwrap();
        let library = store::path().unwrap();
        let mut older = store::load(&library).unwrap().unwrap().0;
        older.patterns.retain(|p| p.id != last);
        store::save(&library, &older).unwrap();
        set_setting("demos", r#"{"patterns":[],"songs":[]}"#);

        // Not read: nothing is added, and the demos stay to be offered.
        let text = fs::read_to_string(&library).unwrap();
        fs::write(&library, "{").unwrap();
        start().add_new_demos();
        fs::write(&library, text).unwrap();

        let mut s = start();
        assert_eq!(shown_pattern(&s), shown, "where it was left");
        s.add_new_demos();
        assert!(s.message.starts_with("new demos added: "), "{}", s.message);
        assert!(s.editor.library().pattern_index(&last).is_some());
        assert_eq!(shown_pattern(&s), shown, "still there");
    });
}

#[test]
fn a_sound_output_that_is_no_name_is_told() {
    in_own_user_folder("a_sound_output_that_is_no_name_is_told", |_| {
        drop(start_with_pattern("mine"));
        set_setting("audioDevice", "3");
        let mut s = start();
        let told = "settings.json: audioDevice: 3 is not a device name, the system's default used";
        assert!(s.status.iter().any(|line| line == told), "{:?}", s.status);
        s.offer_devices(|| Ok(vec!["Speakers".into()]));
        s.run(Command::Preferences);
        assert_eq!(s.message, format!("preferences: {told}"));
    });
}

/// The system's opener is a script that waits until it is let go, as one that runs the browser itself.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn the_window_does_not_wait_for_what_the_system_opens() {
    use std::os::unix::fs::PermissionsExt as _;

    in_own_user_folder("the_window_does_not_wait_for_what_the_system_opens", |home| {
        let let_go = home.join("let-go");
        let opener = home.join(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
        let script = format!("#!/bin/sh\nwhile [ ! -e '{}' ]; do sleep 0.01; done\nexit 3\n", let_go.display());
        fs::write(&opener, script).unwrap();
        fs::set_permissions(&opener, fs::Permissions::from_mode(0o755)).unwrap();
        let mut s = start();
        s.run(Command::Manual);
        assert!(s.message.starts_with("opening https://"), "{}", s.message);
        assert!(!s.poll_openings(), "the opener still runs");
        fs::write(&let_go, "").unwrap();
        let started = std::time::Instant::now();
        while !s.poll_openings() {
            assert!(started.elapsed().as_secs() < 20, "the opener does not end");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(s.message.starts_with("cannot open https://"), "{}", s.message);
        assert!(!s.poll_openings(), "told once");
    });
}
