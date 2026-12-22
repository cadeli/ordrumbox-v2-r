//! The colour scheme (`theme.rs`): C cycles through them, and the choice
//! is kept in `settings.json` (`colorScheme`, numbered from 1).

use ordrumbox_core::json;

use super::Session;
use crate::theme;

/// The key of the colour scheme in `settings.json`.
const COLOR_SCHEME_KEY: &str = "colorScheme";

impl Session {
    /// The colour scheme of the settings file, if it names one.
    pub(super) fn load_color_scheme(&mut self) {
        if let Some(value) = self.saving.setting(COLOR_SCHEME_KEY) {
            let number = value.as_f64().filter(|n| n.fract() == 0.0 && *n >= 1.0).map(|n| n as usize); // whole and positive: saturating is meant
            if !number.is_some_and(theme::set_scheme) {
                self.status.push(format!(
                    "settings.json: {COLOR_SCHEME_KEY}: {} is not a colour scheme (1 to {}), {} used",
                    value.to_json(),
                    theme::SCHEMES.len(),
                    theme::scheme().name
                ));
            }
        }
        self.chrome.color_scheme = theme::scheme_number();
    }

    /// C: use the next colour scheme, round again, and save it.
    pub(super) fn next_color_scheme(&mut self) {
        let number = theme::next_scheme(theme::scheme_number());
        let is_scheme = theme::set_scheme(number);
        debug_assert!(is_scheme, "next_scheme gives a scheme");
        self.chrome.color_scheme = number;
        self.message = format!("colour scheme {number}: {}", theme::scheme().name);
        if let Err(e) = self.saving.save_setting(
            "colour scheme",
            COLOR_SCHEME_KEY,
            json::Value::from(u32::try_from(number).unwrap_or(u32::MAX)),
        ) {
            self.message = e;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Command;
    use crate::store;
    use ordrumbox_core::Library;
    use ordrumbox_test_support::scratch_dir;

    #[test]
    fn c_cycles_the_schemes_and_saves_the_choice() {
        let dir = scratch_dir("color-cycle");
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"colorScheme":2,"master":{"volume":0.5}}"#).unwrap();
        let mut s = Session::for_tests(Library::default());
        s.open_settings(Some(path.clone()));
        s.load_color_scheme();
        assert_eq!(theme::scheme_number(), 2);
        s.run(Command::NextColorScheme);
        assert_eq!(s.message, "colour scheme 3: Deep sea");
        assert_eq!(store::load_setting(&path, COLOR_SCHEME_KEY), Ok(Some(json::Value::from(3))));
        s.run(Command::NextColorScheme);
        assert_eq!(s.message, "colour scheme 4: Crimson");
        s.run(Command::NextColorScheme);
        assert_eq!(s.message, "colour scheme 5: Toxic");
        s.run(Command::NextColorScheme);
        assert_eq!(s.message, "colour scheme 6: Graphite");
        s.run(Command::NextColorScheme);
        assert_eq!(s.message, "colour scheme 7: High contrast");
        s.run(Command::NextColorScheme);
        assert_eq!(s.message, "colour scheme 8: Cartoon");
        s.run(Command::NextColorScheme);
        assert_eq!(theme::scheme_number(), 1);
        assert_eq!(store::load_setting(&path, COLOR_SCHEME_KEY), Ok(Some(json::Value::from(1))));
        assert!(store::load_setting(&path, "master").unwrap().is_some(), "the other settings are kept");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_unknown_scheme_is_reported_and_the_first_used() {
        let dir = scratch_dir("color-unknown");
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"colorScheme":9}"#).unwrap();
        let mut s = Session::for_tests(Library::default());
        s.open_settings(Some(path));
        s.load_color_scheme();
        assert_eq!(theme::scheme_number(), 1);
        assert_eq!(s.status, ["settings.json: colorScheme: 9 is not a colour scheme (1 to 8), Indigo used"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_settings_file_that_cannot_be_read_is_reported_once_and_left_alone() {
        let dir = scratch_dir("settings-unreadable");
        let path = dir.join("settings.json");
        std::fs::write(&path, "{").unwrap();
        let mut s = Session::for_tests(Library::default());
        s.open_settings(Some(path.clone()));
        s.load_master();
        s.load_update_settings();
        s.load_color_scheme();
        s.load_controls();
        s.load_zoom();
        s.load_resume();
        s.note_upgrade();
        assert_eq!(s.status.len(), 1, "{:?}", s.status);
        assert!(s.status[0].starts_with("settings.json not loaded"), "{:?}", s.status);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{", "not written over");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
