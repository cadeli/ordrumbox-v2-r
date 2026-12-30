//! The actions of the menus a right-click or a list opens: each menu has its
//! enum, each line of it holds one action, picked as it is (`Session::pick`).

use crate::track_switches::TrackBox;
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
    Kit(KitAction),
}

impl MenuAction {
    /// Whether its line opens a submenu beside the menu: the list then ends it with a mark.
    #[must_use]
    pub const fn opens_submenu(&self) -> bool {
        match self {
            Self::Grid(action) => action.opens_submenu(),
            Self::Roll(action) => matches!(action, RollAction::ChordMenu { .. }),
            Self::Automation(action) => matches!(action, AutomationAction::Instrument(_)),
            Self::Instrument(action) => matches!(action, InstrumentAction::Category(_)),
            Self::Pattern(action) => matches!(action, PatternAction::Style(_) | PatternAction::AddStyle(_)),
            Self::SynthPreset(action) => matches!(action, SynthPresetAction::Group(..)),
            Self::Song(_) | Self::Loop(_) | Self::LoadProject(_) | Self::Lane(_) | Self::Control(_) | Self::Kit(_) => {
                false
            }
        }
    }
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
    KitAction => Kit,
}

/// An action of a song panel menu: a pattern of the list, a clip, a row's
/// name, the bare grid.
#[derive(Debug, Clone, PartialEq)]
pub enum SongAction {
    /// Pattern `pattern_id` added to the song at `measure` (0-based).
    Add {
        measure: u32,
        pattern_id: String,
    },
    /// The song played from this measure (0-based).
    PlayFrom(u32),
    /// The clips copied, put from this measure on.
    PasteClips(u32),
    /// The clip repeated after itself.
    RepeatClip(usize),
    /// The clip of this index removed.
    RemoveClip(usize),
    /// The row of the clip of this index moved up, and down.
    MoveRowUp(usize),
    MoveRowDown(usize),
    /// Every clip of the pattern of this id removed: its row.
    RemoveRow(String),
    /// Clip `clip` played at `energy`.
    ClipEnergy {
        clip: usize,
        energy: f64,
    },
    /// Clip `clip` cut in two at `measure`.
    SplitClip {
        clip: usize,
        measure: u32,
    },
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
    DeleteMeasures { first: u32, end: u32 },
    /// Measures `first..end` repeated right after themselves.
    RepeatMeasures { first: u32, end: u32 },
}

/// An action of a piano roll menu, on the track it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// The menu of the chords from `root` at step `step`, opened beside.
    ChordMenu { step: i64, root: f64 },
    /// The notes of `chord` from `root` added at absolute step `step`.
    AddChord { chord: Chord, step: i64, root: f64 },
}

/// An action of the menu of the grid's lane (a note setting drawn as bars).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneAction {
    /// The notes of this absolute step back to the default of the setting of this key.
    ResetStep(&'static str, i64),
    /// Every note of the track back to the default of the setting of this key.
    ResetAll(&'static str),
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
    /// A value typed for the segment of `lane` at `step`.
    EnterValue {
        lane: usize,
        step: u32,
    },
    /// The segment of `lane` at `step` given back to the pattern.
    Erase {
        lane: usize,
        step: u32,
    },
    /// A lane, by its index, that a control took back, played again.
    Reenable(usize),
    /// The lane of this index drawn taller, and shorter.
    Taller(usize),
    Shorter(usize),
    /// `lane` kept but not played, or played again.
    Bypass {
        lane: usize,
        is_bypassed: bool,
    },
    /// The lane of this index moved up, and down.
    MoveUp(usize),
    MoveDown(usize),
    /// Every point of the lane removed.
    Clear(usize),
    /// The lane of this index removed.
    Remove(usize),
    /// Every lane removed.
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
    /// Its settings and notes copied.
    Copy,
    /// What was copied pasted over it.
    Paste,
    /// It moved up, and down, a row.
    MoveUp,
    MoveDown,
    /// A copy of it added under it.
    Duplicate,
    /// It removed from the pattern.
    Delete,
    /// Its notes drawn at random.
    Randomize,
    /// Its notes removed.
    Clear,
    /// A switch of it: mute, solo, evolve, lock.
    Switch(TrackBox),
    /// The instrument menus that add a track, opened beside.
    AddTrack,
    /// The menu of steps per beat, opened beside.
    StepsPerBeatMenu,
    /// The menu of loop lengths, opened beside.
    LoopMenu,
    /// The track set to this many steps per beat.
    StepsPerBeat(i32),
    /// The track's loop set to this many steps.
    LoopSteps(i32),
}

impl GridAction {
    /// Whether its line opens a submenu beside the menu.
    #[must_use]
    const fn opens_submenu(self) -> bool {
        match self {
            Self::Track(_, action) => action.opens_submenu(),
            Self::Step(_, action) => matches!(action, StepAction::ChordMenu),
        }
    }
}

impl TrackAction {
    /// Whether its line opens a submenu beside the track's menu.
    #[must_use]
    const fn opens_submenu(self) -> bool {
        matches!(self, Self::Rename | Self::AddTrack | Self::StepsPerBeatMenu | Self::LoopMenu)
    }
}

/// An action of a step's menu in the grid; the zone's act on the zone drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepAction {
    /// The zone's notes copied, cut, deleted.
    CopyZone,
    CutZone,
    DeleteZone,
    /// The step's notes copied, pasted over, deleted.
    CopyNotes,
    PasteNotes,
    DeleteNotes,
    /// A note at the track's pitch on the step, which has none.
    AddNote,
    /// A note drawn at random on the step.
    RandomNote,
    /// The menu of the chords, opened beside.
    ChordMenu,
    /// The notes of the chord added on the step.
    AddChord(Chord),
}

/// An action of a sample's menu in the kit editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KitAction {
    /// The sample heard.
    Hear,
    /// Another file in its place.
    Replace,
    /// The instrument its file name gives.
    InstrumentFromName,
    /// It taken out of the kit.
    Remove,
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
    /// The control back to its default.
    Default,
    /// Its value copied.
    Copy,
    /// The value copied set on it.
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
