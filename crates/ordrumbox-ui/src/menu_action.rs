//! The actions of the menus a right-click or a list opens: each menu has its
//! enum, each line of it holds one action, picked as it is (`Session::pick`).

use ordrumbox_core::automation::AutomationTarget;
use ordrumbox_engine::synth_preset::tags::Facet;
use ordrumbox_logic::block::StepAt;
use ordrumbox_logic::composition::Chord;
use std::path::PathBuf;

/// The action of a line of an open menu, by the menu it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuAction {
    Song(SongAction),
    Loop(LoopAction),
    /// A project of the Open list, loaded once confirmed.
    LoadProject(PathBuf),
    Roll(RollAction),
    Lane(LaneAction),
    Automation(AutomationAction),
    Grid(GridAction),
    /// A line of the instrument menus (renaming or adding a track, a kit
    /// sample's instrument, the Sound tab's instrument).
    Instrument(InstrumentAction),
    Control(ControlAction),
    Pattern(PatternAction),
    SynthPreset(SynthPresetAction),
}

/// Each menu's action as a line of an open menu.
macro_rules! menu_action_from {
    ($($action:ident => $variant:ident),* $(,)?) => {$(
        impl From<$action> for MenuAction {
            fn from(action: $action) -> Self {
                Self::$variant(action)
            }
        }
    )*};
}

menu_action_from! {
    SongAction => Song,
    LoopAction => Loop,
    RollAction => Roll,
    LaneAction => Lane,
    AutomationAction => Automation,
    GridAction => Grid,
    InstrumentAction => Instrument,
    ControlAction => Control,
    PatternAction => Pattern,
    SynthPresetAction => SynthPreset,
}

/// An action of a song panel menu: a pattern of the list, a clip, a row's
/// name, the bare grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SongAction {
    /// Pattern `pattern_id` added to the song at `measure` (0-based).
    Add {
        measure: u32,
        pattern_id: String,
    },
    /// The clip repeated after itself.
    RepeatClip(usize),
    RemoveClip(usize),
    MoveRowUp(usize),
    MoveRowDown(usize),
    /// Every clip of the pattern of this id removed: its row.
    RemoveRow(String),
    /// The clip cut in two at this measure.
    SplitClip(usize, u32),
}

/// The loop a loop command acts on: the pattern's or the song's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopTarget {
    Pattern,
    Song,
}

/// An action of the loop's menu (a ruler's, the song's or the pattern's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopAction {
    /// That loop turned on or off, its ends kept.
    Toggle(LoopTarget),
    /// That loop removed.
    Clear(LoopTarget),
    /// An empty measure inserted at this one.
    InsertMeasure(u32),
    /// Measures `first..end` deleted, with their clips and automation.
    DeleteMeasures(u32, u32),
    /// Measures `first..end` repeated right after themselves.
    RepeatMeasures(u32, u32),
}

/// An action of a piano roll menu, on the track it shows.
#[derive(Debug, Clone, PartialEq)]
pub enum RollAction {
    /// Every note of the track removed.
    Clear,
    /// The track's notes replaced by the next progression from `tonic`.
    Sequence { tonic: f64 },
    /// A note added at absolute step `step`, at `pitch` (from the track's
    /// transposition).
    AddNote { step: i64, pitch: f64 },
    /// The track's note of this index deleted.
    DeleteNote(usize),
    /// The notes of `chord` from `root` added at absolute step `step`.
    AddChord { chord: Chord, step: i64, root: f64 },
}

/// An action of the menu of the grid's lane (a note setting drawn as bars).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneAction {
    /// The notes of this absolute step back to the setting's default.
    ResetStep(i64),
    /// Every note of the track back to the default.
    ResetAll,
    /// The lane's height back to automatic.
    AutoHeight,
}

/// An action of the song's automation menus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationAction {
    /// The controls of this instrument, opened beside.
    Instrument(String),
    /// A lane of `target` for `instrument` added.
    AddLane {
        target: AutomationTarget,
        instrument: String,
    },
    /// A value typed for the segment of lane `.0` at step `.1`.
    EnterValue(usize, u32),
    /// The segment of lane `.0` at step `.1` given back to the pattern.
    Erase(usize, u32),
    /// A lane, by its index, that a control took back, played again.
    Reenable(usize),
    Taller(usize),
    Shorter(usize),
    /// A lane kept but not played, or played again.
    Bypass(usize, bool),
    MoveUp(usize),
    MoveDown(usize),
    /// Every point of the lane removed.
    Clear(usize),
    Remove(usize),
    RemoveAll,
}

/// An action of a grid menu: a track's, or a step's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridAction {
    /// An action of the menu of the track of this index.
    Track(usize, TrackAction),
    /// An action of the menu of the step at this place.
    Step(StepAt, StepAction),
}

impl GridAction {
    /// Where the cursor goes when it runs: the step, or the track's first one.
    #[must_use]
    pub const fn cursor(self) -> StepAt {
        match self {
            Self::Track(track, _) => StepAt { track, beat: 0, step: 0 },
            Self::Step(at, _) => at,
        }
    }
}

/// An action of a track's menu in the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackAction {
    /// The instrument menus that rename it, opened beside.
    Rename,
    Copy,
    Paste,
    MoveUp,
    MoveDown,
    Duplicate,
    Delete,
    Randomize,
    Clear,
    /// The instrument menus that add a track, opened beside.
    AddTrack,
    /// The menu of steps per beat, opened beside.
    StepsPerBeatMenu,
    /// The menu of loop lengths, opened beside.
    LoopMenu,
    /// The track set to this many steps per beat.
    StepsPerBeat(i32),
    /// The track's loop set to this many steps.
    LoopLength(i32),
}

impl TrackAction {
    /// Whether its line opens a submenu beside the track's menu.
    #[must_use]
    pub const fn opens_submenu(self) -> bool {
        matches!(self, Self::Rename | Self::AddTrack | Self::StepsPerBeatMenu | Self::LoopMenu)
    }
}

/// An action of a step's menu in the grid; the zone's act on the zone drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepAction {
    CopyZone,
    CutZone,
    DeleteZone,
    CopyNotes,
    PasteNotes,
    DeleteNotes,
    RandomNote,
    /// The notes of the chord added on the step.
    AddChord(Chord),
}

/// A line of the instrument menus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstrumentAction {
    /// The instruments of the catalog's category of this index, opened beside.
    Category(usize),
    /// The instrument of this id.
    Instrument(String),
    /// The entry of any name (renaming a track only).
    FreeName,
}

/// An action of a knob's or a slider's right-click menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlAction {
    /// The entry of a typed value.
    Type,
    Default,
    Copy,
    Paste,
}

/// A line of the PATTERN menus (the header's list, the song's add button).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternAction {
    /// The patterns of the style group of this index, opened beside.
    Style(usize),
    /// The pattern of the library of this index, shown.
    Pattern(usize),
    /// The patterns of the style group of this index, opened beside, to add
    /// one to the song.
    AddStyle(usize),
    /// The pattern of the library of this index added to the song at the playhead.
    Add(usize),
}

/// A line of the synth preset menus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SynthPresetAction {
    /// The presets of the group of this index, by this facet, opened beside.
    Group(Facet, usize),
    /// The preset of this key, set.
    Preset(String),
}
