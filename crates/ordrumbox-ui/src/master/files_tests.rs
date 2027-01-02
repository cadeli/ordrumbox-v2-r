//! The settings file is written again unchanged: the master and update
//! settings with every setting set are saved, read back and saved again; the
//! second save is the first one's bytes and every value is the one saved.

use std::fs;

use ordrumbox_core::json::Value;
use ordrumbox_dsp::MasterSettings;
use ordrumbox_system::{store, update};
use ordrumbox_test_support::scratch_dir;

use crate::master;

/// The master settings with every setting away from its default, inside its range.
fn full_master() -> MasterSettings {
    let defaults = MasterSettings::default();
    let mut settings = defaults;
    for key in master::KEYS.into_iter().chain(master::SWITCHES) {
        let default = master::SECTION.get(&defaults, key);
        // `key` set to `value` on the defaults, kept in range.
        let kept = |value: f64| master::SECTION.get(&master::SECTION.set(defaults, key, value).clamped(), key);
        let up = kept(default + 1.0);
        let value = if up != default { up } else { kept(default - 1.0) };
        assert_ne!(value, default, "{key}");
        settings = master::SECTION.set(settings, key, value);
    }
    settings
}

#[test]
fn every_setting_survives_saving() {
    let dir = scratch_dir("files-settings");
    let path = dir.join("settings.json");
    // A key the master and update settings do not own, kept.
    fs::write(&path, r#"{"colorScheme":3}"#).unwrap();
    let master = full_master();
    let updates = update::Settings { check: false, last_check: Some(1_761_000_000) };

    let save = |master: &MasterSettings, updates: update::Settings| {
        store::save_setting(&path, "master", master::SECTION.to_json(master)).unwrap();
        store::save_setting(&path, "updates", updates.to_json()).unwrap();
    };
    let load = || {
        let (master, issues) =
            master::SECTION.read_json(&store::load_setting(&path, "master").unwrap().expect("master"));
        assert!(issues.is_empty(), "{issues:?}");
        let (updates, issues) =
            update::Settings::from_json(&store::load_setting(&path, "updates").unwrap().expect("updates"));
        assert!(issues.is_empty(), "{issues:?}");
        (master, updates)
    };
    save(&master, updates);
    let first = fs::read_to_string(&path).unwrap();
    let (read_master, read_updates) = load();
    assert_eq!((read_master, read_updates), (master, updates));
    for key in master::KEYS {
        assert_eq!(master::SECTION.get(&read_master, key), master::SECTION.get(&master, key), "{key}");
    }
    save(&read_master, read_updates);
    assert_eq!(fs::read_to_string(&path).unwrap(), first, "a second save changes the file");
    assert_eq!(store::load_setting(&path, "colorScheme"), Ok(Some(Value::from(3))));
}
