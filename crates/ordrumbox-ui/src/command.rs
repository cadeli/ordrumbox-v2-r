//! The commands of the app: what the menus, their shortcuts and the buttons
//! run.

/// What a menu item (or its shortcut) does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    TrackEditor,
    NoteEditor,
    SimpleView,
    Grid,
    Orbit,
    Stage,
    /// The effects of the track edited as pedals, in the stage's place, or back.
    Pedals,
    SongView,
    PianoRoll,
    SynthEditor,
    Mixer,
    NewSong,
    RemoveSong,
    DuplicateSong,
    RenameSong,
    SongDescription,
    /// Shake it up: two parts of the song in each other's place.
    SwapParts,
    /// Shake it up: a calm moment before a part of the song.
    SurpriseBreak,
    /// Shake it up: the end of the song climbs.
    BiggerFinish,
    RenameProject,
    ProjectDescription,
    SaveProject,
    SaveProjectAs,
    LoadProject,
    ExportSong,
    ImportSong,
    ImportProject,
    Save,
    ImportMidi,
    ExportWav,
    ExportSongWav,
    ExportSongMidi,
    ExportStems,
    ExportSongStems,
    ExportMidi,
    Quit,
    Undo,
    Redo,
    CopyStep,
    CopyTrack,
    /// The zone's notes, else the cursor step's, copied and cleared.
    Cut,
    Paste,
    PasteTrack,
    ClearStep,
    ToggleAccent,
    /// Ctrl+A: every note of the pattern as a zone.
    SelectAll,
    Deselect,
    NewPattern,
    DuplicatePattern,
    RemovePattern,
    RenamePattern,
    PatternDescription,
    PatternTags,
    /// The name, description and tags in one form (the header's INFO).
    PatternInfo,
    PreviousPattern,
    NextPattern,
    TempoDown,
    TempoUp,
    LengthDown,
    LengthUp,
    /// A new track named KICK (Ctrl+T).
    AddTrack,
    /// The "add track" menus: an instrument category, then the instrument.
    ChooseTrack,
    RemoveTrack,
    NextGrid,
    ShortenLoop,
    CompactTracks,
    ClearPattern,
    GeneratePattern,
    GenerateDrums,
    GenerateBass,
    GenerateChords,
    TrackAuto,
    RandomTrack,
    PlayPattern,
    PlaySong,
    /// Home: back to the first beat or measure.
    Rewind,
    /// F8: the tempo from the time between taps.
    TapTempo,
    /// F9: a click on every beat.
    Metronome,
    Binaural,
    /// The synth's drive at the output's rate, for a slow computer.
    LowCpu,
    /// F10: every sound cut now, without stopping the transport.
    Panic,
    /// Shift+F5–F9: a Perform trigger, from the next beat or on the next loop.
    Perform(ordrumbox_core::Trigger),
    /// A stutter from the next line of its grid to the next loop.
    Stutter(ordrumbox_core::Stutter),
    /// Perform mode played by itself, loop after loop, on the pattern.
    PerformAuto,
    /// Ctrl+R: the row keys put notes on the step that plays.
    Record,
    /// Recorded notes keep the timing played, or go on the step.
    RecordTiming,
    /// Ctrl+L: the song's loop on or off, its ends kept.
    ToggleLoop,
    /// The mixer writes the song's automation lanes while it plays.
    RecordAutomation,
    /// Every automation lane a control was taken back from plays again.
    ResumeAutomation,
    /// The song's loop region removed.
    ClearLoop,
    PreviousSong,
    NextSong,
    Mute,
    Solo,
    Kit(usize),
    /// Ctrl+Shift+B: a new pattern in the chosen style.
    NewGeneratedPattern,
    /// AUTO: every track of the pattern in auto mode, or out of it.
    AutoAll,
    /// The focused track locked against the generation, or unlocked.
    LockTrack,
    PreviousKit,
    NextKit,
    KitEditor,
    /// The kit editor on the map of the sounds the track could play.
    TryOtherSounds,
    NormalizeKit,
    ExportMapping,
    /// The kit with its samples, to a folder of its own.
    ExportKitFolder,
    LoadMapping,
    AddSample,
    ReplaceSample,
    ImportFolder,
    SelectRandomPattern,
    SelectRandomKit,
    ToggleToasts,
    NextColorScheme,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ZoomToFit,
    ExportPatternJson,
    ConvertToSynth,
    AutoAssignAll,
    RandomSamples,
    PreviewTrack,
    /// Ctrl+F: the menus' commands found by typing (`menu/search.rs`).
    SearchMenus,
    Shortcuts,
    About,
    Manual,
    FactoryReset,
    /// The library written to a file of its own (`library.json` format).
    ExportLibrary,
    /// A library file in the place of the library (one undo step).
    ImportLibrary,
    /// The assets' starter library in the place of the library (one undo step).
    StarterLibrary,
    /// The demos by style, a song or a pattern loaded from them (one undo step each).
    Demos,
    /// The user's files copied to a folder of their own.
    BackUpUserData,
    /// A backup's files in the place of the user's (those moved aside).
    RestoreUserData,
    /// Another user data folder, from the next load on.
    ChangeUserFolder,
    /// Back to the default user data folder.
    DefaultUserFolder,
    /// The user data folder in the Finder or the Explorer.
    OpenUserFolder,
    CheckUpdates,
    DownloadPage,
    /// Edit > Preferences: the sound output, the MIDI input and what is shown.
    Preferences,
    /// Edit > MIDI controls: bind the knobs and pads of a MIDI controller.
    MidiControls,
    /// Edit > Quantize: the notes onto a grid.
    Quantize,
    /// Edit > Humanize: the notes a little off the grid and off their velocity.
    Humanize,
    /// F11: the window full screen, or back.
    Fullscreen,
}
