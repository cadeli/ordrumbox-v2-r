//! The view the window starts on, as `ORDRUMBOX_VIEW` names it (with
//! `ORDRUMBOX_SCREENSHOT`, to capture that layout).

use super::Session;
use crate::command::Command;
use crate::editors::{self, LANES};
use crate::panel::Id;

/// What `ORDRUMBOX_VIEW` can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StartView {
    /// The grid, the cursor on the first step.
    Grid,
    PianoRoll,
    Orbit,
    Stage,
    Jam,
    Pedals,
    Song,
    Synth,
    Breed,
    KitEditor,
    SoundMap,
    Generation,
    /// The grid, its lane cut in two bands (RETRIG).
    Bands,
    /// The popup of the volume and its LFO, beside the track editor's knob.
    Lfo,
    /// Start from the factory library.
    Reset,
}

impl StartView {
    /// The names `ORDRUMBOX_VIEW` takes, with what each shows.
    const NAMES: [(&str, Self); 15] = [
        ("grid", Self::Grid),
        ("roll", Self::PianoRoll),
        ("orbit", Self::Orbit),
        ("stage", Self::Stage),
        ("jam", Self::Jam),
        ("pedals", Self::Pedals),
        ("song", Self::Song),
        ("synth", Self::Synth),
        ("breed", Self::Breed),
        ("kit", Self::KitEditor),
        ("sounds", Self::SoundMap),
        ("gen", Self::Generation),
        ("bands", Self::Bands),
        ("lfo", Self::Lfo),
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
            StartView::Grid => self.show_cursor(),
            StartView::PianoRoll => self.toggle_piano_roll(),
            StartView::Orbit => {
                self.show_cursor();
                self.toggle_orbit();
            }
            StartView::Stage => self.toggle_stage(),
            StartView::Jam => self.toggle_jam(),
            StartView::Pedals => self.toggle_pedals(),
            StartView::Song => self.toggle_song_view(),
            StartView::Synth => self.toggle_synth(),
            StartView::Breed => {
                self.toggle_synth();
                self.toggle_breed();
            }
            StartView::KitEditor => self.toggle_kit_editor(),
            StartView::SoundMap => self.show_sound_map(),
            StartView::Generation => self.show_generation_tab(),
            StartView::Bands => {
                self.show_cursor();
                self.show_lane_named("retriggerCount");
            }
            StartView::Lfo => self.show_volume_popup(),
            StartView::Reset => self.run(Command::FactoryReset),
        }
    }

    /// The cursor on the first step of the track edited.
    fn show_cursor(&mut self) {
        if let Some(t) = self.editor_track() {
            self.select_track(t);
        }
    }

    /// The lane on the setting `key`.
    fn show_lane_named(&mut self, key: &str) {
        if let Some(lane) = LANES.iter().position(|&(k, _)| k == key) {
            self.set_lane(&lane.to_string());
        }
    }

    /// The popup of the volume of the track edited, beside its knob.
    fn show_volume_popup(&mut self) {
        const VOLUME: &str = "volume";
        if let (Some(index), Some(t)) = (editors::lfo_index(VOLUME), self.editor_track())
            && let Some(knob) = self.shown_rect(Id::KnobBar(VOLUME))
        {
            self.open_lfo_popup(index, t, knob);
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
            [
                "ORDRUMBOX_VIEW=rol: not a view (grid, roll, orbit, stage, jam, pedals, song, synth, breed, kit, sounds, gen, bands, lfo, reset)"
            ]
        );
        assert_eq!(s.message(), "", "not the line of an action");
    }

    #[test]
    fn the_bands_and_the_popup_open_at_start() {
        let library = r#"{"patterns":[{"name":"P","tracks":[{"name":"KICK","notes":[{"beat":0}]}]}]}"#;
        let library = ordrumbox_core::Library::from_json(&ordrumbox_core::json::parse(library).unwrap()).0;
        let mut s = Session::for_tests(library);
        s.set_size((1600, 1000, crate::scale::Scale::ONE));
        s.show_start_view_named("bands");
        assert_eq!(LANES[usize::from(s.editors.lane)].1, "RETRIG");
        assert!(s.selection.cursor.is_some(), "on a step");
        s.show_start_view_named("lfo");
        assert!(s.is_lfo_popup_on_top());
    }
}
