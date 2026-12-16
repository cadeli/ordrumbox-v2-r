//! The drum taxonomy: where a canonical drum
//! name sits in the stereo field, and which coarse type a track name belongs to.

use crate::instruments::catalog;
use crate::names::normalize_name;

/// Coarse instrument family of a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstrumentFamily {
    Kick,
    Snare,
    Hat,
    Clap,
    Cowbell,
    Perc,
    Bass,
    Piano,
    Organ,
}

impl InstrumentFamily {
    /// BASS, PIANO and ORGAN tracks are melodic (auto-generation, empty-track pruning).
    #[must_use]
    pub const fn is_melodic(self) -> bool {
        matches!(self, Self::Bass | Self::Piano | Self::Organ)
    }

    /// HAT, CLAP, COWBELL and PERC: the drums other than the kick and the
    /// snare, which a loop can lose without being missed (perform moves).
    #[must_use]
    pub const fn is_secondary_drum(self) -> bool {
        matches!(self, Self::Hat | Self::Clap | Self::Cowbell | Self::Perc)
    }

    /// KICK, SNARE, HAT, CLAP, COWBELL and PERC: what the drum generation covers (`DRUM_TYPES`).
    #[must_use]
    pub const fn is_drum(self) -> bool {
        !self.is_melodic()
    }

    /// The family's name in files (`"KICK"`, `"HAT"`…).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Kick => "KICK",
            Self::Snare => "SNARE",
            Self::Hat => "HAT",
            Self::Clap => "CLAP",
            Self::Cowbell => "COWBELL",
            Self::Perc => "PERC",
            Self::Bass => "BASS",
            Self::Piano => "PIANO",
            Self::Organ => "ORGAN",
        }
    }
}

/// Canonical names: `(name, default pan, family)`.
const TRACK_FAMILIES: [(&str, f64, InstrumentFamily); 8] = [
    ("KICK", 0.0, InstrumentFamily::Kick),
    ("SNARE", 0.3, InstrumentFamily::Snare),
    ("TOM", 0.5, InstrumentFamily::Perc),
    ("CLAP", -0.4, InstrumentFamily::Clap),
    ("COWBELL", 0.4, InstrumentFamily::Cowbell),
    ("CHH", -0.3, InstrumentFamily::Hat),
    ("OHH", -0.2, InstrumentFamily::Hat),
    ("CRASH", 1.0, InstrumentFamily::Perc),
];

/// Default pan of a track from its name (`"KICK"`, `"OHH"`…, trimmed, in
/// any case), 0 for any other name.
pub fn pan_from_track_name(name: &str) -> f64 {
    let name = normalize_name(name);
    TRACK_FAMILIES.iter().find(|(canonical, _, _)| *canonical == name).map_or(0.0, |&(_, pan, _)| pan)
}

/// Whether a track named `name` starts mono: a bass line plays one note at a time.
pub fn mono_from_track_name(name: &str) -> bool {
    instrument_family(name) == InstrumentFamily::Bass
}

/// The choke group the hi-hats start in.
pub const HAT_CHOKE_GROUP: i32 = 1;

/// The choke group a track named `name` starts in: the hi-hats share one,
/// so that a closed hat cuts an open one.
pub fn choke_group_from_track_name(name: &str) -> Option<i32> {
    (instrument_family(name) == InstrumentFamily::Hat).then_some(HAT_CHOKE_GROUP)
}

/// The substring rules of [`instrument_family`], in order: a name that holds
/// one of the parts, or as whole words one of the words the instrument
/// catalog gives the id (`BASS DRUM` for `KICK`, `RHODES` for `PIANO`), is of
/// the family.
const FAMILY_RULES: [(&str, &[&str], InstrumentFamily); 9] = [
    ("KICK", &["KICK", "BD"], InstrumentFamily::Kick),
    ("SNARE", &["SNARE", "SD"], InstrumentFamily::Snare),
    ("CHH", &["OHH", "HAT", "CHH"], InstrumentFamily::Hat),
    ("CLAP", &["CLAP", "CLP", "CP"], InstrumentFamily::Clap),
    ("BASS", &["BASS"], InstrumentFamily::Bass),
    ("PIANO", &["PIANO"], InstrumentFamily::Piano),
    ("COWBELL", &["COWBELL", "COW"], InstrumentFamily::Cowbell),
    ("ORGAN", &["ORGAN"], InstrumentFamily::Organ),
    ("SYNTH", &["SYNTH"], InstrumentFamily::Bass),
];

/// Coarse family of a track: the canonical names first, then substring rules for
/// names like `"808 KICK"` or `"SYNTH BASS"`. A name none of them knows is a
/// percussion, unless the instrument catalog says it plays notes (`STRINGS`,
/// `BRASS`, `GUITAR`…): it then plays the chords' line, as a piano.
pub fn instrument_family(name: &str) -> InstrumentFamily {
    let name = normalize_name(name);
    if let Some(&(_, _, family)) = TRACK_FAMILIES.iter().find(|(canonical, _, _)| *canonical == name) {
        return family;
    }
    // The name's words, each between spaces: a catalog word matches whole
    // words only (`CLAV` is not in `CLAVES`).
    let spaced = format!(
        " {} ",
        name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
    );
    let has_word = |word: &String| spaced.contains(&format!(" {word} "));
    let words = |id: &str| catalog().by_exact_id(id).map_or(&[][..], |instrument| instrument.words.as_slice());
    let rule = FAMILY_RULES
        .iter()
        .find(|(id, parts, _)| parts.iter().any(|part| name.contains(part)) || words(id).iter().any(has_word));
    if let Some(&(_, _, family)) = rule {
        family
    } else if catalog().by_name(&name).is_some_and(|instrument| instrument.is_melodic) {
        InstrumentFamily::Piano
    } else {
        InstrumentFamily::Perc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pan_follows_the_name() {
        assert_eq!(pan_from_track_name("SNARE"), 0.3);
        assert_eq!(pan_from_track_name("CRASH"), 1.0);
        assert_eq!(pan_from_track_name(" snare "), 0.3, "the name as the other rules read it");
        assert_eq!(pan_from_track_name("KICK_01"), 0.0);
    }

    #[test]
    fn type_from_name() {
        assert_eq!(instrument_family("tom"), InstrumentFamily::Perc);
        assert_eq!(instrument_family("808 KICK"), InstrumentFamily::Kick);
        assert_eq!(instrument_family("Synth Bass"), InstrumentFamily::Bass);
        assert_eq!(instrument_family("SYNTH LEAD"), InstrumentFamily::Bass);
        assert_eq!(instrument_family("RIDE"), InstrumentFamily::Perc);
        assert_eq!(instrument_family("BASS DRUM"), InstrumentFamily::Kick);
        assert_eq!(instrument_family("Acoustic Bass Drum"), InstrumentFamily::Kick);
        assert_eq!(instrument_family("BASSDRUM 2"), InstrumentFamily::Kick);
        assert!(!mono_from_track_name("BASS DRUM"));
        assert_eq!(instrument_family("RHODES"), InstrumentFamily::Piano);
        assert_eq!(instrument_family("CLAVES"), InstrumentFamily::Perc, "CLAV is a word of PIANO, not a part");
        for melodic in ["STRINGS", "BRASS", "GUITAR", "SAX", "Flute"] {
            assert!(instrument_family(melodic).is_melodic(), "{melodic}: the catalog says it plays notes");
        }
        assert!(instrument_family("PIANO").is_melodic());
        assert!(!instrument_family("CHH").is_melodic());
        assert!(instrument_family("COWBELL").is_drum());
        assert_eq!(instrument_family("OPEN HAT").name(), "HAT");
    }
}
