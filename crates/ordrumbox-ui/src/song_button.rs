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
    InsertMeasure,
    DeleteMeasure,
}

impl SongButton {
    /// The song card's buttons, in their order.
    pub const SONG: [Self; 4] = [Self::New, Self::Duplicate, Self::Rename, Self::Delete];
    /// The arrangement card's buttons, row by row.
    pub const ARRANGE: [[Self; 4]; 3] = [
        [Self::Loop, Self::ClearLoop, Self::Rewind, Self::Follow],
        [Self::ZoomOut, Self::ZoomIn, Self::Fit, Self::ResumeAutomation],
        [Self::ExportWav, Self::ExportStems, Self::InsertMeasure, Self::DeleteMeasure],
    ];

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
            Self::InsertMeasure => "+ MEAS",
            Self::DeleteMeasure => "- MEAS",
        }
    }
}
