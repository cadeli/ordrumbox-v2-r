//! The text size the user chooses (Edit > Preferences): the scale the UI
//! starts from, a quarter of a scale unit at a time above the display's.
//! The text is drawn in fonts sized with the layout (`font.rs`: the pixel
//! font in small cells, a smooth one from 12 pixels high), so a bigger text
//! is a bigger layout: every control grows with its label and none is cut
//! short. The zoom (Ctrl++, Ctrl+-) adds to it; Ctrl+0 comes back to it.
//! Kept in `settings.json` (`textSize`).

/// The key of the text size in `settings.json`.
pub const KEY: &str = "textSize";

/// A text size: how many quarters of a scale unit it adds to the display's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextSize {
    /// The display's scale: the pixel font at its size, a capital 7 pixels high at ×1.
    #[default]
    Normal,
    /// A quarter bigger (×1.25 on a display at ×1).
    Large,
    /// A half bigger (×1.5 on a display at ×1).
    Larger,
}

impl TextSize {
    /// Every size, smallest first.
    pub const ALL: [Self; 3] = [Self::Normal, Self::Large, Self::Larger];

    /// Its place in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Normal => 0,
            Self::Large => 1,
            Self::Larger => 2,
        }
    }

    /// Quarters of a scale unit it adds to the display's scale.
    #[must_use]
    pub const fn quarters(self) -> i32 {
        match self {
            Self::Normal => 0,
            Self::Large => 1,
            Self::Larger => 2,
        }
    }

    /// Its name in `settings.json`.
    #[must_use]
    pub const fn setting(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Large => "large",
            Self::Larger => "larger",
        }
    }

    /// The size named `name` in `settings.json`.
    #[must_use]
    pub fn from_setting(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.setting() == name)
    }

    /// Its line in the preferences: its name and the scale it adds.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Large => "large (+25 %)",
            Self::Larger => "larger (+50 %)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_reads_back_its_own_name_and_grows_by_a_quarter() {
        for (i, size) in TextSize::ALL.into_iter().enumerate() {
            assert_eq!(TextSize::from_setting(size.setting()), Some(size));
            assert_eq!(size.quarters(), i32::try_from(i).unwrap());
            assert_eq!(size.index(), i);
        }
        assert_eq!(TextSize::from_setting("huge"), None);
    }
}
