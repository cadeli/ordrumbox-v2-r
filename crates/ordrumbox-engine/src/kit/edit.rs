//! The edits of the kit editor on kits and their samples, each with the
//! message that says what changed; the UI keeps the audio and the files.

use ordrumbox_core::automation::is_on;
use ordrumbox_core::instruments::catalog;
use ordrumbox_core::json::Value;

use super::{Kit, KitSample, file_name};
use crate::renamed_samples::renamed_path;

/// The range of a sample's gain, dB.
pub const GAIN_RANGE: (f64, f64) = (-24.0, 6.0);
/// The range of a sample's transposition, semitones.
pub const TRANSPOSE_RANGE: (f64, f64) = (-12.0, 12.0);
/// The range of a sample's decay, ms.
pub const DECAY_RANGE: (f64, f64) = (20.0, 5000.0);
/// The longest attack and hold, ms.
pub const ATTACK_RANGE: (f64, f64) = (0.0, 500.0);
pub const HOLD_RANGE: (f64, f64) = (0.0, 2000.0);

/// A setting of a kit sample that a knob or a switch changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleField {
    /// The gain, dB.
    Gain,
    /// The transposition, semitones.
    Transpose,
    /// How long it sounds, ms.
    Decay,
    /// Where reading starts and ends, ms into the sample.
    Start,
    End,
    /// Where the loop starts and ends, ms into the sample.
    LoopStart,
    LoopEnd,
    /// The fade-in, ms.
    Attack,
    /// How long it holds before decaying, ms.
    Hold,
    /// On / off, set to 1 or 0.
    Reverse,
    Loop,
    Gate,
}

/// A switch's state, as a message says it.
fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// The reverse, loop and gate switches of a sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SampleSwitches {
    pub reverse: bool,
    pub looping: bool,
    pub gated: bool,
}

impl SampleField {
    /// The range an edit keeps the setting within; `None` for a place in the
    /// sample (its length bounds it) and for a switch.
    #[must_use]
    pub const fn range(self) -> Option<(f64, f64)> {
        match self {
            Self::Gain => Some(GAIN_RANGE),
            Self::Transpose => Some(TRANSPOSE_RANGE),
            Self::Decay => Some(DECAY_RANGE),
            Self::Attack => Some(ATTACK_RANGE),
            Self::Hold => Some(HOLD_RANGE),
            Self::Start | Self::End | Self::LoopStart | Self::LoopEnd | Self::Reverse | Self::Loop | Self::Gate => None,
        }
    }
}

impl SampleSwitches {
    /// Whether switch `field` is on; `None` for a field that is no switch.
    #[must_use]
    pub const fn get(&self, field: SampleField) -> Option<bool> {
        match field {
            SampleField::Reverse => Some(self.reverse),
            SampleField::Loop => Some(self.looping),
            SampleField::Gate => Some(self.gated),
            SampleField::Gain
            | SampleField::Transpose
            | SampleField::Decay
            | SampleField::Start
            | SampleField::End
            | SampleField::LoopStart
            | SampleField::LoopEnd
            | SampleField::Attack
            | SampleField::Hold => None,
        }
    }
}

impl KitSample {
    /// Its reverse, loop and gate switches.
    #[must_use]
    pub const fn switches(&self) -> SampleSwitches {
        SampleSwitches { reverse: self.reverse, looping: self.looping, gated: self.gated }
    }

    /// Set gain (dB), tune (semitones), decay, start, end, loop start, loop
    /// end, attack or hold (ms), or the reverse, gate or loop switch (1 or
    /// 0), kept within [`SampleField::range`]; the message when it changed,
    /// which gives the value kept.
    pub fn set_value(&mut self, field: SampleField, value: f64) -> Option<String> {
        let value = field.range().map_or(value, |(min, max)| value.clamp(min, max));
        let name = &self.display_name;
        let ms = |what: &str| Some(format!("{name}: {what} {value} ms"));
        match field {
            SampleField::Gain if value != self.gain_db => {
                self.gain_db = value;
                Some(format!("{name}: gain {value:+.1} dB"))
            }
            SampleField::Transpose if value != self.transpose => {
                self.transpose = value;
                Some(format!("{name}: tune {value:+.1} st"))
            }
            SampleField::Decay if Some(value) != self.decay_ms => {
                let message = ms("decay");
                self.decay_ms = Some(value);
                message
            }
            SampleField::Start if value != self.start_ms => {
                let message = ms("start");
                self.start_ms = value;
                message
            }
            SampleField::End if Some(value) != self.end_ms => {
                let message = ms("end");
                self.end_ms = Some(value);
                message
            }
            SampleField::LoopStart if Some(value) != self.loop_start_ms => {
                let message = ms("loop start");
                self.loop_start_ms = Some(value);
                message
            }
            SampleField::LoopEnd if Some(value) != self.loop_end_ms => {
                let message = ms("loop end");
                self.loop_end_ms = Some(value);
                message
            }
            SampleField::Attack if Some(value) != self.attack_ms => {
                let message = ms("attack");
                self.attack_ms = Some(value);
                message
            }
            SampleField::Hold if value != self.hold_ms => {
                let message = ms("hold");
                self.hold_ms = value;
                message
            }
            SampleField::Reverse | SampleField::Gate | SampleField::Loop => self.set_switch(field, is_on(value)),
            _ => None,
        }
    }

    /// Switch `field` (reverse, gate or loop) set to `on`; the message when
    /// it changed.
    fn set_switch(&mut self, field: SampleField, on: bool) -> Option<String> {
        let (switch, what) = match field {
            SampleField::Reverse => (&mut self.reverse, "reverse"),
            SampleField::Gate => (&mut self.gated, "follow note length"),
            SampleField::Loop => (&mut self.looping, "loop"),
            SampleField::Gain
            | SampleField::Transpose
            | SampleField::Decay
            | SampleField::Start
            | SampleField::End
            | SampleField::LoopStart
            | SampleField::LoopEnd
            | SampleField::Attack
            | SampleField::Hold => return None,
        };
        if std::mem::replace(switch, on) == on {
            return None;
        }
        Some(format!("{}: {what} {}", self.display_name, on_off(on)))
    }

    /// Set the instrument the sample is, an id of the catalog (another is no
    /// change); the message when it changed.
    pub fn set_instrument(&mut self, id: &str) -> Option<String> {
        catalog().by_exact_id(id)?;
        (self.key.as_deref() != Some(id)).then(|| {
            self.key = Some(id.to_owned());
            format!("Set \"{}\" to instrument \"{id}\"", self.display_name)
        })
    }
}

/// The instruments the file names of a kit's `samples` give, each read
/// beside the others (a Roland CL is the claves next to its RS): what a
/// sample is detected as, which the import sets, the kit editor shows and
/// its NAME button sets.
#[must_use]
pub fn detected_instruments(samples: &[KitSample]) -> Vec<Option<String>> {
    let names: Vec<&str> = samples.iter().map(|s| file_name(&s.path)).collect();
    catalog().from_kit_file_names(&names).iter().map(|i| i.map(|i| i.id.clone())).collect()
}

/// Why a sample at `path` has no detected instrument.
#[must_use]
pub fn no_instrument_message(path: &str) -> String {
    format!("No instrument in the name \"{}\"", file_name(path))
}

/// The instruments of `samples` set to those their file names give ([`detected_instruments`]).
pub fn set_instruments_from_names(samples: &mut [KitSample]) {
    let keys = detected_instruments(samples);
    for (sample, key) in samples.iter_mut().zip(keys) {
        sample.key = key;
    }
}

/// A text of a kit the user writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KitText {
    Title,
    Description,
}

impl KitText {
    /// Its key in `kits.json`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Title => "info",
            Self::Description => "description",
        }
    }

    /// What the user calls it, in a message.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Description => "description",
        }
    }
}

/// `item` in the place of the item of `list` that `is_same` matches, else
/// added; its index.
fn put<T>(list: &mut Vec<T>, item: T, is_same: impl Fn(&T) -> bool) -> usize {
    match list.iter().position(is_same) {
        Some(i) => {
            list[i] = item;
            i
        }
        None => {
            list.push(item);
            list.len() - 1
        }
    }
}

impl Kit {
    /// A text of the kit, empty when it has none.
    #[must_use]
    pub fn text(&self, which: KitText) -> &str {
        self.extra.get(which.key()).and_then(Value::as_str).unwrap_or_default()
    }

    /// A text of the kit; empty, its key goes. The message when it changed.
    pub fn set_text(&mut self, which: KitText, text: &str) -> Option<String> {
        let key = which.key();
        let before = self.text(which);
        if before == text {
            return None;
        }
        if text.is_empty() {
            self.extra.remove(key);
        } else {
            self.extra.insert(key, Value::from(text));
        }
        Some(format!("Kit \"{}\": {} changed", self.name, which.label()))
    }

    /// `sample` in the place of the sample of its path, else added; its index.
    pub fn put_sample(&mut self, sample: KitSample) -> usize {
        let path = sample.path.clone();
        put(&mut self.samples, sample, |s| s.path == path)
    }

    /// Sample `sample` removed; its path is kept as removed, so that a file
    /// of the kit's folder is not added back when the folders are read. The
    /// message when there was one.
    pub fn remove_sample(&mut self, sample: usize) -> Option<String> {
        (sample < self.samples.len()).then(|| {
            let removed = self.samples.remove(sample);
            let message = format!("Removed \"{}\"", removed.display_name);
            self.removed.push(removed.path);
            message
        })
    }
}

/// Where the sample at `path`, now or in an earlier release, is: kit and index.
#[must_use]
pub fn find_path(kits: &[Kit], path: &str) -> Option<(usize, usize)> {
    let at = |path: &str| {
        kits.iter().enumerate().find_map(|(k, kit)| Some((k, kit.samples.iter().position(|s| s.path == path)?)))
    };
    at(path).or_else(|| at(renamed_path(path)?))
}

/// Sample `sample` of kit `kit` moved to the end of kit `target`; the message
/// when it moved.
pub fn move_sample(kits: &mut [Kit], kit: usize, sample: usize, target: usize) -> Option<String> {
    if target == kit || target >= kits.len() || sample >= kits.get(kit)?.samples.len() {
        return None;
    }
    let moved = kits[kit].samples.remove(sample);
    let message = format!("Moved \"{}\" to kit \"{}\"", moved.display_name, kits[target].name);
    kits[target].samples.push(moved);
    Some(message)
}

/// `kit` in the place of the kit of its name, else added; its index. The
/// files of the kit it replaces that it does not play count as removed, so
/// that the kit's folder does not add them back.
pub fn put_kit(kits: &mut Vec<Kit>, mut kit: Kit) -> usize {
    let name = kit.name.clone();
    if let Some(replaced) = kits.iter().find(|k| k.name == name) {
        for path in replaced.samples.iter().map(|s| &s.path).chain(&replaced.removed) {
            if !kit.removed.contains(path) && kit.samples.iter().all(|s| s.path != *path) {
                kit.removed.push(path.clone());
            }
        }
    }
    put(kits, kit, |k| k.name == name)
}

/// Give the samples of the user's `edited` kits the path their file has now,
/// removed ones included. A former path that still `exists` is a file of the
/// user's: it stays, and the shipped one is not added beside it.
pub fn update_paths(edited: &mut [Kit], exists: impl Fn(&str) -> bool) {
    for kit in edited {
        let mut replaced = Vec::new();
        for sample in &mut kit.samples {
            let Some(now) = renamed_path(&sample.path) else { continue };
            if exists(&sample.path) {
                replaced.push(now.to_owned());
            } else {
                now.clone_into(&mut sample.path);
            }
        }
        for path in &mut kit.removed {
            if let Some(now) = renamed_path(path) {
                now.clone_into(path);
            }
        }
        kit.removed.extend(replaced);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kick() -> KitSample {
        KitSample {
            key: Some("KICK".into()),
            display_name: "kick".into(),
            path: "k.wav".into(),
            ..KitSample::default()
        }
    }

    #[test]
    fn a_kit_saved_with_a_former_path_takes_the_new_one_but_for_a_file_of_the_users() {
        let sample = |path: &str| KitSample { path: path.into(), gain_db: -3.0, ..KitSample::default() };
        let kit = |samples, removed| Kit { name: "k".into(), samples, removed, ..Kit::default() };
        let mut kits = [
            kit(vec![sample("8bits/cow.wav"), sample("8bits/kick.wav")], Vec::new()),
            kit(vec![sample("electro/cow.wav")], Vec::new()),
            kit(Vec::new(), vec!["8bits/cow.wav".into()]),
        ];
        update_paths(&mut kits, |path| path == "electro/cow.wav");
        assert_eq!(kits[0].samples, [sample("8bits/cow-c5.wav"), sample("8bits/kick.wav")]);
        assert_eq!(kits[1].samples, [sample("electro/cow.wav")]);
        assert_eq!(kits[1].removed, ["electro/cow-c5.wav"]);
        assert_eq!(kits[2].removed, ["8bits/cow-c5.wav"]);
    }

    #[test]
    fn a_value_set_twice_changes_once() {
        let mut s = kick();
        assert_eq!(s.set_value(SampleField::Gain, -3.0).as_deref(), Some("kick: gain -3.0 dB"));
        assert_eq!(s.set_value(SampleField::Gain, -3.0), None);
        assert_eq!(s.set_value(SampleField::Decay, 630.0).as_deref(), Some("kick: decay 630 ms"));
        assert_eq!(s.decay_ms, Some(630.0));
        assert_eq!(s.set_value(SampleField::Loop, 1.0).as_deref(), Some("kick: loop on"));
        assert_eq!(s.set_value(SampleField::Loop, 0.7), None);
        assert!(s.looping);
    }

    #[test]
    fn a_value_is_kept_within_its_range() {
        let mut s = kick();
        assert_eq!(s.set_value(SampleField::Gain, 40.0).as_deref(), Some("kick: gain +6.0 dB"));
        assert_eq!(s.set_value(SampleField::Decay, 1.0).as_deref(), Some("kick: decay 20 ms"));
        assert_eq!(s.set_value(SampleField::Hold, -5.0), None, "already 0");
        assert!(s.set_value(SampleField::Start, 9000.0).is_some(), "a place has no range of its own");
    }

    #[test]
    fn an_instrument_is_one_of_the_catalog() {
        let mut s = kick();
        assert_eq!(s.set_instrument("NO SUCH"), None);
        assert_eq!(s.set_instrument("KICK"), None);
        assert!(s.set_instrument("SNARE").is_some());
        assert_eq!(s.key.as_deref(), Some("SNARE"));
        s.path = "drums/SnareDrum.wav".into();
        assert_eq!(detected_instruments(&[s.clone()]), [Some("SNARE".to_owned())]);
        assert_eq!(no_instrument_message("drums/x.wav"), "No instrument in the name \"x.wav\"");
    }

    #[test]
    fn the_instruments_are_detected_from_the_file_names_in_their_kit() {
        let sample = |path: &str, display_name: &str| KitSample {
            path: path.into(),
            display_name: display_name.into(),
            ..KitSample::default()
        };
        // The file name, not the name shown; a CL beside an RS is the claves.
        let samples = [sample("tr/RS.wav", "RS"), sample("tr/CL.wav", "CL"), sample("tr/x.wav", "Snare")];
        let detected = detected_instruments(&samples);
        assert_eq!(detected[0].as_deref(), Some("RIMSHOT"));
        assert_eq!(detected[1].as_deref(), Some("CLAVES"));
        assert_eq!(detected[2], None);
    }

    #[test]
    fn samples_move_go_and_come_back_in_place() {
        let mut kits = vec![Kit { name: "a".into(), samples: vec![kick()], ..Kit::default() }, Kit::default()];
        kits[1].name = "b".into();
        assert_eq!(find_path(&kits, "k.wav"), Some((0, 0)));
        assert_eq!(move_sample(&mut kits, 0, 0, 0), None);
        assert_eq!(move_sample(&mut kits, 0, 0, 1).as_deref(), Some("Moved \"kick\" to kit \"b\""));
        assert_eq!(find_path(&kits, "k.wav"), Some((1, 0)));
        assert_eq!(kits[1].put_sample(KitSample { gain_db: -6.0, ..kick() }), 0);
        assert_eq!(kits[1].samples[0].gain_db, -6.0);
        assert_eq!(kits[1].remove_sample(0).as_deref(), Some("Removed \"kick\""));
        assert_eq!(kits[1].removed, ["k.wav"], "kept, so that the folder does not add it back");
        assert_eq!(put_kit(&mut kits, Kit { name: "b".into(), ..Kit::default() }), 1);
        assert_eq!(put_kit(&mut kits, Kit { name: "c".into(), ..Kit::default() }), 2);
    }

    #[test]
    fn a_text_empty_goes() {
        let mut kit = Kit { name: "a".into(), ..Kit::default() };
        assert!(kit.set_text(KitText::Description, "dry").is_some());
        assert_eq!(kit.set_text(KitText::Description, "dry"), None);
        assert!(kit.set_text(KitText::Description, "").is_some());
        assert!(kit.extra.get("description").is_none());
    }

    #[test]
    fn every_value_set_is_kept_and_told_once() {
        use SampleField::{Attack, Decay, End, Gain, Hold, LoopEnd, LoopStart, Start, Transpose};
        let mut s = kick();
        let times = [Decay, Start, End, LoopStart, LoopEnd, Attack, Hold].map(|field| (field, 50.0));
        for (field, value) in [(Gain, 5.0), (Transpose, 5.0)].into_iter().chain(times) {
            assert!(s.set_value(field, value).is_some_and(|told| told.contains('5')), "{field:?}");
            assert_eq!(s.set_value(field, value), None, "{field:?}");
        }
        assert_eq!((s.gain_db, s.transpose, s.start_ms, s.hold_ms), (5.0, 5.0, 50.0, 50.0));
        let times = [s.decay_ms, s.end_ms, s.loop_start_ms, s.loop_end_ms, s.attack_ms];
        assert_eq!(times, [Some(50.0); 5]);
    }

    #[test]
    fn a_sample_is_shown_by_its_name_else_by_its_path() {
        assert_eq!(kick().shown_name(), "kick");
        assert_eq!(KitSample { display_name: String::new(), ..kick() }.shown_name(), "k.wav");
    }
}
