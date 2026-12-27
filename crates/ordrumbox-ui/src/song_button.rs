//! The buttons of the song panel's cards: the song card's and the
//! arrangement card's.

/// A button of the song panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SongButton {
    New,
    Duplicate,
    Rename,
    Delete,
    Loop,
    ClearLoop,
    Rewind,
    Follow,
    ZoomOut,
    ZoomIn,
    Fit,
    ResumeAutomation,
    ExportWav,
    ExportStems,
    ExportMidi,
    InsertMeasure,
    DeleteMeasure,
    /// Shake it up: two parts in each other's place.
    SwapParts,
    /// Shake it up: a break before a part.
    Break,
    /// Shake it up: an end that climbs.
    Finish,
}

impl SongButton {
    /// The song card's buttons, in their order.
    pub const SONG: [Self; 4] = [Self::New, Self::Duplicate, Self::Rename, Self::Delete];
    /// The arrangement card's first row: the loop and the view's start, then the view.
    pub const ARRANGE_FIRST_ROW: [[Self; 4]; 2] = [
        [Self::Loop, Self::ClearLoop, Self::Rewind, Self::Follow],
        [Self::ZoomOut, Self::ZoomIn, Self::Fit, Self::ResumeAutomation],
    ];
    /// Its second row: the exports and the shake-ups, the measures between them.
    pub const EXPORTS: [Self; 3] = [Self::ExportWav, Self::ExportStems, Self::ExportMidi];
    pub const MEASURES: [Self; 2] = [Self::InsertMeasure, Self::DeleteMeasure];
    pub const SHAKE: [Self; 3] = [Self::SwapParts, Self::Break, Self::Finish];

    /// The arrangement card's buttons, row by row.
    pub fn arrange() -> impl Iterator<Item = Self> {
        let first = Self::ARRANGE_FIRST_ROW.into_iter().flatten();
        first.chain(Self::EXPORTS).chain(Self::MEASURES).chain(Self::SHAKE)
    }

    /// The text on the button.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::New => "NEW",
            Self::Duplicate => "DUP",
            Self::Rename => "REN",
            Self::Delete => "DEL",
            Self::Loop => "LOOP",
            Self::ClearLoop => "CLEAR",
            Self::Rewind => "REWIND",
            Self::Follow => "FOLLOW",
            Self::ZoomOut => "ZOOM -",
            Self::ZoomIn => "ZOOM +",
            Self::Fit => "FIT",
            Self::ResumeAutomation => "RESUME",
            Self::ExportWav => "WAV",
            Self::ExportStems => "STEMS",
            Self::ExportMidi => "MIDI",
            Self::InsertMeasure => "+ MEAS",
            Self::DeleteMeasure => "- MEAS",
            Self::SwapParts => "PARTS",
            Self::Break => "BREAK",
            Self::Finish => "FINISH",
        }
    }
}
