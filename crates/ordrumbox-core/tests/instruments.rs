//! Catalog lookups, as explicit tables.
//!
//! A row that changes is a change of behaviour (`DEVELOPMENT.md`, "Snapshots").

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use ordrumbox_core::instruments::{Instrument, catalog};

fn id(found: Option<&Instrument>) -> Option<&str> {
    found.map(|i| i.id.as_str())
}

/// A name, then what `by_id`, `by_name` and `from_file_name` find for it.
type Lookup = (&'static str, Option<&'static str>, Option<&'static str>, Option<&'static str>);

#[rustfmt::skip]
const LOOKUPS: &[Lookup] = &[
    ("KICK_01", None, Some("KICK"), Some("KICK")),
    ("SNARE", Some("SNARE"), Some("SNARE"), Some("SNARE")),
    ("RIM", None, Some("RIMSHOT"), Some("RIMSHOT")),
    ("CLAP", Some("CLAP"), Some("CLAP"), Some("CLAP")),
    ("COWBELL", Some("COWBELL"), Some("COWBELL"), Some("COWBELL")),
    ("CHH", Some("CHH"), Some("CHH"), Some("CHH")),
    ("OHH", Some("OHH"), Some("OHH"), Some("OHH")),
    ("CRASH", Some("CRASH"), Some("CRASH"), Some("CRASH")),
    ("KICK", Some("KICK"), Some("KICK"), Some("KICK")),
    ("TOM", Some("TOM"), Some("TOM"), Some("TOM")),
    ("CONGAS", Some("CONGAS"), Some("CONGAS"), Some("CONGAS")),
    ("LO_CONGAS", Some("LO_CONGAS"), Some("CONGAS"), Some("LO_CONGAS")),
    ("TAMBOURINE", Some("TAMBOURINE"), Some("TAMBOURINE"), Some("TAMBOURINE")),
    ("BASS", Some("BASS"), Some("BASS"), Some("BASS")),
    ("HIT", Some("HIT"), None, Some("HIT")),
    ("RIMSHOT", Some("RIMSHOT"), Some("HIT"), Some("RIMSHOT")),
    ("PIANO", Some("PIANO"), Some("PIANO"), Some("PIANO")),
    ("MTOM", Some("MTOM"), Some("MTOM"), Some("MTOM")),
    ("LO_TOM", Some("LO_TOM"), Some("LO_TOM"), Some("LO_TOM")),
    ("GUITAR", Some("GUITAR"), Some("GUITAR"), Some("GUITAR")),
    ("SYNTHLEAD", Some("SYNTHLEAD"), Some("SYNTHLEAD"), Some("SYNTHLEAD")),
    ("BRASS", Some("BRASS"), Some("BRASS"), Some("BRASS")),
    ("STRING", None, Some("STRINGS"), Some("ENSEMBLE")),
    ("ORGAN", Some("ORGAN"), Some("ORGAN"), Some("ORGAN")),
    ("RIDE", Some("RIDE"), Some("RIDE"), Some("RIDE")),
    ("SIDE", None, Some("RIMSHOT"), Some("RIMSHOT")),
    ("CRASH2", None, Some("CRASH"), Some("CRASH")),
    ("HI_TOM", Some("HI_TOM"), Some("HI_TOM"), Some("HI_TOM")),
    ("kick_01", None, Some("KICK"), Some("KICK")),
    ("Kick 2", None, Some("KICK"), Some("KICK")),
    ("BD", None, Some("KICK"), Some("KICK")),
    ("bd808", None, Some("KICK"), Some("KICK")),
    ("HH open", None, Some("CHH"), Some("OHH")),
    // A hat that says nothing of its openness is a closed one.
    ("hat", None, Some("CHH"), Some("CHH")),
    ("open-hat", None, Some("CHH"), Some("OHH")),
    ("Tambourine", Some("TAMBOURINE"), Some("TAMBOURINE"), Some("TAMBOURINE")),
    ("xyz", None, None, None),
    ("", None, None, None),
    ("e guitar", None, Some("GUITAR"), Some("GUITAR")),
    // A snare's rim is a rimshot.
    ("Snare Rim", None, Some("RIMSHOT"), Some("RIMSHOT")),
    // LOW then TOM is no synonym of LO_TOM: the name finds the tom, and LOW
    // picks its variant.
    ("LOW TOM", None, Some("TOM"), Some("LO_TOM")),
    // TOM then HI is a synonym of HI_TOM (`.*TOM.*HI.*`).
    ("tom_hi", None, Some("HI_TOM"), Some("HI_TOM")),
    // The closest GM name: "Low Conga", not "Mute Hi Conga".
    ("conga low", None, Some("CONGAS"), Some("LO_CONGAS")),
    ("Shaker", Some("SHAKER"), Some("SHAKER"), Some("SHAKER")),
    ("piano chords", None, Some("PIANO"), Some("PIANO")),
    ("SUB BASS", None, Some("BASS"), Some("BASS")),
    ("clap_2", None, Some("CLAP"), Some("CLAP")),
    ("Maracas", Some("MARACAS"), Some("MARACAS"), Some("MARACAS")),
    ("woodblock", None, Some("RIMSHOT"), Some("HI_WOODBLOCK")),
    // BELL counts last: a GM "Ride Bell" is no percussion.
    ("COW BELL", None, Some("COWBELL"), Some("COWBELL")),
    ("Ride", Some("RIDE"), Some("RIDE"), Some("RIDE")),
    ("crash cymbal", None, Some("CRASH"), Some("CRASH")),
    ("china", None, Some("CRASH"), Some("CRASH")),
    ("FX riser", None, Some("SOUNDEFFECT"), Some("SOUNDEFFECT")),
    // VOX is read as ENSEMBLE.
    ("vox", None, None, Some("ENSEMBLE")),
    ("Électro kick", None, Some("KICK"), Some("KICK")),
    ("SAX", Some("SAX"), Some("SAX"), Some("SAX")),
    ("mt", None, Some("MTOM"), Some("MTOM")),
];

/// The instruments `by_id` finds that are not drums.
const MELODIC: [&str; 7] = ["BASS", "BRASS", "GUITAR", "ORGAN", "PIANO", "SAX", "SYNTHLEAD"];

#[test]
fn lookups_find_the_listed_instruments() {
    let c = catalog();
    for &(name, by_id, by_name, from_file_name) in LOOKUPS {
        assert_eq!(id(c.by_id(name)), by_id, "by_id({name:?})");
        if let Some(found) = c.by_id(name) {
            assert_eq!(found.is_drum, !MELODIC.contains(&found.id.as_str()), "{name:?} is a drum");
        }
        assert_eq!(id(c.by_name(name)), by_name, "by_name({name:?})");
        assert_eq!(id(c.from_file_name(name)), from_file_name, "from_file_name({name:?})");
    }
}

/// The GM drum keys (channel 10) the catalog knows; every other key finds nothing.
const DRUM_KEYS: &[(u8, &str)] = &[
    (36, "KICK"),
    (37, "RIMSHOT"),
    (38, "SNARE"),
    (39, "CLAP"),
    (40, "SNARE"),
    (41, "LO_TOM"),
    (42, "CHH"),
    (43, "LO_TOM"),
    (44, "CHHK"),
    (45, "LO_TOM"),
    (46, "OHH"),
    (47, "MTOM"),
    (48, "MTOM"),
    (49, "CRASH"),
    (50, "HI_TOM"),
    (51, "RIDE"),
    (52, "CRASH"),
    (53, "RIDE"),
    (54, "TAMBOURINE"),
    (55, "CRASH"),
    (56, "COWBELL"),
    (58, "PERC"),
    (60, "BONGOS"),
    (61, "LO_BONGOS"),
    (62, "CHI_CONGAS"),
    (63, "CONGAS"),
    (64, "LO_CONGAS"),
    (65, "HI_TIMBAL"),
    (66, "LO_TIMBAL"),
    (67, "PERC"),
    (68, "PERC"),
    (69, "CABA"),
    (70, "MARACAS"),
    (71, "WHISTLE"),
    (72, "PERC"),
    (73, "GUIRO"),
    (74, "GUIRO"),
    (75, "CLAVES"),
    (76, "HI_WOODBLOCK"),
    (77, "LO_WOODBLOCK"),
    (78, "CUICA"),
    (79, "CUICA"),
    (80, "TRIANGLE"),
    (81, "TRIANGLE"),
];

/// The instrument of each GM program, eight a family.
const PROGRAMS: [&str; 128] = [
    "PIANO",
    "PIANO",
    "PIANO",
    "PIANO",
    "PIANO",
    "PIANO",
    "PIANO",
    "CLAVES",
    "CROMAPERC",
    "CROMAPERC",
    "CROMAPERC",
    "CROMAPERC",
    "CROMAPERC",
    "CROMAPERC",
    "COWBELL",
    "CROMAPERC",
    "ORGAN",
    "MELO",
    "ORGAN",
    "ORGAN",
    "ORGAN",
    "ORGAN",
    "ORGAN",
    "ORGAN",
    "GUITAR",
    "GUITAR",
    "GUITAR",
    "GUITAR",
    "GUITAR",
    "GUITAR",
    "GUITAR",
    "GUITAR",
    "BASS",
    "BASS",
    "BASS",
    "BASS",
    "BASS",
    "BASS",
    "BASS",
    "BASS",
    "STRINGS",
    "STRINGS",
    "STRINGS",
    "BASS",
    "STRINGS",
    "STRINGS",
    "STRINGS",
    "STRINGS",
    "ENSEMBLE",
    "ENSEMBLE",
    "STRINGS",
    "STRINGS",
    "ENSEMBLE",
    "ENSEMBLE",
    "ENSEMBLE",
    "ENSEMBLE",
    "BRASS",
    "BRASS",
    "BRASS",
    "BRASS",
    "BRASS",
    "LONGBRASS",
    "BRASS",
    "SHORTBRASS",
    "SAX",
    "SAX",
    "SAX",
    "SAX",
    "REED",
    "BRASS",
    "BASS",
    "REED",
    "PIPE",
    "PIPE",
    "PIPE",
    "PIPE",
    "PIPE",
    "PIPE",
    "WHISTLE",
    "PIPE",
    "SYNTHLEAD",
    "SYNTHLEAD",
    "SYNTHLEAD",
    "SYNTHLEAD",
    "SYNTHLEAD",
    "ENSEMBLE",
    "SYNTHLEAD",
    "BASS",
    "SYNTHPAD",
    "SYNTHPAD",
    "SYNTHLEAD",
    "ENSEMBLE",
    "SYNTHPAD",
    "SYNTHPAD",
    "SYNTHPAD",
    "SYNTHPAD",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "ETHNIC",
    "ETHNIC",
    "ETHNIC",
    "ETHNIC",
    "ETHNIC",
    "ETHNIC",
    "ETHNIC",
    "ETHNIC",
    "COWBELL",
    "COWBELL",
    "PERCUSSIVE",
    "RIMSHOT",
    "PERCUSSIVE",
    "MELO",
    "CASTENET",
    "SCRATCH",
    "GUITAR",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "SOUNDEFFECT",
    "HIT",
];

#[test]
fn midi_keys_and_programs_find_the_listed_instruments() {
    let c = catalog();
    for key in 0..128_u8 {
        let want = DRUM_KEYS.iter().find(|(k, _)| *k == key).map(|(_, id)| *id);
        assert_eq!(id(c.by_midi_key(9, key)), want, "drum key {key}");
        assert_eq!(id(c.by_midi_key(0, key)), None, "key {key} off the drum channel");
    }
    for (program, want) in (0..).zip(PROGRAMS) {
        assert_eq!(id(c.by_program(program)), Some(want), "program {program}");
    }
}
