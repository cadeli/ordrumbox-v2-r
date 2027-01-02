//! The colour scheme (`theme.rs`): C cycles through them, Edit > Preferences
//! lists them, and the choice is kept in `settings.json` (`colorScheme`, the scheme's number).

use ordrumbox_core::json;

use super::Session;
use crate::theme;

/// The key of the colour scheme in `settings.json`.
const COLOR_SCHEME_KEY: &str = "colorScheme";

impl Session {
    /// The colour scheme of the settings file, if it names one; the default
    /// when it names none or an unknown one.
    pub(super) fn load_color_scheme(&mut self) {
        let value = self.saving.setting(COLOR_SCHEME_KEY);
        let number =
            value.as_ref().and_then(|v| v.as_f64().filter(|n| n.fract() == 0.0 && *n >= 1.0).map(|n| n as usize)); // whole and positive: saturating is meant
        let is_scheme = number.is_some_and(theme::set_scheme);
        if !is_scheme {
            let is_default = theme::set_scheme(theme::DEFAULT_SCHEME);
            debug_assert!(is_default, "the default scheme is listed");
            if let Some(value) = value {
                self.status.push(format!(
                    "settings.json: {COLOR_SCHEME_KEY}: {} is not a colour scheme ({}), {} used",
                    value.to_json(),
                    theme::scheme_numbers(),
                    theme::scheme().name
                ));
            }
        }
        self.chrome.color_scheme = theme::scheme_number();
    }

    /// C: use the next colour scheme, round again, and save it.
    pub(super) fn next_color_scheme(&mut self) {
        let number = theme::next_scheme(theme::scheme_number());
        self.show_color_scheme(number);
        self.message = format!("colour scheme {number}: {}", theme::scheme().name);
        if let Err(e) = self.save_color_scheme() {
            self.message = e;
        }
    }

    /// Scheme `number`, one of those listed, used and not saved.
    pub(super) fn show_color_scheme(&mut self, number: usize) {
        let is_scheme = theme::set_scheme(number);
        debug_assert!(is_scheme, "a scheme listed");
        self.chrome.color_scheme = number;
    }

    /// The scheme in use written in the settings file.
    pub(super) fn save_color_scheme(&self) -> Result<(), String> {
        let number = u32::try_from(self.chrome.color_scheme).unwrap_or(u32::MAX);
        self.saving.save_setting("colour scheme", COLOR_SCHEME_KEY, json::Value::from(number))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use ordrumbox_core::Library;
    use ordrumbox_system::store;
    use ordrumbox_test_support::scratch_dir;

    #[test]
    fn c_cycles_the_schemes_and_saves_the_choice() {
        let dir = scratch_dir("color-cycle");
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"colorScheme":6,"master":{"volume":0.5}}"#).unwrap();
        let mut s = Session::for_tests(Library::default());
        s.open_settings(Some(path.clone()));
        s.load_color_scheme();
        assert_eq!(theme::scheme_number(), 6);
        s.run(Command::NextColorScheme);
        assert_eq!(s.message, "colour scheme 7: High contrast");
        assert_eq!(store::load_setting(&path, COLOR_SCHEME_KEY), Ok(Some(json::Value::from(7))));
        s.run(Command::NextColorScheme);
        assert_eq!(s.message, "colour scheme 8: Cartoon");
        s.run(Command::NextColorScheme);
        assert_eq!(s.message, "colour scheme 1: Indigo");
        assert_eq!(theme::scheme_number(), 1);
        assert_eq!(store::load_setting(&path, COLOR_SCHEME_KEY), Ok(Some(json::Value::from(1))));
        assert!(store::load_setting(&path, "master").unwrap().is_some(), "the other settings are kept");
    }

    #[test]
    fn a_new_installation_uses_the_cartoon_scheme() {
        let mut s = Session::for_tests(Library::default());
        s.open_settings(None);
        s.load_color_scheme();
        assert_eq!(theme::scheme_number(), theme::DEFAULT_SCHEME);
        assert_eq!(theme::scheme().name, "Cartoon");
        assert_eq!(s.chrome.color_scheme, theme::DEFAULT_SCHEME);
        assert!(s.status.is_empty(), "{:?}", s.status);
    }

    #[test]
    fn an_unknown_scheme_is_reported_and_the_default_used() {
        let dir = scratch_dir("color-unknown");
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"colorScheme":3}"#).unwrap();
        let mut s = Session::for_tests(Library::default());
        s.open_settings(Some(path));
        s.load_color_scheme();
        assert_eq!(theme::scheme_number(), theme::DEFAULT_SCHEME);
        assert_eq!(s.status, ["settings.json: colorScheme: 3 is not a colour scheme (1, 6, 7, 8), Cartoon used"]);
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
    }
}
