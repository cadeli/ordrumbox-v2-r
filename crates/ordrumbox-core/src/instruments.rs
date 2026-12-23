//! The instrument catalog: canonical instrument ids (`KICK`, `OHH`, `CONGAS`…)
//! with their name patterns, words, substitutes and GM MIDI mapping, and the
//! lookups the app makes with them (sound auto-assignment, MIDI
//! files, kit import).
//!
//! Everything the detection knows is data, in `data/instruments.json`, which is
//! edited by hand (`DEVELOPMENT.md`, "Instrument catalog"); this module only reads it
//! and applies its rules.
// audit: allow(function size): `from_json` reads the catalog's fields one after the other.

use std::sync::OnceLock;

use crate::json::{self, Value};
use crate::names::{normalize_name, without_number};
use crate::record::JsonField;

pub use detect::pattern_matches;

mod detect;

/// What a kit file writes as the instrument (`key`) of a sample of none
/// the catalog knows; read back as no instrument.
pub const NOT_FOUND: &str = "NOT_FOUND";

/// One MIDI mapping of an instrument.
#[derive(Debug, Clone, PartialEq)]
pub struct MidiMapping {
    /// 0-based; the GM drum channel when the catalog names none.
    pub channel: u8,
    /// GM name ("Closed Hi-Hat", "Acoustic Bass").
    pub name: String,
    /// Drum note (key-based mapping).
    pub key: Option<u8>,
    /// GM program, 0-based (melodic mapping).
    pub program: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Instrument {
    pub id: String,
    /// A drum: its own sample, on the drum channel.
    pub is_drum: bool,
    /// Plays notes (a bass, a lead, a pitched bell): with no sample of its own, a synth preset.
    pub is_melodic: bool,
    /// The instrument this one is a variant of (`TOM` for `HI_TOM`), and the
    /// qualifier that picks it (`HI`).
    pub variant_of: Option<String>,
    pub qualifier: Option<String>,
    /// Name patterns (a small regex dialect: `.`, `*`, `?`), whole name, any case.
    pub synonyms: Vec<String>,
    /// Words that name it like its id: other names ("Rhodes"), short spellings
    /// ("shkr"), phrases ("BASS DRUM").
    pub words: Vec<String>,
    /// Words that name it only when no other word of the name names anything ("Stab").
    pub weak_words: Vec<String>,
    /// Ways of playing another instrument that name this one ("Snare Rim" is a rimshot).
    pub articulations: Vec<String>,
    /// Category prefixes of synth patch names ("LD Supersaw").
    pub patch_prefixes: Vec<String>,
    /// Ids to fall back on, in order.
    pub substitutes: Vec<String>,
    pub midi: Vec<MidiMapping>,
}

impl Instrument {
    /// The GM drum key its notes are written and sent on, for one that has
    /// some (a percussion no sample of its own names included).
    #[must_use]
    pub fn gm_drum_key(&self) -> Option<u8> {
        self.midi.iter().find_map(|m| m.key)
    }
}

/// Instruments with an open and a closed sound.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenClosed {
    pub members: Vec<String>,
    pub open: String,
    pub closed: String,
    /// What a GM name that states neither plays (a hi-hat is closed).
    pub neutral: Option<String>,
}

/// Whether a sound is open or closed (a hi-hat, a conga).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Openness {
    Open,
    Closed,
}

/// A kit's file named `word` alone is `id` when another file of the kit is `beside`.
#[derive(Debug, Clone, PartialEq)]
pub struct KitContext {
    pub word: String,
    pub beside: String,
    pub id: String,
}

/// The catalog.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Catalog {
    /// In catalog order: the first one that fits wins.
    pub instruments: Vec<Instrument>,
    /// Category names and their ids, in the order the "add track" menus list them.
    pub categories: Vec<(String, Vec<String>)>,
    /// Words that pick a variant (`LOW` is `LO`).
    pub qualifiers: Vec<(String, String)>,
    pub openness: Vec<(String, Openness)>,
    pub open_closed: Vec<OpenClosed>,
    /// Words that count last, and the id one of them names then (`BELL` is `CROMAPERC`).
    pub generic_words: Vec<(String, Option<String>)>,
    pub kit_context: Vec<KitContext>,
    /// GM program names, by program number.
    pub program_names: Vec<(u8, String)>,
    /// GM drum names, by note.
    pub drum_names: Vec<(u8, String)>,
    /// The words of each instrument's id, in the order of `instruments`, qualifier
    /// and openness words left out: read for every name detected, worked out once.
    id_words: Vec<Vec<String>>,
    /// The words of each GM name of each instrument, as `id_words`.
    gm_name_words: Vec<Vec<Vec<String>>>,
}

// audit: allow(globals): the catalog is a constant, parsed once from a file built into
// the program and only read after; `const` cannot parse it.
/// The catalog of the app (parsed once).
#[expect(clippy::expect_used, reason = "a file built in, read by the tests")]
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let value = json::parse(include_str!("../data/instruments.json")).expect("data/instruments.json parses");
        Catalog::from_json(&value)
    })
}

/// The text of `v`'s field `key`, if it is one.
fn str_of(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// The texts of the array `v`, what is not one left out.
fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).unwrap_or_default().iter().filter_map(Value::as_str).map(str::to_owned).collect()
}

/// The keys and values of the object `v`, none if it is not one.
fn entries(v: Option<&Value>) -> Vec<(&str, &Value)> {
    let Some(object) = v.and_then(Value::as_object) else { return Vec::new() };
    object.iter().collect()
}

/// The GM names of the object `value`, keyed by their number.
fn names(value: Option<&Value>) -> Vec<(u8, String)> {
    entries(value).into_iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?.to_owned()))).collect()
}

/// A MIDI data byte (a channel, a key, a program): a whole number, 0–127.
fn midi_byte(value: Option<&Value>) -> Option<u8> {
    value.and_then(i32::from_json).and_then(|n| u8::try_from(n).ok()).filter(|&n| n < 128)
}

impl Catalog {
    /// The catalog of `instruments.json`; what cannot be read is left out.
    #[must_use]
    pub fn from_json(value: &Value) -> Self {
        let instruments = value
            .get("instruments")
            .and_then(Value::as_array)
            .unwrap_or_default()
            .iter()
            // An entry without an id names no instrument: left out.
            .filter_map(|i| {
                Some(Instrument {
                    id: str_of(i, "id")?,
                    is_drum: i.get("drum").and_then(Value::as_bool) == Some(true),
                    is_melodic: i.get("melodic").and_then(Value::as_bool) == Some(true),
                    variant_of: str_of(i, "variantOf"),
                    qualifier: str_of(i, "qualifier"),
                    synonyms: strings(i.get("synonyms")),
                    words: strings(i.get("words")),
                    weak_words: strings(i.get("weakWords")),
                    articulations: strings(i.get("articulations")),
                    patch_prefixes: strings(i.get("patchPrefixes")),
                    substitutes: strings(i.get("subst")),
                    midi: i
                        .get("midi")
                        .and_then(Value::as_array)
                        .unwrap_or_default()
                        .iter()
                        .map(|m| MidiMapping {
                            channel: midi_byte(m.get("channel")).unwrap_or(crate::midi_keys::DRUM_CHANNEL),
                            name: str_of(m, "name").unwrap_or_default(),
                            key: midi_byte(m.get("key")),
                            program: midi_byte(m.get("program")),
                        })
                        .collect(),
                })
            })
            .collect();
        let list = |key: &str| value.get(key).and_then(Value::as_array).unwrap_or_default();
        let mut catalog = Self {
            instruments,
            categories: list("categories")
                .iter()
                .map(|c| (str_of(c, "name").unwrap_or_default(), strings(c.get("ids"))))
                .collect(),
            qualifiers: entries(value.get("qualifiers"))
                .into_iter()
                .filter_map(|(w, q)| Some((w.to_owned(), q.as_str()?.to_owned())))
                .collect(),
            openness: entries(value.get("openness"))
                .into_iter()
                .filter_map(|(w, o)| match o.as_str()? {
                    "open" => Some((w.to_owned(), Openness::Open)),
                    "closed" => Some((w.to_owned(), Openness::Closed)),
                    _ => None,
                })
                .collect(),
            open_closed: list("openClosed")
                .iter()
                .map(|o| OpenClosed {
                    members: strings(o.get("members")),
                    open: str_of(o, "open").unwrap_or_default(),
                    closed: str_of(o, "closed").unwrap_or_default(),
                    neutral: str_of(o, "neutral"),
                })
                .collect(),
            generic_words: entries(value.get("genericWords"))
                .into_iter()
                .map(|(w, id)| (w.to_owned(), id.as_str().map(str::to_owned)))
                .collect(),
            kit_context: list("kitContext")
                .iter()
                .map(|k| KitContext {
                    word: str_of(k, "word").unwrap_or_default(),
                    beside: str_of(k, "beside").unwrap_or_default(),
                    id: str_of(k, "is").unwrap_or_default(),
                })
                .collect(),
            program_names: names(value.get("gmProgramNames")),
            drum_names: names(value.get("gmDrumNames")),
            id_words: Vec::new(),
            gm_name_words: Vec::new(),
        };
        catalog.id_words = catalog.instruments.iter().map(|i| catalog.core_words(&i.id)).collect();
        catalog.gm_name_words =
            catalog.instruments.iter().map(|i| i.midi.iter().map(|m| catalog.core_words(&m.name)).collect()).collect();
        catalog
    }

    /// The instrument with this id (any case).
    pub fn by_id(&self, id: &str) -> Option<&Instrument> {
        self.instruments.iter().find(|i| i.id.eq_ignore_ascii_case(id))
    }

    /// The instrument with exactly this id (case-sensitive).
    pub fn by_exact_id(&self, id: &str) -> Option<&Instrument> {
        self.instruments.iter().find(|i| i.id == id)
    }

    /// The first instrument with a pattern matching the whole `name`.
    pub fn by_name(&self, name: &str) -> Option<&Instrument> {
        self.instruments.iter().find(|i| i.synonyms.iter().any(|s| pattern_matches(s, name)))
    }

    /// The instrument a track named `name` plays in MIDI: the one whose id it
    /// is, its number left out (`RIMSHOT 2`), else the first with a pattern
    /// matching it. An id with no place in MIDI is looked for by its patterns too.
    #[must_use]
    pub fn by_track_name(&self, name: &str) -> Option<&Instrument> {
        let name = normalize_name(name);
        let id = without_number(&name);
        self.by_exact_id(id).filter(|i| !i.midi.is_empty()).or_else(|| self.by_name(&name))
    }

    /// The category an id is in.
    pub fn category_of(&self, id: &str) -> Option<&str> {
        self.categories.iter().find(|(_, ids)| ids.iter().any(|i| i == id)).map(|(name, _)| name.as_str())
    }

    /// The instrument mapped to `key` on MIDI `channel`.
    pub fn by_midi_key(&self, channel: u8, key: u8) -> Option<&Instrument> {
        self.instruments.iter().find(|i| i.midi.iter().any(|m| m.channel == channel && m.key == Some(key)))
    }

    /// The instrument for GM `program`: a direct mapping, else the program's GM
    /// name matched by pattern or by mapping name.
    pub fn by_program(&self, program: u8) -> Option<&Instrument> {
        if let Some(found) = self.instruments.iter().find(|i| i.midi.iter().any(|m| m.program == Some(program))) {
            return Some(found);
        }
        let gm = &self.program_names.iter().find(|(p, _)| *p == program)?.1;
        self.by_name(gm)
            .or_else(|| self.instruments.iter().find(|i| i.midi.iter().any(|m| m.name.eq_ignore_ascii_case(gm))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_the_catalog_names_exists() {
        let c = catalog();
        let exists = |id: &str| assert!(c.by_exact_id(id).is_some(), "{id}");
        for i in &c.instruments {
            i.substitutes.iter().for_each(|s| exists(s));
            if let Some(q) = &i.qualifier {
                assert!(c.qualifiers.iter().any(|(_, v)| v == q), "{}: {q}", i.id);
            }
        }
        for pair in &c.open_closed {
            pair.members.iter().chain([&pair.open, &pair.closed]).chain(&pair.neutral).for_each(|s| exists(s));
        }
        c.generic_words.iter().filter_map(|(_, id)| id.as_deref()).for_each(exists);
        for k in &c.kit_context {
            exists(&k.beside);
            exists(&k.id);
        }
        assert_eq!(c.category_of("HI_TOM"), Some("Toms"));
    }

    #[test]
    fn catalog_loads() {
        let c = catalog();
        assert_eq!(c.instruments.len(), 65);
        assert_eq!(c.by_id("ohh").map(|i| i.id.as_str()), Some("OHH"));
        assert_eq!(c.program_names.len(), 128);
    }

    #[test]
    fn every_instrument_is_in_one_category() {
        let listed: Vec<&str> =
            catalog().categories.iter().flat_map(|(_, ids)| ids.iter().map(String::as_str)).collect();
        for instrument in &catalog().instruments {
            let count = listed.iter().filter(|id| **id == instrument.id).count();
            assert_eq!(count, 1, "{}", instrument.id);
        }
        assert_eq!(listed.len(), catalog().instruments.len(), "no id outside the catalog");
    }
}
