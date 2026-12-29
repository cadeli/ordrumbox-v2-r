//! The colour of a track, told by its instrument: the same in every pattern,
//! song and view. Instruments of one family share a hue, in three shades.

use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::instruments::catalog;
use ordrumbox_core::names::{normalize_name, without_number};

use super::cartoon::{self, by_look, ink};
use super::{Look, Rgb, TURNS, WHITE, look, mix};

/// The colour of a track, and that of what is drawn on it in the cartoon look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackColor {
    color: Rgb,
    face: Rgb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shade {
    Plain,
    Light,
    Deep,
}

/// How far a light shade goes to white, and a deep one to the ink.
const LIGHT: f64 = 0.45;
const DEEP: f64 = 0.2;

/// The instruments of each hue, in the order of the looks' tables: those in
/// the hue itself, in its light shade and in its deep one.
const HUES: [[&[&str]; 3]; TURNS] = [
    [&["KICK"], &["GUITAR"], &[]],
    [
        &["SNARE"],
        &["RIMSHOT"],
        &["PERC", "PERCUSSIVE", "WOODBLOCK", "HI_WOODBLOCK", "LO_WOODBLOCK", "CLAVES", "CASTENET"],
    ],
    [&["CHH", "CHHK"], &["SHAKER", "MARACAS"], &["CROMAPERC", "VIBRA", "TRIANGLE"]],
    [&["OHH"], &["COWBELL"], &["TAMBOURINE", "CABA", "GUIRO"]],
    [
        &["CLAP"],
        &["CONGAS", "HI_CONGAS", "CHI_CONGAS", "OHI_CONGAS", "BONGOS", "HI_BONGOS", "TIMBAL", "HI_TIMBAL", "CUICA"],
        &["LO_CONGAS", "LO_BONGOS", "LO_TIMBAL"],
    ],
    [&["TOM", "MTOM"], &["HI_TOM"], &["LO_TOM"]],
    [&["CRASH", "CYM"], &["RIDE"], &[]],
    [&["BASS"], &["SYNTHLEAD", "SYNTH", "MELO"], &[]],
    [&["PIANO"], &["ORGAN", "STRINGS", "ENSEMBLE"], &[]],
    [
        &["BRASS", "LONGBRASS", "SHORTBRASS", "SAX", "REED", "PIPE", "WHISTLE"],
        &["SYNTHPAD"],
        &["SYNTHEFFECT", "SOUNDEFFECT", "HIT", "SCRATCH", "LOOP", "RAZOR", "ETHNIC"],
    ],
];

/// The hue and the shade of the instrument `id`.
fn place_of(id: &str) -> Option<(usize, Shade)> {
    let shades = [Shade::Plain, Shade::Light, Shade::Deep];
    HUES.iter().enumerate().find_map(|(hue, groups)| {
        let (_, shade) = groups.iter().zip(shades).find(|(ids, _)| ids.contains(&id))?;
        Some((hue, shade))
    })
}

/// The instrument a name none knows takes the colour of: its family's.
const fn stand_in(family: InstrumentFamily) -> &'static str {
    match family {
        InstrumentFamily::Hat => "CHH",
        _ => family.name(),
    }
}

impl TrackColor {
    /// The colour of the track named `name`.
    #[must_use]
    pub fn of(name: &str) -> Self {
        let normalized = normalize_name(name);
        let (hue, shade) = place_of(without_number(&normalized))
            .or_else(|| place_of(&catalog().by_track_name(&normalized)?.id))
            .or_else(|| place_of(stand_in(instrument_family(name))))
            .unwrap_or((0, Shade::Plain));
        let (base, face) = match look() {
            Look::Flat => (super::TRACKS[hue], WHITE),
            Look::Cartoon => cartoon::ROWS[hue],
        };
        match shade {
            Shade::Plain => Self { color: base, face },
            // A face made for the hue itself would be lost on its light shade.
            Shade::Light => Self { color: mix(base, WHITE, LIGHT), face: mix(base, ink(), DEEP) },
            Shade::Deep => Self { color: mix(base, ink(), DEEP), face },
        }
    }

    /// The track's own colour (its stripe, its card, its velocity bars).
    #[must_use]
    pub const fn color(self) -> Rgb {
        self.color
    }

    /// What is drawn on the track's colour (its character's face, a repeat on
    /// a step being played): `flat`, or the face's own in the cartoon look.
    #[must_use]
    pub fn face(self, flat: Rgb) -> Rgb {
        by_look(flat, self.face)
    }

    /// A plain note of the track in the grid: `flat`, or the track's own
    /// colour, which its pale steps leave to the notes.
    #[must_use]
    pub fn step_note(self, flat: Rgb) -> Rgb {
        by_look(flat, self.color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{CARTOON, LIVE, contrast, scheme, set_scheme, text};

    #[test]
    fn an_instrument_has_one_colour_however_its_track_is_named() {
        assert!(set_scheme(CARTOON));
        for (name, same) in [("kick", "KICK"), ("KICK 2", "KICK"), ("808 Kick", "KICK"), ("Rhodes", "PIANO")] {
            assert_eq!(TrackColor::of(name), TrackColor::of(same), "{name}");
        }
        assert_eq!(TrackColor::of("nothing known"), TrackColor::of("PERC"));
    }

    #[test]
    fn every_instrument_of_the_catalog_has_its_place() {
        for instrument in &catalog().instruments {
            assert!(place_of(&instrument.id).is_some(), "{}", instrument.id);
        }
    }

    #[test]
    fn a_drum_kit_and_its_band_are_told_apart_in_both_looks() {
        const BAND: [&str; 18] = [
            "KICK",
            "SNARE",
            "RIMSHOT",
            "CHH",
            "OHH",
            "CLAP",
            "COWBELL",
            "SHAKER",
            "LO_TOM",
            "TOM",
            "HI_TOM",
            "CRASH",
            "RIDE",
            "BASS",
            "SYNTHLEAD",
            "PIANO",
            "ORGAN",
            "BRASS",
        ];
        for scheme in [1, CARTOON] {
            assert!(set_scheme(scheme));
            for (i, a) in BAND.iter().enumerate() {
                assert!(BAND[i + 1..].iter().all(|b| TrackColor::of(a).color() != TrackColor::of(b).color()), "{a}");
            }
        }
    }

    #[test]
    fn the_names_and_the_faces_read_on_every_colour() {
        assert!(set_scheme(CARTOON));
        for id in HUES.iter().flatten().flat_map(|ids| ids.iter()) {
            let track = TrackColor::of(id);
            assert!(contrast(text(), track.color()) >= 4.5, "text on {id}");
            assert!(contrast(scheme().muted, track.color()) >= 2.5, "labels on {id}");
            assert!(contrast(track.face(LIVE), track.color()) >= 1.6, "the face of {id}");
        }
    }

    #[test]
    fn the_flat_look_keeps_its_own_faces_and_notes() {
        assert!(set_scheme(1));
        let kick = TrackColor::of("KICK");
        assert_eq!((kick.face(LIVE), kick.step_note(LIVE)), (LIVE, LIVE));
    }
}
