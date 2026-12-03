//! Drum kits (`assets/data/kits.json`), their decoded samples, and which
//! sample each track plays.

use std::sync::Arc;

use ordrumbox_core::instruments::NOT_FOUND;
use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::num::db_to_gain;
use ordrumbox_core::{Issue, refusal};
use ordrumbox_dsp::{SampleBuffer, SampleShape};

use crate::wav;

pub mod edit;

/// The peak level of a kit's samples, dB.
pub const KIT_PEAK_DB: f64 = -3.0;
/// Decay used when a kit gives none, ms.
pub const DEFAULT_DECAY_MS: f64 = 500.0;
/// Attack used when a kit gives none, ms.
pub const DEFAULT_ATTACK_MS: f64 = 5.0;

/// One sample of a kit, as listed in drumkits.json.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KitSample {
    /// Matching key, the instrument the sample is: `KICK`, `SNARE`,
    /// `CHH`…; `None` when it is none the catalog knows.
    pub key: Option<String>,
    pub display_name: String,
    /// Path under `assets/kits/` (or the user's samples folder), also the
    /// sample id tracks refer to.
    pub path: String,
    /// Decay to -60 dB, ms, when the kit sets one (see [`KitSample::decay_ms`]).
    pub decay_ms: Option<f64>,
    /// MIDI note the sample sounds at unpitched (`rootMidi`), when known:
    /// the note MIDI files map pitch 0 to.
    pub root_midi: Option<f64>,
    /// Peak level the kit measured, dB (`peakDb`), kept as written.
    pub peak_db: Option<f64>,
    /// Where reading starts, ms into the sample.
    pub start_ms: f64,
    /// Where reading ends, ms into the sample, when the kit sets one: else the sample's end.
    pub end_ms: Option<f64>,
    /// Read the region backwards.
    pub reverse: bool,
    /// Read the region over and over until the decay ends it (`loop`).
    pub looping: bool,
    /// Where the loop starts and ends, ms into the sample, when the kit sets
    /// them (`loopStart`, `loopEnd`): else the region's start and end.
    pub loop_start_ms: Option<f64>,
    pub loop_end_ms: Option<f64>,
    /// Attack, ms, when the kit sets one (see [`KitSample::attack_ms`]).
    pub attack_ms: Option<f64>,
    /// Time kept at the peak before the decay, ms.
    pub hold_ms: f64,
    /// Hold the peak until the note ends, the decay then being its release (`gate`).
    pub gated: bool,
    /// Gain trim, dB (`gainDb`).
    pub gain_db: f64,
    /// Transposition, semitones.
    pub transpose: f64,
    /// Other keys of the entry, written back as they came.
    pub extra: Object,
}

impl KitSample {
    /// Decay to -60 dB, ms (500 when the kit sets none).
    pub fn decay_ms(&self) -> f64 {
        self.decay_ms.unwrap_or(DEFAULT_DECAY_MS)
    }

    /// Attack, ms (5 when the kit sets none).
    pub fn attack_ms(&self) -> f64 {
        self.attack_ms.unwrap_or(DEFAULT_ATTACK_MS)
    }

    /// How the sample is read and shaped.
    pub fn shape(&self) -> SampleShape {
        SampleShape {
            start: (self.start_ms / 1000.0) as f32,
            end: self.end_ms.map(|end| (end / 1000.0) as f32),
            reverse: self.reverse,
            looping: self.looping,
            loop_start: self.loop_start_ms.map(|ms| (ms / 1000.0) as f32),
            loop_end: self.loop_end_ms.map(|ms| (ms / 1000.0) as f32),
            attack: (self.attack_ms() / 1000.0) as f32,
            hold: (self.hold_ms / 1000.0) as f32,
            gated: self.gated,
        }
    }

    /// Linear gain of the trim.
    pub fn gain(&self) -> f64 {
        db_to_gain(self.gain_db)
    }

    /// The sample entry at `at`, `None` without a string `path`. A value of
    /// the wrong type takes its default and goes to `issues`.
    fn from_json(value: &Value, at: &str, issues: &mut Vec<Issue>) -> Option<Self> {
        let object = value.as_object()?;
        let mut read = EntryReader { object, at, issues };
        let path = object.get("path").or_else(|| object.get("url")).and_then(Value::as_str)?.to_owned();
        let mut extra = Object::new();
        for (key, value) in object.iter() {
            if !KNOWN_KEYS.contains(&key) {
                extra.insert(key, value.clone());
            }
        }
        Some(Self {
            key: read.text(&["key"]).filter(|key| !key.is_empty() && key != NOT_FOUND),
            display_name: read.text(&["displayName", "display_name"]).unwrap_or_default(),
            path,
            decay_ms: read.number(&["decay"]),
            start_ms: read.number(&["start"]).unwrap_or(0.0),
            end_ms: read.number(&["end"]),
            reverse: read.flag("reverse"),
            looping: read.flag("loop"),
            loop_start_ms: read.number(&["loopStart"]),
            loop_end_ms: read.number(&["loopEnd"]),
            attack_ms: read.number(&["attack"]),
            hold_ms: read.number(&["hold"]).unwrap_or(0.0),
            gated: read.flag("gate"),
            root_midi: read.number(&["rootMidi"]),
            peak_db: read.number(&["peakDb"]),
            gain_db: read.number(&["gainDb"]).unwrap_or(0.0),
            transpose: read.number(&["transpose", "tune"]).unwrap_or(0.0),
            extra,
        })
    }

    /// The entry as kits.json holds it (`gainDb`/`transpose` only when set).
    pub fn to_json(&self) -> Value {
        let mut o = Object::new();
        o.insert("displayName", Value::from(self.display_name.as_str()));
        o.insert("key", Value::from(self.key.as_deref().unwrap_or(NOT_FOUND)));
        o.insert("path", Value::from(self.path.as_str()));
        if let Some(peak) = self.peak_db {
            o.insert("peakDb", Value::Number(peak));
        }
        if let Some(root) = self.root_midi {
            o.insert("rootMidi", Value::Number(root));
        }
        if let Some(decay) = self.decay_ms {
            o.insert("decay", Value::Number(decay));
        }
        self.insert_shape(&mut o);
        if self.gain_db != 0.0 {
            o.insert("gainDb", Value::Number(self.gain_db));
        }
        if self.transpose != 0.0 {
            o.insert("transpose", Value::Number(self.transpose));
        }
        for (key, value) in self.extra.iter() {
            o.insert(key, value.clone());
        }
        Value::Object(o)
    }

    /// The playback settings that differ from the defaults, as kits.json keys.
    fn insert_shape(&self, o: &mut Object) {
        if self.start_ms != 0.0 {
            o.insert("start", Value::Number(self.start_ms));
        }
        if let Some(end) = self.end_ms {
            o.insert("end", Value::Number(end));
        }
        if self.reverse {
            o.insert("reverse", Value::Bool(true));
        }
        if self.looping {
            o.insert("loop", Value::Bool(true));
        }
        if let Some(start) = self.loop_start_ms {
            o.insert("loopStart", Value::Number(start));
        }
        if let Some(end) = self.loop_end_ms {
            o.insert("loopEnd", Value::Number(end));
        }
        if let Some(attack) = self.attack_ms {
            o.insert("attack", Value::Number(attack));
        }
        if self.hold_ms != 0.0 {
            o.insert("hold", Value::Number(self.hold_ms));
        }
        if self.gated {
            o.insert("gate", Value::Bool(true));
        }
    }

    /// The entry of a kit mapping file: every field,
    /// unset ones as null or 0.
    fn to_mapping_json(&self) -> Value {
        let mut o = Object::new();
        let opt = |v: Option<f64>| v.map_or(Value::Null, Value::Number);
        o.insert("path", Value::from(self.path.as_str()));
        o.insert("displayName", Value::from(self.display_name.as_str()));
        o.insert("key", Value::from(self.key.as_deref().unwrap_or(NOT_FOUND)));
        o.insert("rootMidi", opt(self.root_midi));
        o.insert("peakDb", opt(self.peak_db));
        o.insert("decay", opt(self.decay_ms));
        o.insert("gainDb", Value::Number(self.gain_db));
        o.insert("transpose", Value::Number(self.transpose));
        self.insert_shape(&mut o);
        Value::Object(o)
    }
}

/// `display_name`, `url`, `tune`: the keys of the web version's drumkits.json and older saves.
const KNOWN_KEYS: [&str; 20] = [
    "key",
    "displayName",
    "display_name",
    "path",
    "url",
    "decay",
    "start",
    "end",
    "reverse",
    "loop",
    "loopStart",
    "loopEnd",
    "attack",
    "hold",
    "gate",
    "rootMidi",
    "peakDb",
    "gainDb",
    "transpose",
    "tune",
];

/// Reads the values of one sample entry at `at`, reporting the ones of the
/// wrong type to `issues`.
struct EntryReader<'a> {
    object: &'a Object,
    at: &'a str,
    issues: &'a mut Vec<Issue>,
}

impl EntryReader<'_> {
    /// The value under the first of `keys` the entry has (`null` is none),
    /// as `read` takes it; `None`, and an issue, when it does not.
    fn value<T>(&mut self, keys: &[&str], read: impl Fn(&Value) -> Option<T>) -> Option<T> {
        let (key, raw) = keys.iter().find_map(|key| self.object.get(key).filter(|v| !v.is_null()).map(|v| (key, v)))?;
        let value = read(raw);
        if value.is_none() {
            self.issues.push(Issue::new(format!("{}.{key}", self.at), refusal(raw)));
        }
        value
    }

    fn text(&mut self, keys: &[&str]) -> Option<String> {
        self.value(keys, |v| v.as_str().map(str::to_owned))
    }

    fn number(&mut self, keys: &[&str]) -> Option<f64> {
        self.value(keys, Value::as_f64)
    }

    /// A yes/no, `false` when the entry has none.
    fn flag(&mut self, key: &str) -> bool {
        self.value(&[key], Value::as_bool).unwrap_or(false)
    }
}

/// A kit's samples: `instruments` in the web version's drumkits.json and older saves.
fn sample_entries(value: &Value) -> Option<&[Value]> {
    ["samples", "instruments"].iter().find_map(|key| value.get(key).and_then(Value::as_array))
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kit {
    pub name: String,
    pub samples: Vec<KitSample>,
    /// Files of the kit's folder the user removed (`removed`): not added
    /// back when the folder is read (`kit_folders`).
    pub removed: Vec<String>,
    /// Other keys (`info`, `desc`…), written back as they came.
    pub extra: Object,
}

impl Kit {
    /// The instruments of the kit, in its order, each once: the tracks of a
    /// new pattern played with it. A sample whose instrument is unknown names none.
    #[must_use]
    pub fn track_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for sample in &self.samples {
            if let Some(key) = sample.key.as_deref()
                && !names.contains(&key)
            {
                names.push(key);
            }
        }
        names
    }

    /// The kit at `at` (`[2]`), `None` without a name; a sample without a
    /// path is skipped. What is skipped goes to `issues`.
    fn from_json(value: &Value, at: &str, issues: &mut Vec<Issue>) -> Option<Self> {
        let Some(name) = value.get("name").and_then(Value::as_str) else {
            issues.push(Issue::new(at, "kit without a name: skipped"));
            return None;
        };
        let object = value.as_object()?;
        let name = name.to_owned();
        let entries = sample_entries(value).unwrap_or_else(|| {
            issues.push(Issue::new(format!("{at}.samples"), "no list of samples: an empty kit"));
            &[]
        });
        let samples = entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                let sample_at = format!("{at}.samples[{index}]");
                let sample = KitSample::from_json(entry, &sample_at, issues);
                if sample.is_none() {
                    issues.push(Issue::new(sample_at, "sample without a path: skipped"));
                }
                sample
            })
            .collect();
        let removed = match value.get("removed").map(Value::as_array) {
            None => Vec::new(),
            Some(Some(paths)) if paths.iter().all(|p| p.as_str().is_some()) => {
                paths.iter().filter_map(Value::as_str).map(str::to_owned).collect()
            }
            Some(_) => {
                issues.push(Issue::new(format!("{at}.removed"), "not an array of paths: ignored"));
                Vec::new()
            }
        };
        let mut extra = Object::new();
        for (key, value) in object.iter() {
            match key {
                "name" | "samples" | "instruments" | "removed" => {}
                "infos" => _ = extra.insert("info", value.clone()), // the web version's key
                _ => _ = extra.insert(key, value.clone()),
            }
        }
        Some(Self { name, samples, removed, extra })
    }

    pub fn to_json(&self) -> Value {
        let mut o = Object::new();
        o.insert("name", Value::from(self.name.as_str()));
        for (key, value) in self.extra.iter() {
            o.insert(key, value.clone());
        }
        if !self.removed.is_empty() {
            o.insert("removed", Value::Array(self.removed.iter().map(|p| Value::from(p.as_str())).collect()));
        }
        o.insert("samples", Value::Array(self.samples.iter().map(KitSample::to_json).collect()));
        Value::Object(o)
    }

    /// A kit mapping file: name and samples, no audio.
    pub fn to_mapping_json(&self) -> Value {
        let mut o = Object::new();
        o.insert("name", Value::from(self.name.as_str()));
        o.insert("samples", Value::Array(self.samples.iter().map(KitSample::to_mapping_json).collect()));
        Value::Object(o)
    }

    /// A kit from a mapping file: a name and at least one
    /// entry with a string `path` and `key`; the display name defaults to the path.
    /// Values of the wrong type take their default, and entries without a
    /// `path` or a `key` are skipped: both go to the issues.
    pub fn from_mapping_json(value: &Value) -> Result<(Self, Vec<Issue>), String> {
        let name = value.get("name").and_then(Value::as_str);
        let (Some(name), Some(entries)) = (name, sample_entries(value)) else {
            return Err("Missing kit name or samples".into());
        };
        let mut issues = Vec::new();
        let samples: Vec<KitSample> = entries
            .iter()
            .enumerate()
            .filter_map(|(index, e)| {
                let at = format!("samples[{index}]");
                if e.get("key").and_then(Value::as_str).is_none() {
                    issues.push(Issue::new(at, "sample without a key: skipped"));
                    return None;
                }
                let Some(mut sample) = KitSample::from_json(e, &at, &mut issues) else {
                    issues.push(Issue::new(at, "sample without a path: skipped"));
                    return None;
                };
                if ["displayName", "display_name"].iter().all(|key| e.get(key).is_none_or(Value::is_null)) {
                    sample.display_name.clone_from(&sample.path);
                }
                sample.extra = Object::new();
                Some(sample)
            })
            .collect();
        if samples.is_empty() {
            return Err("No valid samples".into());
        }
        Ok((Self { name: name.to_owned(), samples, ..Self::default() }, issues))
    }
}

/// Kits read from a file, and the kits and samples of it skipped.
pub type KitsRead = (Vec<Kit>, Vec<Issue>);

/// Read kits.json (an array of kits): the kits, and the kits and samples
/// skipped (malformed). Anything but an array is an error.
pub fn kits_from_json(value: &Value) -> Result<KitsRead, String> {
    let entries = value.as_array().ok_or("not an array of kits")?;
    let mut issues = Vec::new();
    let kits = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| Kit::from_json(entry, &format!("[{index}]"), &mut issues))
        .collect();
    Ok((kits, issues))
}

/// drumkits.json from kits.
pub fn kits_to_json(kits: &[Kit]) -> Value {
    Value::Array(kits.iter().map(Kit::to_json).collect())
}

/// A loaded sample.
#[derive(Debug, Clone, PartialEq)]
pub struct BankSample {
    pub kit: String,
    pub sample: KitSample,
    /// Shared: a bank rebuilt after a kit edit keeps the decoded audio.
    pub buffer: Arc<SampleBuffer>,
}

/// Every decoded sample, addressed by index (what the audio thread holds).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SampleBank {
    pub samples: Vec<BankSample>,
}

impl SampleBank {
    /// Decode every instrument of `kits`, reading files through `read(url)`.
    /// Returns the bank and one message per sample that could not be loaded.
    pub fn load(kits: &[Kit], mut read: impl FnMut(&str) -> std::io::Result<Vec<u8>>) -> (Self, Vec<String>) {
        Self::rebuild(kits, |_| None, |url| read(url))
    }

    /// The bank of `kits`, taking the audio of a sample from `known(url)`
    /// when it has it, else decoding what `read(url)` gives.
    pub fn rebuild(
        kits: &[Kit],
        known: impl Fn(&str) -> Option<Arc<SampleBuffer>>,
        mut read: impl FnMut(&str) -> std::io::Result<Vec<u8>>,
    ) -> (Self, Vec<String>) {
        let mut samples = Vec::new();
        let mut errors = Vec::new();
        for kit in kits {
            for instrument in &kit.samples {
                let buffer = match known(&instrument.path) {
                    Some(buffer) => Ok(buffer),
                    None => read(&instrument.path)
                        .map_err(|e| e.to_string())
                        .and_then(|b| wav::decode(&b).map_err(|e| e.to_string()))
                        .map(Arc::new),
                };
                match buffer {
                    Ok(buffer) => {
                        samples.push(BankSample { kit: kit.name.clone(), sample: instrument.clone(), buffer })
                    }
                    Err(e) => errors.push(format!("{}: {e}", instrument.path)),
                }
            }
        }
        (Self { samples }, errors)
    }

    pub fn into_shared(self) -> Arc<Self> {
        Arc::new(self)
    }

    pub fn find_path(&self, url: &str) -> Option<usize> {
        self.samples.iter().position(|s| s.sample.path == url)
    }

    pub fn get(&self, index: usize) -> Option<&BankSample> {
        self.samples.get(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::json;

    #[test]
    fn a_sample_value_of_the_wrong_type_takes_its_default_and_is_said() {
        let text = r#"[{"name":"k","samples":[{"path":"a.wav","decay":"abc","loop":"yes","gainDb":2}]},{"name":"e"}]"#;
        let (kits, issues) = kits_from_json(&json::parse(text).unwrap()).unwrap();
        let sample = &kits[0].samples[0];
        assert_eq!((sample.decay_ms, sample.looping, sample.gain_db), (None, false, 2.0));
        let at: Vec<&str> = issues.iter().map(|i| i.at.as_str()).collect();
        assert_eq!(at, ["[0].samples[0].decay", "[0].samples[0].loop", "[1].samples"]);
    }

    #[test]
    fn what_is_skipped_is_told() {
        let value = json::parse(r#"[{"name":"a","samples":[{"key":"k"},{"path":"a.wav"}]},{"samples":[]}]"#).unwrap();
        let (kits, issues) = kits_from_json(&value).unwrap();
        assert_eq!((kits.len(), kits[0].samples.len()), (1, 1));
        let at: Vec<_> = issues.iter().map(|i| i.at.as_str()).collect();
        assert_eq!(at, ["[0].samples[0]", "[1]"]);
        assert_eq!(kits_from_json(&json::parse("{}").unwrap()), Err("not an array of kits".to_owned()));
    }

    #[test]
    fn a_kit_names_each_of_its_instruments_once() {
        let sample = |key: Option<&str>| KitSample { key: key.map(str::to_owned), ..KitSample::default() };
        let keys = [Some("KICK"), Some("SNARE"), Some("KICK"), None, Some("CHH")];
        let kit = Kit { samples: keys.map(sample).to_vec(), ..Kit::default() };
        assert_eq!(kit.track_names(), ["KICK", "SNARE", "CHH"]);
    }

    #[test]
    fn kits_and_samples_load() {
        let kits = kits_from_json(
            &json::parse(
                r#"[{"name":"a","instruments":[{"key":"KICK","url":"a/k.wav","decay":5000},{"key":"SNARE","url":"a/s.wav"}]},
                    {"name":"b","instruments":[{"key":"KICK","url":"b/k.wav"},{"key":"CHH","url":"b/h.wav"},{"key":"LO_TOM","url":"b/t.wav"}]},
                    {"instruments":[]}]"#,
            )
            .unwrap(),
        ).unwrap().0;
        assert_eq!(kits.len(), 2);
        assert_eq!(kits[0].samples[1].decay_ms(), DEFAULT_DECAY_MS);
        assert_eq!(kits[0].samples[0].decay_ms, Some(5000.0));
        let silence = crate::wav::tests::wav(1, 1, 8_000, 16, &[0, 0]);
        let (bank, errors) = SampleBank::load(&kits, |_| Ok(silence.clone()));
        assert!(errors.is_empty());
        assert_eq!(bank.find_path("b/h.wav"), Some(3));
        assert_eq!(bank.samples[3].kit, "b");
    }

    #[test]
    fn load_reports_unreadable_files() {
        let kits = vec![Kit {
            name: "x".into(),
            samples: vec![KitSample {
                key: Some("K".into()),
                display_name: "k".into(),
                path: "x.wav".into(),
                decay_ms: Some(1.0),
                ..Default::default()
            }],
            ..Kit::default()
        }];
        let (bank, errors) = SampleBank::load(&kits, |_| Ok(b"garbage".to_vec()));
        assert!(bank.samples.is_empty());
        assert_eq!(errors, ["x.wav: not a RIFF/WAVE file"]);
    }

    #[test]
    fn kit_files_round_trip() {
        let text = r#"[{"name":"real","infos":" kit","instruments":[{"display_name":"kick","key":"KICK","url":"real/kick.wav","peakDb":-3,"rootMidi":72,"decay":5000,"x":1},{"display_name":"s","key":"SNARE","url":"s.wav","gainDb":-2.5,"tune":1}]}]"#;
        let kits = kits_from_json(&json::parse(text).unwrap()).unwrap().0;
        // Read under the web version's keys, written under the current ones.
        let current = [
            ("display_name", "displayName"),
            ("infos", "info"),
            ("instruments", "samples"),
            ("url", "path"),
            ("tune", "transpose"),
        ]
        .iter()
        .fold(text.to_owned(), |text, (old, new)| text.replace(&format!("\"{old}\""), &format!("\"{new}\"")));
        assert_eq!(kits_to_json(&kits).to_json(), current);
        assert_eq!(kits_from_json(&kits_to_json(&kits)).unwrap().0, kits);
        assert_eq!(
            kits[0].to_mapping_json().to_json(),
            r#"{"name":"real","samples":[{"path":"real/kick.wav","displayName":"kick","key":"KICK","rootMidi":72,"peakDb":-3,"decay":5000,"gainDb":0,"transpose":0},{"path":"s.wav","displayName":"s","key":"SNARE","rootMidi":null,"peakDb":null,"decay":null,"gainDb":-2.5,"transpose":1}]}"#
        );
        let (restored, _) = Kit::from_mapping_json(&kits[0].to_mapping_json()).unwrap();
        assert_eq!(restored.samples[0].decay_ms, Some(5000.0));
        assert_eq!(restored.samples[1].gain_db, -2.5);
        let missing = json::parse(r#"{"name":"n","instruments":[{"url":"a.wav"}]}"#).unwrap();
        assert_eq!(Kit::from_mapping_json(&missing), Err("No valid samples".into()));
        let unnamed = json::parse(r#"{"instruments":[{"url":"a.wav","key":"K"}]}"#).unwrap();
        assert_eq!(Kit::from_mapping_json(&unnamed), Err("Missing kit name or samples".into()));
        let defaults = json::parse(r#"{"name":"n","instruments":[{"url":"a.wav","key":"K"}]}"#).unwrap();
        assert_eq!(Kit::from_mapping_json(&defaults).unwrap().0.samples[0].display_name, "a.wav");
        let some =
            json::parse(r#"{"name":"n","samples":[{"path":"a.wav","key":"K"},{"path":"b.wav"},{"key":"S"}]}"#).unwrap();
        let (kit, issues) = Kit::from_mapping_json(&some).unwrap();
        assert_eq!(kit.samples.len(), 1);
        assert_eq!(
            issues,
            [
                Issue::new("samples[1]", "sample without a key: skipped"),
                Issue::new("samples[2]", "sample without a path: skipped")
            ]
        );
    }

    #[test]
    fn playback_settings_round_trip_and_stay_out_of_the_file_when_default() {
        let plain = KitSample { path: "a.wav".into(), ..KitSample::default() };
        assert_eq!(plain.to_json().to_json(), r#"{"displayName":"","key":"NOT_FOUND","path":"a.wav"}"#);
        assert_eq!(plain.shape(), SampleShape::default());
        let shaped = KitSample {
            start_ms: 20.0,
            end_ms: Some(300.0),
            reverse: true,
            looping: true,
            loop_start_ms: Some(100.0),
            loop_end_ms: Some(250.0),
            attack_ms: Some(1.0),
            hold_ms: 50.0,
            gated: true,
            ..plain
        };
        let back = KitSample::from_json(&shaped.to_json(), "", &mut Vec::new()).unwrap();
        assert_eq!(back, shaped);
        let shape = back.shape();
        assert_eq!((shape.start, shape.end, shape.attack, shape.hold), (0.02, Some(0.3), 0.001, 0.05));
        assert!(shape.reverse && shape.looping);
        assert_eq!((shape.loop_start, shape.loop_end), (Some(0.1), Some(0.25)));
        assert!(back.extra.get("loop").is_none(), "known keys are not kept as extra ones");
    }
}
