//! What a widget of the editors is: its [`Id`], by which the session finds
//! what a click or a key goes to, and the small choices an `Id` carries.

use super::{
    BreedControl, EditorTab, GenerationTab, JamControl, LfoControl, MapControl, OrbitControl, SynthButton, ViewButton,
};
use crate::command::Command;
use crate::play_mode::PlayMode;
use crate::song_button::SongButton;
use ordrumbox_core::Macro;
use ordrumbox_core::Switch;
use ordrumbox_engine::kit::edit::{KitText, SampleField};

/// An LFO parameter of the modulation tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LfoParam {
    Min,
    Max,
    Phase,
}

impl LfoParam {
    /// Its knob's label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Min => "Min",
            Self::Max => "Max",
            Self::Phase => "Phase",
        }
    }

    /// Its key in the LFO's JSON object.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Min => "min",
            Self::Max => "max",
            Self::Phase => "phase",
        }
    }
}

/// Which way an arrow goes through a list: to the item before, or after.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    Previous,
    Next,
}

impl Step {
    /// The index one step from `from` in a list of `count`, wrapping round
    /// (`None` in an empty list).
    #[must_use]
    pub fn target_index(self, from: usize, count: usize) -> Option<usize> {
        let last = count.checked_sub(1)?;
        Some(match self {
            Self::Previous => from.min(last).checked_sub(1).unwrap_or(last),
            Self::Next if from >= last => 0,
            Self::Next => from + 1,
        })
    }

    /// The index one step from `from` in a list of `count`, held at its
    /// ends (`None` in an empty list).
    #[must_use]
    pub fn held_index(self, from: usize, count: usize) -> Option<usize> {
        let last = count.checked_sub(1)?;
        Some(match self {
            Self::Previous => from.min(last).saturating_sub(1),
            Self::Next => (from + 1).min(last),
        })
    }
}

/// A control of the track editor's Chords tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordControl {
    /// The wheel of the chords.
    Wheel,
    /// How many notes a chord has.
    NoteCount(usize),
    /// How long they are held.
    Length,
    Octave,
    /// The button that adds the chord chosen at the cursor.
    Add,
}

/// What a widget is (and does).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Id {
    // Track editor.
    /// Its title band's list: the track it edits, among the pattern's (the
    /// song's, in song mode).
    TrackList,
    /// A main tab of the track editor.
    Tab(EditorTab),
    /// An effect's on / off button: index `i` of `editors::FX_DEFS`.
    FxPower(u8),
    /// A control of the Chords tab.
    Chord(ChordControl),
    /// A sub-tab of the Generate tab.
    GenerationTab(GenerationTab),
    /// A compose setting of a drum track (its style's value when unset).
    Compose(&'static str),
    /// ♫: a new line on the edited track.
    Regenerate,
    /// The Generate tab's Advanced settings, shown or folded.
    GenerationAdvanced,
    /// The on / off button of an LFO target: index `i` of `editors::LFO_TARGETS`.
    LfoPower(u8),
    /// The LFO tab's + ADD LFO list, and a row's EDIT button (its target).
    LfoAdd,
    LfoEdit(u8),
    /// The knob bar (volume, pan, pitch).
    KnobBar(&'static str),
    /// The knob bar's decay (the sample's, not the track's).
    Decay,
    /// An effect knob.
    Fx(&'static str),
    /// A generation slider.
    Generation(&'static str),
    /// A loop slider.
    Loop(&'static str),
    /// A setting of the LFO of a target (an index in `LFO_TARGETS`), one of
    /// its waves (an index in `WAVE_NAMES`) and of its rates (in `SYNC_RATES`).
    Lfo(u8, LfoParam),
    LfoWave(u8, u8),
    LfoRate(u8, u8),
    /// A control of the open LFO popup that is not its LFO's.
    LfoPopup(LfoControl),
    /// A select of a track setting (effect types, delay time, variant).
    TrackSelect(&'static str),
    /// An arrow of a track setting's screen (an effect's type).
    TrackSelectStep(&'static str, Step),
    /// An ON/OFF button of a track setting (mono, auto, scale lock).
    Toggle(&'static str),
    /// The sound tab's auto-assign LED.
    AutoAssign,
    Instrument,
    Sample,
    /// The sound tab's synth cartridge: its screen (the preset), its LED (the
    /// synth on or off), its arrows (the preset before, the one after).
    Synth,
    SynthOn,
    SynthStep(Step),
    /// The sound tab's front panel: the wave of its preset's first
    /// oscillator, and a knob of the preset, by its path (`filter.freq`).
    FrontWave,
    FrontKnob(&'static str),
    /// The sample bar's load button.
    LoadSample,
    /// A row's label: selects the row.
    Row(&'static str),
    // Note editor.
    NoteKnob(&'static str),
    NoteFader(&'static str),
    /// A spin of whole numbers (a cycle, a count, the arpeggio's range).
    NoteSpin(&'static str),
    /// Arp scale / direction spin.
    NoteSelect(&'static str),
    // Kit editor.
    /// The kit to move the selected sample to.
    KitKit,
    /// The instrument of a sample, by its index in the kit (its table row).
    KitSampleInstrument(usize),
    /// The auto-assign button of a sample's row: its instrument from its file name.
    KitAutoInstrument(usize),
    KitKnob(SampleField),
    /// A sample's reverse or loop switch in the kit editor.
    KitToggle(SampleField),
    /// The same settings in the track editor, on the track's sample.
    SampleKnob(SampleField),
    SampleToggle(SampleField),
    /// The kit's title or description.
    KitText(KitText),
    /// The title of the table's column of tracks playing each sample.
    KitPlayedBy,
    /// The sample's File measurement: its hover shows the full path.
    KitSampleFile,
    // Header.
    PatternList,
    KitList,
    /// The header's play / stop button: the pattern in a loop, or the song
    /// in song mode.
    Transport,
    /// REC: the mixer writes the song's automation while it plays.
    RecordAutomation,
    /// PANIC: every voice cut now, the transport untouched.
    Panic,
    Bpm,
    Beats,
    /// The style list, ♫ (the pattern made again in it), AUTO (every track in
    /// auto mode), and a generation macro of the pattern.
    StyleList,
    GeneratePattern,
    AutoAll,
    Macro(Macro),
    /// A button that runs a command of the menus (the pattern's new,
    /// duplicate, rename…, quantize…, the drum, bass and chord lines).
    Command(Command),
    /// A try of the pattern shown, by its place, and the button that keeps
    /// the pattern as it is among them.
    Try(usize),
    KeepTry,
    /// A control of the stage or of JAM.
    Jam(JamControl),
    /// A control of Orbit, and the loop length of a track there.
    Orbit(OrbitControl),
    OrbitLoop(usize),
    /// A stutter's button in the live bar: it plays while it is held.
    Stutter(ordrumbox_core::Stutter),
    /// The scale and the key the pattern's lines are generated in.
    PatternScale,
    PatternKey,
    /// The pattern's groove, which its tracks play unless they have their
    /// own, and its amount.
    PatternGroove,
    PatternGrooveAmount,
    /// A view button (the song's slot has no button).
    View(ViewButton),
    /// The mode switch.
    Mode(PlayMode),
    // Song panel.
    /// The song select.
    SongList,
    /// A button of the song panel's cards.
    SongButton(SongButton),
    ProjectName,
    ProjectDescription,
    /// The description of the song shown, under it.
    SongDescription,
    /// The value entry of a lane (its index), for the segment at a step.
    LaneValue(usize, u32),
    /// A pattern of the song panel's list (its rename entry).
    SongPattern(usize),
    /// The selected pattern's description entry.
    PatternDescription,
    /// The selected pattern's tags, on the song screen (their entry).
    PatternTags,
    /// The selected pattern's name, description and tags, in one form.
    PatternInfo,
    /// The header's PATTERN list, opened as styles and their patterns.
    PatternMenu,
    /// The right-click menu of the song panel.
    SongMenu,
    // Mixer.
    /// A master bus setting, by its `settings.master` key.
    Master(&'static str),
    /// A setting of the shared returns, by its `settings.returns` key.
    Returns(&'static str),
    /// A track strip's name: the track editor edits that track.
    MixerName(usize),
    /// A track strip's knob (a send, the pan), by its track key.
    MixerKnob(usize, &'static str),
    /// A track strip's mute or solo button, by its track key.
    MixerToggle(usize, Switch),
    /// A track strip's LED of effect `i` of `editors::FX_DEFS`, lit when it is
    /// on: the track editor edits the track, on its FX tab.
    MixerFx(usize, u8),
    // Synth editor.
    /// The select of the synth preset edited.
    SynthPreset,
    /// The menus that choose a synth preset: its instruments and styles,
    /// then a group's presets; the select they are for is the dropdown's `control`.
    SynthPresetMenu,
    /// The preset edited's tags (their entry).
    SynthTags,
    SynthButton(SynthButton),
    /// A control of the family of the preset edited (`breed_view.rs`).
    Breed(BreedControl),
    /// A control of the map of the sounds a track could play (`sound_map.rs`).
    SoundMap(MapControl),
    /// A card's power button: by the card's index in
    /// `ordrumbox_engine::synth_model::groups`.
    SynthPower(u8),
    /// The synth editor's list of its cards, to fold or unfold one: a value
    /// is a card's key (`synth_fold.rs`).
    SynthCards,
    /// A control, by its index in `synth_fields::all_fields`.
    SynthField(u16),
    // Piano roll.
    /// The track it shows.
    RollTrack,
    /// Its right-click menus.
    RollMenu,
    /// The menu of a sample of the kit editor.
    KitMenu,
    // Grid.
    TrackVolume(usize),
    /// A row's mark of effect `i` of `editors::FX_DEFS`, under its volume
    /// slider: only hovered, for its tooltip (a press there is the slider's).
    TrackFx(usize, u8),
    /// The right-click menu of the lane under the grid.
    LaneMenu,
    /// The list that picks the lane under the grid: a value is an index in
    /// `editors::LANES`.
    LaneList,
    /// A track's rename entry.
    TrackName(usize),
    /// The grid's right-click menus.
    GridMenu,
    /// The instrument menus that name a track: the categories, then a
    /// category's instruments. `None`: a new track; `Some(t)`: track `t` renamed.
    TrackNameMenu(Option<usize>),
    /// The instrument menus of a kit's sample (its index): the categories,
    /// then a category's instruments.
    KitInstrumentMenu(usize),
    /// The instrument menus of the track editor's Sound tab: the categories,
    /// then a category's instruments, those that have samples only.
    InstrumentMenu,
    /// The song panel's automation menus: the instruments of the song, then
    /// the controls of one; or a lane's menu.
    AutomationMenu,
    /// The right-click menu of a knob or a slider: the control it is for is
    /// the dropdown's `control`.
    ControlMenu,
    // Modals.
    /// A control of a modal (`view/modal.rs`): its rows' controls, then its buttons, by index.
    ModalControl(usize),
}

impl Id {
    /// The control at `index` of `synth_fields::all_fields`, a list far
    /// shorter than `u16::MAX` (past it, saturated).
    #[must_use]
    pub fn synth_field(index: usize) -> Self {
        Self::SynthField(u16::try_from(index).unwrap_or(u16::MAX))
    }

    /// The power button of the card at `index` of
    /// `ordrumbox_engine::synth_model::groups`, a list far shorter than
    /// `u8::MAX` (past it, saturated).
    #[must_use]
    pub fn synth_power(index: usize) -> Self {
        Self::SynthPower(u8::try_from(index).unwrap_or(u8::MAX))
    }
}
