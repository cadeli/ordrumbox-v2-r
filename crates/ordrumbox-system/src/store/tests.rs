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
