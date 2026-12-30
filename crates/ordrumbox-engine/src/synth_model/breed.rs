//! Breeding a preset: the children of a parent, each its own mix of small
//! and large changes, or of its cards and another preset's. A child follows
//! from the parent, the other one, the strangeness and the seed alone, so
//! the same family comes back after an undo; it is about as loud as its
//! parent, and never silent.

use std::hash::{DefaultHasher, Hash, Hasher};

use ordrumbox_core::Rng;
use ordrumbox_core::json::{Object, Value};
use ordrumbox_dsp::synth::SynthVoice;

use super::{Meta, bypassed, choice_value, choices, hydrate, implicit_enable, metas, number, set};
use crate::synth_preset::{MASTER_VOLUME_DEFAULT, SynthNote, bypass_flag, is_matrix_line_used, synth_patch};

/// What the children of a preset are made from.
#[derive(Debug, Clone, Copy)]
pub struct Breeding<'a> {
    pub parent: &'a Object,
    /// The second parent, whose cards the children take about half of.
    pub other: Option<&'a Object>,
    /// How far from their parents the children are: 0 (the same) to 1.
    pub strangeness: f64,
    /// Which children of all those the parents could have.
    pub seed: u64,
}

/// The cards that make one part of a sound, which a child takes whole from
/// one of its two parents: the oscillators tuned together, a filter with its
/// envelope, the matrix with what it reads.
const PARTS: [&[&str]; 6] = [
    &["vco1", "vco2", "vco3", "subGain", "sub", "phase", "noise", "fm"],
    &["filter", "filterEnv", "filter2"],
    &["envelope"],
    &["pitchEnv"],
    &["voice", "unison"],
    &["matrix", "lfo", "lfo2", "modEnvelope"],
];

/// The controls whose part of the range a stranger may move by is not
/// [`REACH`]: the tuning, and what makes a sound late, slide or miss its note.
const REACHES: [(&str, f64); 6] = [
    ("vco2.detune", 0.06),
    ("vco3.detune", 0.06),
    ("pitchEnv.amount", 0.12),
    ("envelope.attack", 0.25),
    ("voice.glide", 0.15),
    ("matrix.", 0.15),
];
const REACH: f64 = 0.45;
/// The controls that stay the parent's: its level, its tuning, and how its
/// oscillators' cycles stand to each other (moved, they may cancel out).
const KEPT: [&str; 9] = [
    "masterVolume",
    "vco1.octave",
    "vco2.octave",
    "vco3.octave",
    "vco1.detune",
    "phase.vco1",
    "phase.vco2",
    "phase.vco3",
    super::SUB_OCTAVE,
];
/// The controls off in a parent that a stranger may turn on, which add to its sound.
const WAKING: [&str; 7] = ["vco2.gain", "noise.mix", "fm.amount", "vco2.ring", "filter.drive", "subGain", "lfo.freq"];
/// The lists a child may choose anew from, and the chance a total stranger does.
const LISTS: [(&str, f64); 8] = [
    ("vco1.wave", 0.5),
    ("vco2.wave", 0.5),
    ("vco3.wave", 0.5),
    ("vco1.subWave", 0.4),
    ("filter.type", 0.15),
    ("noise.mode", 0.4),
    ("lfo.wave", 0.5),
    ("lfo2.wave", 0.5),
];

/// The chance a control moves at strangeness 0 and at 1, and that one off is turned on at 1.
const MOVE_CHANCES: (f64, f64) = (0.35, 0.85);
const WAKE_CHANCE: f64 = 0.35;
/// The most a control turned on is worth, as a part of its range.
const WAKE_MOST: f64 = 0.5;

/// The note a child is measured on: its length held and in all, in seconds,
/// at a rate that hears its bass and its brightness well enough.
const RATE: f32 = 22_050.0;
const HELD_SECONDS: f64 = 0.4;
const MEASURED_FRAMES: usize = 13_230;
/// The frames a level is measured over: the loudest such stretch counts.
const LEVEL_FRAMES: usize = 1_323;
/// Under this level, a preset is silent.
const SILENCE: f64 = 1e-3;
/// The quietest master volume a child is given.
const MIN_VOLUME: f64 = 0.02;

impl Breeding<'_> {
    /// Child `index`: as loud as its parent, as its master volume allows. One
    /// that would be silent is less of a stranger, down to its parent itself.
    #[must_use]
    pub fn child(&self, index: usize) -> Object {
        let mut parent = self.parent.clone();
        hydrate(&mut parent);
        let wanted = level(&parent);
        for divisor in [1.0, 2.0, 4.0] {
            let mut child = self.drawn(&parent, index, self.strangeness.clamp(0.0, 1.0) / divisor);
            let heard = level(&child);
            // A silent parent has any child.
            if wanted < SILENCE {
                return child;
            }
            if heard >= SILENCE {
                let volume = number(&child, "masterVolume").unwrap_or(MASTER_VOLUME_DEFAULT) * wanted / heard;
                set(&mut child, "masterVolume", Value::from(round_to(volume.clamp(MIN_VOLUME, 1.0), 0.01)));
                return child;
            }
        }
        parent
    }

    /// Child `index` of `parent` as drawn. The same numbers are drawn at any
    /// strangeness: more of it takes each child further the same way.
    fn drawn(&self, parent: &Object, index: usize, strangeness: f64) -> Object {
        let mut rng = Rng::new(self.seed_of(parent, index));
        let mut child = parent.clone();
        if let Some(other) = self.other {
            cross(&mut child, other, &mut rng);
        }
        for path in WAKING {
            let (drawn, amount) = (rng.next_f64(), rng.next_f64());
            if drawn < WAKE_CHANCE * strangeness * strangeness {
                wake(&mut child, path, amount);
            }
        }
        for meta in metas().filter(|meta| !KEPT.contains(&meta.path)) {
            let (drawn, way) = (rng.next_f64(), 2.0 * rng.next_f64() - 1.0);
            let chance = MOVE_CHANCES.0 + (MOVE_CHANCES.1 - MOVE_CHANCES.0) * strangeness;
            if drawn < chance && is_heard(&child, meta) {
                shift(&mut child, meta, way * strangeness);
            }
        }
        for (path, chance) in LISTS {
            let (drawn, pick) = (rng.next_f64(), choices(path).and_then(|values| rng.pick(&values).copied()));
            let group = path.split_once('.').map_or(path, |(group, _)| group);
            if let Some(value) = pick.filter(|_| drawn < chance * strangeness && !bypassed(&child, group)) {
                set(&mut child, path, choice_value(path, value));
            }
        }
        child
    }

    /// The seed of child `index` of `parent`: another one each generation.
    fn seed_of(&self, parent: &Object, index: usize) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.seed, index).hash(&mut hasher);
        Value::Object(parent.clone()).to_json().hash(&mut hasher);
        hasher.finish()
    }
}

/// `child` with about half its [`PARTS`] from `other`, one at least, never all.
fn cross(child: &mut Object, other: &Object, rng: &mut Rng) {
    let mut other = other.clone();
    hydrate(&mut other);
    let mut is_taken = PARTS.map(|_| rng.chance(0.5));
    if is_taken.iter().all(|&taken| taken == is_taken[0]) {
        let at = rng.index_below(PARTS.len());
        is_taken[at] = !is_taken[at];
    }
    let taken = PARTS.iter().zip(is_taken).filter(|(_, taken)| *taken);
    for key in taken.flat_map(|(part, _)| part.iter()) {
        // A card with its flag; one the other preset lacks goes.
        for key in std::iter::once(*key).chain(bypass_flag(key)) {
            match other.get(key) {
                Some(value) => child.insert(key, value.clone()),
                None => child.remove(key),
            };
        }
    }
}

/// Whether moving `meta` in `draft` is heard: its card plays, it is set, and
/// it is not an amount at none.
fn is_heard(draft: &Object, meta: &Meta) -> bool {
    let Some(value) = number(draft, meta.path) else { return false };
    let group = meta.path.split_once('.').map_or(meta.path, |(group, _)| group);
    let is_none = value == 0.0 && meta.min >= 0.0;
    match meta.path.strip_prefix("matrix.amount").and_then(|line| line.parse().ok()) {
        Some(line) => draft.get("matrix").and_then(Value::as_object).is_some_and(|m| is_matrix_line_used(m, line)),
        None => !is_none && !bypassed(draft, group),
    }
}

/// `path`, off in `draft`, turned on at a part `amount` (0–1) of [`WAKE_MOST`].
fn wake(draft: &mut Object, path: &str, amount: f64) {
    let Some(meta) = metas().find(|meta| meta.path == path) else { return };
    let group = path.split_once('.').map_or(path, |(group, _)| group);
    let is_on = number(draft, path).is_some_and(|value| value > 0.0) && !bypassed(draft, group);
    if !is_on {
        implicit_enable(draft, path);
        let place = WAKE_MOST * (1.0 + amount) / 2.0;
        set(draft, path, Value::from(meta.at_place(place)));
    }
}

/// `meta` moved in `draft` by `way` (-1 to 1) of its reach, within its range.
fn shift(draft: &mut Object, meta: &Meta, way: f64) {
    let Some(value) = number(draft, meta.path) else { return };
    let reach = REACHES.iter().find(|(path, _)| meta.path.starts_with(path)).map_or(REACH, |(_, reach)| *reach);
    let moved = meta.at_place((meta.place_of(value) + way * reach).clamp(0.0, 1.0));
    // Less than a step: left as the parent wrote it.
    if way != 0.0 && (moved - value).abs() >= meta.step / 2.0 {
        set(draft, meta.path, Value::from(moved));
    }
}

impl Meta {
    /// Where `value` stands in the control's range, 0 to 1, as its knob shows it.
    fn place_of(&self, value: f64) -> f64 {
        let value = value.clamp(self.min, self.max);
        if self.log && self.min > 0.0 {
            (value / self.min).ln() / (self.max / self.min).ln()
        } else {
            (value - self.min) / (self.max - self.min)
        }
    }

    /// The value at `place` (0 to 1) of the control's range, on its steps.
    fn at_place(&self, place: f64) -> f64 {
        let value = if self.log && self.min > 0.0 {
            self.min * (self.max / self.min).powf(place)
        } else {
            self.min + place * (self.max - self.min)
        };
        round_to(value, self.step).clamp(self.min, self.max)
    }
}

/// `value` on the nearest multiple of `step`, without the digits of a sum.
fn round_to(value: f64, step: f64) -> f64 {
    let per_unit = (1.0 / step).round().max(1.0);
    (value * per_unit).round() / per_unit
}

/// How loud `preset` plays a middle note: the level of its loudest moment.
fn level(preset: &Object) -> f64 {
    let note = SynthNote { ratio: 1.0, velocity: 0.8, pan: 0.0, bpm: 120.0 };
    let patch = synth_patch(&Value::Object(preset.clone()), note);
    let mut voice = SynthVoice::default();
    voice.start(&patch, 0, 0.0, 1);
    voice.release_at(HELD_SECONDS);
    let (mut left, mut right) = (vec![0.0; MEASURED_FRAMES], vec![0.0; MEASURED_FRAMES]);
    voice.render(RATE, 0, &[], &mut left, &mut right);
    let power = |frames: &[f32]| frames.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>();
    let stretches = left.as_chunks::<LEVEL_FRAMES>().0.iter().zip(right.as_chunks::<LEVEL_FRAMES>().0);
    let loudest = stretches.map(|(left, right)| power(left) + power(right)).fold(0.0, f64::max);
    (loudest / (2 * LEVEL_FRAMES) as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::super::get;
    use super::*;
    use ordrumbox_core::json;

    /// The presets shipped, hydrated.
    fn shipped() -> Vec<(String, Object)> {
        let presets = json::parse(include_str!("../../../../assets/data/synth_presets.json")).unwrap();
        let presets = presets.as_object().unwrap().iter();
        presets
            .map(|(key, preset)| {
                let mut preset = preset.as_object().unwrap().clone();
                hydrate(&mut preset);
                (key.to_owned(), preset)
            })
            .collect()
    }

    fn breeding(parent: &Object, strangeness: f64) -> Breeding<'_> {
        Breeding { parent, other: None, strangeness, seed: 7 }
    }

    /// How many controls of `child` are not those of `parent`, its level aside.
    fn changed_count(parent: &Object, child: &Object) -> usize {
        let paths = metas().map(|meta| meta.path).filter(|path| *path != "masterVolume");
        paths.filter(|path| get(parent, path) != get(child, path)).count()
    }

    #[test]
    fn a_family_is_the_same_each_time_and_no_two_children_are() {
        let (_, parent) = shipped().swap_remove(0);
        let family: Vec<Object> = (0..8).map(|i| breeding(&parent, 0.4).child(i)).collect();
        for (i, child) in family.iter().enumerate() {
            assert_eq!(*child, breeding(&parent, 0.4).child(i));
            assert!(changed_count(&parent, child) > 0, "child {i} is its parent");
            assert!(!family[i + 1..].contains(child), "child {i} has a twin");
        }
        let others = Breeding { seed: 8, ..breeding(&parent, 0.4) };
        assert_ne!(others.child(0), family[0]);
    }

    #[test]
    fn a_stranger_changes_more_than_a_cousin_and_none_at_no_strangeness() {
        let (_, parent) = shipped().swap_remove(0);
        let changes = [0.0, 0.1, 1.0].map(|strangeness| {
            (0..8).map(|i| changed_count(&parent, &breeding(&parent, strangeness).child(i))).sum::<usize>()
        });
        assert_eq!(changes[0], 0);
        assert!(changes[2] > changes[1] && changes[1] > 0, "{changes:?}");
    }

    #[test]
    fn a_child_of_any_preset_is_heard_as_loud_as_its_parent_and_in_range() {
        for (key, parent) in shipped() {
            let wanted = level(&parent);
            for (i, strangeness) in [0.3, 1.0].into_iter().enumerate() {
                let child = breeding(&parent, strangeness).child(i);
                let heard = level(&child);
                let is_at_most = number(&child, "masterVolume") == Some(1.0);
                assert!(heard >= SILENCE.min(wanted), "{key}: silent");
                assert!(is_at_most || (heard / wanted - 1.0).abs() < 0.3, "{key}: {heard} for {wanted}");
                for meta in metas() {
                    let Some(value) = number(&child, meta.path).filter(|v| Some(*v) != number(&parent, meta.path))
                    else {
                        continue;
                    };
                    assert!((meta.min..=meta.max).contains(&value), "{key}: {} at {value}", meta.path);
                }
                for path in KEPT.iter().skip(1) {
                    assert_eq!(get(&child, path), get(&parent, path), "{key}: {path}");
                }
            }
        }
    }

    #[test]
    fn a_child_of_two_has_parts_of_both_whole() {
        let presets = shipped();
        let (parent, other) = (&presets[0].1, &presets[presets.len() / 2].1);
        for i in 0..8 {
            let child = Breeding { other: Some(other), ..breeding(parent, 0.0) }.child(i);
            let is_from = |from: &Object, part: &[&str]| part.iter().all(|key| child.get(key) == from.get(key));
            assert!(PARTS.iter().all(|part| is_from(parent, part) || is_from(other, part)), "child {i}");
            assert!(PARTS.iter().any(|part| !is_from(parent, part)), "child {i} is the parent alone");
            assert!(PARTS.iter().any(|part| !is_from(other, part)), "child {i} is the other alone");
        }
    }

    /// The control at `path`.
    fn meta_of(path: &str) -> &'static Meta {
        super::super::find_meta(path).unwrap()
    }

    #[test]
    fn every_control_stands_where_its_knob_shows_it() {
        for meta in metas() {
            assert!(
                meta.place_of(meta.min).abs() < 1e-9 && (meta.place_of(meta.max) - 1.0).abs() < 1e-9,
                "{}",
                meta.path
            );
            let (low, middle) = (meta.at_place(0.25), meta.at_place(0.5));
            assert!(meta.min <= low && low <= middle && middle <= meta.max, "{}", meta.path);
        }
    }

    #[test]
    fn a_control_moves_by_its_reach_or_stays_as_written() {
        let mut d = super::super::defaults();
        let mix = meta_of("noise.mix");
        let mut moved = |from: f64, way: f64| {
            set(&mut d, "noise.mix", Value::from(from));
            shift(&mut d, mix, way);
            number(&d, "noise.mix").unwrap()
        };
        assert_eq!([moved(0.5, 1.0), moved(0.5, -1.0), moved(0.9, 1.0)], [0.95, 0.05, 1.0]);
        assert_eq!(moved(0.503, 0.001), 0.503, "less than a step");
    }

    #[test]
    fn a_control_woken_takes_a_quarter_to_a_half_of_its_range() {
        let woken = [0.0, 1.0].map(|amount| {
            let mut d = super::super::defaults();
            wake(&mut d, "noise.mix", amount);
            number(&d, "noise.mix")
        });
        assert_eq!(woken, [Some(0.25), Some(0.5)]);
    }

    #[test]
    fn a_control_is_heard_when_its_card_plays_and_it_is_not_at_none() {
        let mut d = super::super::defaults();
        let is_heard_at = |d: &Object, path: &str| is_heard(d, meta_of(path));
        assert!(is_heard_at(&d, "vco1.gain") && !is_heard_at(&d, "vco3.gain") && !is_heard_at(&d, "vco3.detune"));
        set(&mut d, "vco3.gain", Value::from(0.5));
        d.insert("bypassVco3", Value::Bool(false));
        assert!(is_heard_at(&d, "vco3.gain") && is_heard_at(&d, "vco1.gain"));
    }

    #[test]
    fn a_child_moves_most_of_what_is_heard_and_nothing_else() {
        let parent = super::super::defaults();
        let paths = |child: &Object| -> Vec<&'static str> {
            let lists = LISTS.iter().map(|(path, _)| *path);
            metas().map(|meta| meta.path).chain(lists).filter(|path| get(&parent, path) != get(child, path)).collect()
        };
        let is_playing =
            |child: &Object, path: &str| !bypassed(child, path.split_once('.').map_or(path, |(group, _)| group));
        // How many controls off in the parent 40 children turned on, the share of
        // those heard that they moved, and the lists they chose anew.
        let bred = |strangeness: f64| {
            let children: Vec<Object> =
                (0..40).map(|i| breeding(&parent, 1.0).drawn(&parent, i, strangeness)).collect();
            let (mut woken, mut moved, mut chosen) = (0, 0, 0);
            let heard: Vec<&Meta> =
                metas().filter(|meta| !KEPT.contains(&meta.path) && is_heard(&parent, meta)).collect();
            for child in &children {
                let changed = paths(child);
                // Off in the parent, and not of those a stranger turns on.
                let unheard = changed.iter().find(|path| path.starts_with("vco3.") && !is_playing(child, path));
                assert_eq!(unheard, None, "changed in a card that is off");
                woken += WAKING.iter().filter(|path| !is_playing(&parent, path) && is_playing(child, path)).count();
                moved += heard.iter().filter(|meta| changed.contains(&meta.path)).count();
                chosen += LISTS.iter().filter(|(path, _)| changed.contains(path)).count();
            }
            (woken, moved as f64 / (heard.len() * children.len()) as f64, chosen)
        };
        let (cousins, strangers) = (bred(0.1), bred(1.0));
        assert!(cousins.0 < 10 && strangers.0 > 40, "turned on: {cousins:?}, {strangers:?}");
        assert!(
            (0.3..0.42).contains(&cousins.1) && (0.6..0.9).contains(&strangers.1),
            "moved: {cousins:?}, {strangers:?}"
        );
        assert!(strangers.2 > 20, "chosen: {strangers:?}");
    }
}
