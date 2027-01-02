//! The update check (`update.rs`): at start when due, from Help on demand;
//! a newer release goes in the status lines and enables Help > Download.

use super::Session;
use crate::version::BUILD;
use ordrumbox_system::Waker;
use ordrumbox_system::{store, update};

/// The update check: its settings, the one under way, a newer release
/// found, and how a finished check wakes the window.
#[derive(Debug, Default)]
pub(super) struct Updates {
    settings: update::Settings,
    check: Option<update::Check>,
    newer_release: Option<update::Release>,
    waker: Option<Waker>,
}

impl Updates {
    /// A check is under way.
    pub(super) fn is_checking(&self) -> bool {
        self.check.is_some()
    }

    /// What wakes the window, if the program gave it.
    pub(super) fn waker(&self) -> Option<&Waker> {
        self.waker.as_ref()
    }

    /// The waker of the checks, taken (to keep it across a reload).
    pub(super) fn take_waker(&mut self) -> Option<Waker> {
        self.waker.take()
    }

    /// Keep `waker` for the checks, without checking now.
    pub(super) fn keep_waker(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// The newer release found, if any.
    pub(super) fn newer_release(&self) -> Option<&update::Release> {
        self.newer_release.as_ref()
    }
}

impl Session {
    /// The `updates` settings of `settings.json`, if it has some.
    pub(super) fn load_update_settings(&mut self) {
        // A file that cannot be read would keep no date of the last check:
        // no check rather than one at every start.
        if self.saving.settings.is_none() {
            self.updates.settings.check = false;
        }
        if let Some(value) = self.saving.setting("updates") {
            let (settings, issues) = update::Settings::from_json(&value);
            self.status.extend(issues.into_iter().map(|issue| format!("settings.json: {issue}")));
            self.updates.settings = settings;
        }
    }

    /// Keep `waker` for the checks, and check now when it is due.
    pub fn start_updates(&mut self, waker: Waker) {
        self.updates.keep_waker(waker);
        let now = update::now_secs();
        if self.updates.settings.due(now) {
            self.updates.settings.last_check = Some(now);
            if let Some(path) = &self.saving.settings_file
                && let Err(e) = store::save_setting(path, "updates", self.updates.settings.to_json())
            {
                self.status.push(store::failed("settings not saved", path, e));
            }
            self.check_updates(update::CheckOrigin::Startup);
        }
    }

    /// Start a check, from Help (its outcome always told) or at start.
    pub(super) fn check_updates(&mut self, origin: update::CheckOrigin) {
        let Some(waker) = &self.updates.waker else {
            self.message = "update check not available".into();
            return;
        };
        match update::Check::start(origin, waker) {
            Ok(check) => self.updates.check = Some(check),
            Err(e) => {
                self.message = format!("update check: {e}");
                return;
            }
        }
        if origin == update::CheckOrigin::Help {
            self.message = "checking for updates...".into();
        }
    }

    /// Take a finished check's outcome; whether there is something to show.
    pub fn poll_updates(&mut self) -> bool {
        let Some(check) = &self.updates.check else { return false };
        let Some(outcome) = check.poll() else { return false };
        let manual = check.is_manual();
        self.updates.check = None;
        match outcome {
            update::Outcome::Newer(release) => {
                let line = format!("orDrumbox {} is available (this is {}): Help > Download", release.version, BUILD);
                if !self.status.contains(&line) {
                    self.status.push(line.clone());
                }
                if manual {
                    self.message = line;
                }
                self.updates.newer_release = Some(release);
            }
            update::Outcome::UpToDate if manual => {
                self.message = format!("orDrumbox {} is up to date", BUILD);
            }
            update::Outcome::NoRelease if manual => {
                self.message = format!("no release published yet (this is {})", BUILD);
            }
            update::Outcome::UpToDate | update::Outcome::NoRelease => return false,
            update::Outcome::Failed(e) if manual => self.message = format!("update check failed: {e}"),
            update::Outcome::Failed(e) => self.status.push(format!("update check failed: {e}")),
        }
        true
    }

    /// Help > User manual: the manual in the browser.
    pub(super) fn open_manual(&mut self) {
        const URL: &str = "https://www.ordrumbox.com/download/docs/user-manual.html";
        self.open_outside(URL);
    }

    /// Help > Download: the newer release's page in the browser.
    pub(super) fn open_download_page(&mut self) {
        let Some(release) = &self.updates.newer_release else {
            self.message = "no newer version found: Help > Check for updates".into();
            return;
        };
        self.open_outside(release.url.clone());
    }
}
