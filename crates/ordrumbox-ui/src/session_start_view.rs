//! The view the window starts on, as `ORDRUMBOX_VIEW` names it (with
//! `ORDRUMBOX_SCREENSHOT`, to capture that layout).

use super::Session;
use crate::command::Command;

/// What `ORDRUMBOX_VIEW` can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StartView {
    PianoRoll,
    Orbit,
    Stage,
    Jam,
    Song,
    Synth,
    Breed,
    KitEditor,
    SoundMap,
    Generation,
    /// Start from the factory library.
    Reset,
}

impl StartView {
    /// The names `ORDRUMBOX_VIEW` takes, with what each shows.
    const NAMES: [(&str, Self); 11] = [
        ("roll", Self::PianoRoll),
        ("orbit", Self::Orbit),
        ("stage", Self::Stage),
        ("jam", Self::Jam),
        ("song", Self::Song),
        ("synth", Self::Synth),
        ("breed", Self::Breed),
        ("kit", Self::KitEditor),
        ("sounds", Self::SoundMap),
        ("gen", Self::Generation),
        ("reset", Self::Reset),
    ];

    fn from_name(name: &str) -> Option<Self> {
        Self::NAMES.iter().find(|(n, _)| *n == name).map(|(_, view)| *view)
    }
}

impl Session {
    /// Show the view `ORDRUMBOX_VIEW` names, if it names one; a name it
    /// does not know, or a value that is not text, is a startup problem (the
    /// `status` list).
    pub fn show_start_view(&mut self) {
        match std::env::var("ORDRUMBOX_VIEW") {
            Ok(name) => self.show_start_view_named(&name),
            Err(std::env::VarError::NotPresent) => {}
            Err(e) => self.status.push(format!("ORDRUMBOX_VIEW: {e}")),
        }
    }

    fn show_start_view_named(&mut self, name: &str) {
        let Some(view) = StartView::from_name(name) else {
            let names: Vec<&str> = StartView::NAMES.iter().map(|(n, _)| *n).collect();
            return self.status.push(format!("ORDRUMBOX_VIEW={name}: not a view ({})", names.join(", ")));
        };
        match view {
            StartView::PianoRoll => self.toggle_piano_roll(),
            StartView::Orbit => self.toggle_orbit(),
            StartView::Stage => self.toggle_stage(),
            StartView::Jam => self.toggle_jam(),
            StartView::Song => self.toggle_song_view(),
            StartView::Synth => self.toggle_synth(),
            StartView::Breed => {
                self.toggle_synth();
                self.toggle_breed();
            }
            StartView::KitEditor => self.toggle_kit_editor(),
            StartView::SoundMap => self.show_sound_map(),
            StartView::Generation => self.show_generation_tab(),
            StartView::Reset => self.run(Command::FactoryReset),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_is_a_view_and_others_are_none() {
        assert_eq!(StartView::from_name("roll"), Some(StartView::PianoRoll));
        assert_eq!(StartView::from_name("reset"), Some(StartView::Reset));
        assert_eq!(StartView::from_name("Roll"), None);
        assert_eq!(StartView::from_name(""), None);
    }

    #[test]
    fn a_name_that_is_no_view_is_a_startup_problem() {
        let mut s = Session::for_tests(ordrumbox_core::Library::default());
        s.show_start_view_named("rol");
        assert_eq!(
            s.status,
            ["ORDRUMBOX_VIEW=rol: not a view (roll, orbit, stage, jam, song, synth, breed, kit, sounds, gen, reset)"]
        );
        assert_eq!(s.message(), "", "not the line of an action");
    }
}
