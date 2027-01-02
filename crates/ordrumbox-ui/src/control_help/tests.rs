use super::*;
use crate::editors::{
    FX_DEFS, FX_KNOBS, GENERATION_COMPOSE, GENERATION_DENSITY, GENERATION_ENGINE, GENERATION_GROOVY, GENERATION_MANUAL,
    GenerationRow, KNOB_BAR, LOOP_PROPS, NOTE_GROUPS,
};

#[test]
fn every_setting_of_the_editors_and_every_tab_has_a_tooltip() {
    let mut keys: Vec<&str> = KNOB_BAR.iter().map(|(p, _)| p.key).collect();
    keys.extend(FX_KNOBS.iter().chain(&GENERATION_MANUAL).chain(&GENERATION_COMPOSE).chain(&LOOP_PROPS).map(|p| p.key));
    for row in &GENERATION_GROOVY {
        keys.push(match row {
            GenerationRow::Slider(p) => p.key,
            GenerationRow::Toggle(key, _) => key,
        });
    }
    keys.extend(GENERATION_ENGINE.iter().chain([&GENERATION_DENSITY]).map(|p| p.key));
    keys.extend(NOTE_GROUPS.iter().flat_map(|g| g.iter()).map(|row| row.key()));
    keys.extend([
        "mono",
        "legato",
        "autoMode",
        "autoVariant",
        "composeLock",
        "delayBeats",
        "filterSlope",
        "reverbType",
        "delayType",
        "sidechainSource",
        "chokeGroup",
    ]);
    for key in keys {
        assert!(help(Id::Fx(key)).is_some(), "{key}");
        assert!(help(Id::Row(key)).is_some(), "the label of {key}");
    }
    for fx in 0..FX_DEFS.len() as u8 {
        assert!(help(Id::FxPower(fx)).is_some(), "effect {fx}");
    }
    for command in [
        Command::PreviousPattern,
        Command::NextPattern,
        Command::NewPattern,
        Command::Quantize,
        Command::GenerateChords,
        Command::RandomSamples,
        Command::TrackEditor,
        Command::NoteEditor,
        Command::Pedals,
    ] {
        assert!(help(Id::Command(command)).is_some(), "{command:?}");
    }
    for (m, _) in crate::view::MACROS {
        assert!(help(Id::Macro(m)).is_some(), "{m:?}");
    }
    assert_eq!(help(Id::Fx("transpose")).map(|h| h[0]), Some("Transpose"));
}

#[test]
fn a_tooltip_shows_the_key_of_the_menus_as_the_platform_writes_it() {
    let title = |id| tip(id).map(|[title, _]| title.into_owned());
    let record = menu::shown(menu::written(Command::Record)).into_owned();
    assert_eq!(title(Id::Command(Command::Record)), Some(format!("Record ({record})")));
    assert_eq!(title(Id::Command(Command::Perform(Trigger::Fill))).as_deref(), Some("Fill (Shift+F5)"));
    assert_eq!(title(Id::Stutter(Stutter::Half)).as_deref(), Some("Stutter 1/2 (Shift+F2)"));
    assert_eq!(title(Id::Command(Command::Perform(Trigger::Octave))).as_deref(), Some("Octave"));
    let kit = menu::shown("Ctrl+K, Ctrl+7").into_owned();
    assert_eq!(title(Id::View(ViewButton::Kit)), Some(format!("Kit editor ({kit})")));
    // No title writes a key of its own: the table gives them all.
    let views = [ViewButton::Grid, ViewButton::PianoRoll, ViewButton::Song, ViewButton::Synth, ViewButton::Mixer];
    let commands = [Command::Record, Command::NewPattern, Command::GenerateDrums, Command::TrackEditor];
    let ids = views.map(Id::View).into_iter().chain(commands.map(Id::Command)).chain([Id::Transport]);
    for id in ids {
        let [own, _] = help(id).unwrap();
        assert!(!own.contains('('), "{own}");
    }
}

/// One word per concept: Evolve (a track's new line every loop), Auto
/// sample (its sound found by name), From name (a kit sample's instrument
/// from its file name), Form (the density the section decides), Resume
/// (the automation lanes played again). "Auto" alone names none of them.
#[test]
fn no_label_says_auto_for_two_things() {
    use crate::control::Format;
    use crate::track_state::TrackState;
    let title = |id| help(id).map(|[title, _]| title);
    assert_eq!(title(Id::Toggle("autoMode")), Some("Evolve"));
    assert_eq!(title(Id::AutoAll), Some("Evolve"));
    assert_eq!(TrackState::Auto.label(), "Evolve");
    assert_eq!(title(Id::AutoAssign), Some("Auto sample"));
    assert_eq!(title(Id::KitAutoInstrument(0)), Some("From name"));
    assert_eq!(Format::Density.text(-1.0), "Form");
    assert_eq!(SongButton::ResumeAutomation.label(), "RESUME");
    let mut labels: Vec<&str> = vec![TrackState::Manual.label(), TrackState::Locked.label()];
    labels.extend(SongButton::SONG.into_iter().chain(SongButton::arrange()).map(SongButton::label));
    labels.extend(SongButton::SONG.into_iter().chain(SongButton::arrange()).map(|b| song_button_help(b)[0]));
    for tab in [GenerationTab::Groovy, GenerationTab::Engine, GenerationTab::Compose] {
        labels.extend(title(Id::GenerationTab(tab)));
    }
    labels.extend(
        [Id::Toggle("autoMode"), Id::AutoAll, Id::AutoAssign, Id::KitAutoInstrument(0)]
            .map(title)
            .into_iter()
            .flatten(),
    );
    for label in labels {
        let words = label.to_lowercase().replace("auto sample", "");
        assert!(!words.split(|c: char| !c.is_alphanumeric()).any(|w| w == "auto"), "{label}");
    }
}
