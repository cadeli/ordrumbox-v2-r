//! Drum kits (`assets/data/kits.json`), their decoded samples, and which
//! sample each track plays.

use std::sync::Arc;

use ordrumbox_core::instruments::{NOT_FOUND, catalog};
use ordrumbox_core::json::{Object, Value};
use ordrumbox_core::midi_keys::semitone_ratio;
use ordrumbox_core::num::{db_to_gain, ms_to_seconds};
use ordrumbox_core::{Issue, SetField, TableField, json_record};
use ordrumbox_dsp::{SampleBuffer, SampleShape, VoiceStart};

use crate::renamed_samples::renamed_path;
use crate::wav;

pub mod edit;

/// The peak level of a kit's samples, dB: the dsp's peak, which the synth
/// and the strip's clipper share.
pub const KIT_PEAK_DB: f64 = ordrumbox_dsp::PEAK_DB;
/// Decay used when a kit gives none, ms.
pub const DEFAULT_DECAY_MS: f64 = 500.0;
/// Attack used when a kit gives none, ms.
pub const DEFAULT_ATTACK_MS: f64 = 5.0;

json_record! {
    /// One sample of a kit, as kits.json lists it. The table's order is the
    /// order of the keys in the file.
    pub struct KitSample {
        display_name: String = String::new() => "displayName" | "display_name",
        /// Matching key, the instrument the sample is: `KICK`, `SNARE`,
        /// `CHH`…; `None` when it is none the catalog knows (written `NOT_FOUND`).
        key: Option<String> = None => "key",
        /// Path under `assets/kits/` (or the user's samples folder), also the
        /// sample id tracks refer to.
        path: String = String::new() => "path" | "url",
        /// Peak level the kit measured, dB, kept as written.
        peak_db: Option<f64> = None => "peakDb",
        /// MIDI note the sample sounds at unpitched, when known: the note
        /// MIDI files map pitch 0 to.
        root_midi: Option<f64> = None => "rootMidi",
        /// Decay to -60 dB, ms, when the kit sets one (see [`KitSample::used_decay_ms`]).
        decay_ms: Option<f64> = None => "decay",
        /// Where reading starts, ms into the sample.
        start_ms: f64 = 0.0 => "start",
        /// Where reading ends, ms into the sample, when the kit sets one: else the sample's end.
        end_ms: Option<f64> = None => "end",
        /// Read the region backwards.
        reverse: bool = false => "reverse",
        /// Read the region over and over until the decay ends it.
        looping: bool = false => "loop",
        /// Where the loop starts and ends, ms into the sample, when the kit sets
        /// them: else the region's start and end.
        loop_start_ms: Option<f64> = None => "loopStart",
        loop_end_ms: Option<f64> = None => "loopEnd",
        /// Attack, ms, when the kit sets one (see [`KitSample::used_attack_ms`]).
        attack_ms: Option<f64> = None => "attack",
        /// Time kept at the peak before the decay, ms.
        hold_ms: f64 = 0.0 => "hold",
        /// Hold the peak until the note ends, the decay then being its release.
        gated: bool = false => "gate",
        /// Gain trim, dB.
        gain_db: f64 = 0.0 => "gainDb",
        /// Transposition, semitones.
        transpose: f64 = 0.0 => "transpose" | "tune",
    }
    other_fields {
        /// Other keys of the entry, written back as they came.
        extra: Object = Object::new(),
    }
}

/// The instrument a file name gives; `None` when it gives none.
#[must_use]
pub fn key_from_file_name(file_name: &str) -> Option<String> {
    catalog().from_file_name(file_name).map(|i| i.id.clone())
}

/// The file name of a sample path (`real/kick.wav`: `kick.wav`).
#[must_use]
pub fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// The folder of a sample path (`human/toms/tom.wav`: `human/toms`); empty
/// for a path of no folder.
#[must_use]
pub fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The keys kits.json holds even at their default.
const ALWAYS_WRITTEN: [&str; 3] = ["displayName", "key", "path"];

impl KitSample {
    /// A sample nothing describes: named after its file, its instrument
    /// guessed from that name, every setting at its default.
    #[must_use]
    pub fn from_file(path: &str) -> Self {
        let file_name = file_name(path);
        Self {
            key: key_from_file_name(file_name),
            display_name: file_name.to_owned(),
            path: path.to_owned(),
            ..Self::default()
        }
    }

    /// Decay to -60 dB, ms, as played: 500 when the kit sets none.
    #[must_use]
    pub fn used_decay_ms(&self) -> f64 {
        self.decay_ms.unwrap_or(DEFAULT_DECAY_MS)
    }

    /// Attack, ms, as played: 5 when the kit sets none.
    #[must_use]
    pub fn used_attack_ms(&self) -> f64 {
        self.attack_ms.unwrap_or(DEFAULT_ATTACK_MS)
    }

    /// The name the sample is shown by: its display name, else its path.
    #[must_use]
    pub fn shown_name(&self) -> &str {
        if self.display_name.is_empty() { &self.path } else { &self.display_name }
    }

    /// How the sample is read and shaped.
    #[must_use]
    pub fn shape(&self) -> SampleShape {
        SampleShape {
            start_seconds: ms_to_seconds(self.start_ms),
            end_seconds: self.end_ms.map(ms_to_seconds),
            reverse: self.reverse,
            looping: self.looping,
            loop_start_seconds: self.loop_start_ms.map(ms_to_seconds),
            loop_end_seconds: self.loop_end_ms.map(ms_to_seconds),
            attack_seconds: ms_to_seconds(self.used_attack_ms()),
            hold_seconds: ms_to_seconds(self.hold_ms),
            gated: self.gated,
        }
    }

    /// The voice that plays this sample, `index` in the bank: at `ratio`
    /// times its tune (`transpose`), at `velocity` times its gain trim, held
    /// `length_seconds` (a gated shape reads it), with its decay and shape;
    /// into the first strip, centred, at once.
    #[must_use]
    pub fn voice_start(&self, index: usize, ratio: f64, velocity: f64, length_seconds: f64) -> VoiceStart {
        VoiceStart {
            sample: index,
            track: 0,
            ratio: ratio * semitone_ratio(self.transpose),
            peak: (velocity * self.gain()) as f32,
            decay_seconds: ms_to_seconds(self.used_decay_ms()),
            pan: 0.0,
            delay_frames: 0,
            length_seconds: length_seconds as f32,
            shape: self.shape(),
        }
    }

    /// Linear gain of the trim.
    #[must_use]
    pub fn gain(&self) -> f64 {
        db_to_gain(self.gain_db)
    }

    /// The sample entry at `at`, `None` without a `path`. A value of the
    /// wrong type takes its default and goes to `issues`.
    fn from_json(value: &Value, at: &str, issues: &mut Vec<Issue>) -> Option<Self> {
        let object = value.as_object()?;
        let mut sample = Self::default();
        let mut unknown = Vec::new();
        for (key, value) in object.iter() {
            match sample.set_field(key, value) {
                SetField::Set => {}
                SetField::WrongType => issues.push(Issue::new(format!("{at}.{key}"), Self::refusal(key, value))),
                SetField::Unknown => unknown.push((key.to_owned(), value.clone())),
            }
        }
        sample.keep_in_ranges(at, issues);
        sample.extra.extend(unknown);
        sample.key = sample.key.filter(|key| !key.is_empty() && key != NOT_FOUND);
        (!sample.path.is_empty()).then_some(sample)
    }

    /// Bring each setting a knob bounds within the knob's range, and say it.
    fn keep_in_ranges(&mut self, at: &str, issues: &mut Vec<Issue>) {
        let settings = [
            ("gainDb", edit::GAIN_RANGE, Some(&mut self.gain_db)),
            ("transpose", edit::TRANSPOSE_RANGE, Some(&mut self.transpose)),
            ("decay", edit::DECAY_RANGE, self.decay_ms.as_mut()),
            ("attack", edit::ATTACK_RANGE, self.attack_ms.as_mut()),
            ("hold", edit::HOLD_RANGE, Some(&mut self.hold_ms)),
        ];
        for (key, (min, max), setting) in settings {
            let Some(value) = setting.filter(|value| !(min..=max).contains(*value)) else { continue };
            let kept = value.clamp(min, max);
            issues.push(Issue::new(format!("{at}.{key}"), format!("not from {min} to {max} ({value}), {kept} used")));
            *value = kept;
        }
    }

    /// The entry as kits.json holds it: name, key and path, then the values
    /// that differ from their default.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut o = Object::new();
        for TableField { key, value, is_default } in self.table_fields() {
            if !is_default || ALWAYS_WRITTEN.contains(&key) {
                o.insert(key, value);
            }
        }
        self.insert_key(&mut o);
        o.extend(self.extra.iter().map(|(key, value)| (key.to_owned(), value.clone())));
        Value::Object(o)
    }

    /// The entry of a kit mapping file: every field, unset ones as null.
    fn to_mapping_json(&self) -> Value {
        let mut o = Object::new();
        for TableField { key, value, .. } in self.table_fields() {
            o.insert(key, value);
        }
        self.insert_key(&mut o);
        Value::Object(o)
    }

    /// The instrument key in its place, `NOT_FOUND` without one.
    fn insert_key(&self, o: &mut Object) {
        o.insert("key", Value::from(self.key.as_deref().unwrap_or(NOT_FOUND)));
    }
}

/// A kit's samples: `instruments` in the web version's kits file and older saves.
fn sample_entries(value: &Value) -> Option<&[Value]> {
    ["samples", "instruments"].iter().find_map(|key| value.get(key).and_then(Value::as_array))
}

/// A kit of kits.json: its name and its samples.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kit {
    pub name: String,
    pub samples: Vec<KitSample>,
    /// Files of the kit's folder the user removed (`removed`): not added
    /// back when the folder is read (`kit_folders`).
    pub removed: Vec<String>,
    /// Other keys (`info`, `description`…), written back as they came.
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
        let others = object.iter().filter_map(|(key, value)| match key {
            "name" | "samples" | "instruments" | "removed" => None,
            "infos" => Some(("info".to_owned(), value.clone())), // the web version's key
            _ => Some((key.to_owned(), value.clone())),
        });
        let extra = others.collect();
        Some(Self { name, samples, removed, extra })
    }

    /// The kit as kits.json holds it: its name, the keys it was read with, its samples.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut o = Object::new();
        o.insert("name", Value::from(self.name.as_str()));
        o.extend(self.extra.iter().map(|(key, value)| (key.to_owned(), value.clone())));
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
                if sample.display_name.is_empty() {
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

/// kits.json from kits.
#[must_use]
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
    samples: Vec<BankSample>,
}

impl SampleBank {
    /// A bank of these samples.
    #[must_use]
    pub fn from_samples(samples: Vec<BankSample>) -> Self {
        Self { samples }
    }

    /// Decode every sample of `kits`, reading files through `read(path)`.
    /// Returns the bank and one message per sample that could not be loaded.
    pub fn load(kits: &[Kit], read: impl FnMut(&str) -> std::io::Result<Vec<u8>>) -> (Self, Vec<String>) {
        Self::rebuild(kits, |_| None, read)
    }

    /// The bank of `kits`, taking the audio of a sample from `known(path)`
    /// when it has it, else decoding what `read(path)` gives.
    pub fn rebuild(
        kits: &[Kit],
        known: impl Fn(&str) -> Option<Arc<SampleBuffer>>,
        mut read: impl FnMut(&str) -> std::io::Result<Vec<u8>>,
    ) -> (Self, Vec<String>) {
        let mut samples = Vec::new();
        let mut errors = Vec::new();
        for kit in kits {
            for sample in &kit.samples {
                let buffer = match known(&sample.path) {
                    Some(buffer) => Ok(buffer),
                    None => read(&sample.path)
                        .map_err(|e| e.to_string())
                        .and_then(|b| wav::decode(&b).map_err(|e| e.to_string()))
                        .map(Arc::new),
                };
                match buffer {
                    Ok(buffer) => samples.push(BankSample { kit: kit.name.clone(), sample: sample.clone(), buffer }),
                    Err(e) => errors.push(format!("{}: {e}", sample.path)),
                }
            }
        }
        (Self { samples }, errors)
    }

    /// Every sample, by index.
    #[must_use]
    pub fn samples(&self) -> &[BankSample] {
        &self.samples
    }

    /// The index of the sample at `path`, now or in an earlier release.
    #[must_use]
    pub fn find_path(&self, path: &str) -> Option<usize> {
        let at = |path: &str| self.samples.iter().position(|s| s.sample.path == path);
        at(path).or_else(|| at(renamed_path(path)?))
    }

    /// The sample at `index` of the bank; `None` past its end.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&BankSample> {
        self.samples.get(index)
    }
}

#[cfg(test)]
mod tests;
