//! A crash, along its whole path: a process that panics leaves its report in
//! the user data folder, and the next start tells of it once.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::path::Path;
use std::process::Command;
use std::{env, fs, thread};

use ordrumbox_test_support::scratch_dir;
use ordrumbox_ui::{LibrarySource, Session, handed_output};

/// What the process started again is to do: `crash` or `start`.
const PART: &str = "ORDRUMBOX_TEST_PART";

/// This test program again, for `a_part_of_the_test` alone, with `dir` as
/// its user data folder. Whether it ended well, and what it printed.
fn run_part(part: &str, dir: &Path) -> (bool, String) {
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "a_part_of_the_test", "--ignored", "--nocapture"])
        .env(PART, part)
        .env("ORDRUMBOX_LIBRARY", dir.join("library.json"))
        .output()
        .unwrap();
    (output.status.success(), String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
#[ignore = "run by the test below, in a process of its own"]
fn a_part_of_the_test() {
    match env::var(PART).as_deref() {
        Ok("crash") => {
            ordrumbox_system::crash_log::install(ordrumbox_ui::BUILD);
            let background = thread::Builder::new().name("background".into()).spawn(|| panic!("the first one"));
            assert!(background.unwrap().join().is_err());
            panic!("the {} one", "second");
        }
        Ok("start") => {
            let (start, _audio) = handed_output(48_000);
            let mut session = Session::load(start, LibrarySource::Text("{}".into()));
            let before = session.status_count();
            session.note_crash();
            println!("told {}", session.status_count() - before);
        }
        // Run by hand with every ignored test: nothing to do.
        _ => {}
    }
}

#[test]
fn a_crash_is_written_and_told_once() {
    let dir = scratch_dir("crash-log");
    let (report, told) = (dir.join("crash.txt"), dir.join("last-crash.txt"));
    assert!(run_part("start", &dir).1.contains("told 0"), "no crash yet");

    assert!(!run_part("crash", &dir).0, "the process panicked");
    let text = fs::read_to_string(&report).unwrap();
    let (first, second) = (text.find("the first one").unwrap(), text.find("the second one").unwrap());
    assert!(first < second, "{text}");
    for part in ["orDrumbox ", "thread 'background' panicked at", "crash_log.rs:"] {
        assert!(text.contains(part), "{part} in {text}");
    }

    assert!(run_part("start", &dir).1.contains("told 1"), "the next start tells it");
    assert!(!report.exists());
    assert_eq!(fs::read_to_string(&told).unwrap(), text, "kept for the user");
    assert!(run_part("start", &dir).1.contains("told 0"), "once only");
}
