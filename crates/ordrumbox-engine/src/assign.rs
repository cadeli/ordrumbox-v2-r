//! Which sound each track plays.
//!
//! A track with auto-assign on gets a sound by name, in tiers: its instrument
//! (or a variant of it) in the selected kit, then the synth preset of its name,
//! then one of the catalog's substitutes in the selected kit (the kit keeps its
//! colour), then an exact key in another kit, then a substitute from any kit, then
//! any sample. Each tier picks at random among
//! its candidates; `pick(n)` makes that choice (an index below `n`), so a
//! test can reproduce the choices. A synth track without a valid preset gets a
//! random one. The same matching picks a synth preset for a track name
//! ([`synth_for`]), the presets standing as one kit. A melodic track that no sample of its
//! instrument plays gets the synth preset of its name instead of a substitute, and
//! only a melodic one of the selected kit stands in for it, never a drum.

use std::collections::HashSet;

use ordrumbox_core::Track;
use ordrumbox_core::drum_taxonomy::instrument_family;
use ordrumbox_core::instruments::{self, Catalog};
use ordrumbox_core::names::normalize_name;

use crate::kit::{BankSample, SampleBank};
use crate::synth_preset::SynthPresets;

/// What a track plays.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TrackSound {
    /// Nothing (no sample found, no preset).
    #[default]
    None,
    /// A sample of the bank, by index.
    Sample(usize),
    /// A synth preset, by key, and the track's sample, by index: what the
    /// random wave of its oscillators reads ([`track_sample`]).
    Synth { key: String, sample: Option<usize> },
}

/// What the matching sees of a sound: the kit it belongs to and its key.
#[derive(Debug, Clone, Copy)]
struct Candidate<'a> {
    kit: &'a str,
    /// The sample's instrument; `None` when the catalog knows none.
    key: Option<&'a str>,
}

/// Kit name the synth presets are matched under.
const SYNTH_KIT: &str = "synth";

/// The key a preset is matched by: `KICK_SYNTH` plays a `KICK` track, `BASS0`
/// and `BASS_ACID` a `BASS` track. A `_STYLE` suffix is dropped only when what
/// is left is an instrument, so `HI_TOM` stays `HI_TOM`.
fn preset_match_key(key: &str) -> &str {
    let key = key.strip_suffix("_SYNTH").unwrap_or(key).trim_end_matches(|c: char| c.is_ascii_digit());
    if instruments::catalog().by_exact_id(key).is_some() {
        return key;
    }
    match key.rsplit_once('_') {
        Some((instrument, _)) if instruments::catalog().by_exact_id(instrument).is_some() => instrument,
        _ => key,
    }
}

/// The auto-assignment over a list of sounds, with kit `kit` selected.
pub struct AutoAssign<'a, P: FnMut(usize) -> usize> {
    candidates: Vec<Candidate<'a>>,
    kit: &'a str,
    /// Whether the matching stays in the selected kit, never looking at another.
    kit_only: bool,
    catalog: &'a Catalog,
    pick: &'a mut P,
}

impl<P: FnMut(usize) -> usize> std::fmt::Debug for AutoAssign<'_, P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutoAssign").field("kit", &self.kit).field("candidates", &self.candidates.len()).finish()
    }
}

impl<'a, P: FnMut(usize) -> usize> AutoAssign<'a, P> {
    pub fn new(bank: &'a SampleBank, kit: &'a str, pick: &'a mut P) -> Self {
        let candidates =
            bank.samples().iter().map(|s: &'a BankSample| Candidate { kit: &s.kit, key: s.sample.key.as_deref() });
        Self { candidates: candidates.collect(), kit, kit_only: false, catalog: instruments::catalog(), pick }
    }

    /// The same matching, kept in the selected kit.
    #[must_use]
    fn kit_only(self) -> Self {
        Self { kit_only: true, ..self }
    }

    /// The matching over the synth presets, all in one kit.
    fn over_synths(synths: &'a SynthPresets, pick: &'a mut P) -> Self {
        let candidates =
            synths.keys().into_iter().map(|key| Candidate { kit: SYNTH_KIT, key: Some(preset_match_key(key)) });
        Self {
            candidates: candidates.collect(),
            kit: SYNTH_KIT,
            kit_only: false,
            catalog: instruments::catalog(),
            pick,
        }
    }

    fn pick_from(&mut self, candidates: &[usize]) -> Option<usize> {
        pick_in(candidates, &mut *self.pick).copied()
    }

    /// Candidates of `kit` (`Some`), of every kit but `exclude` (`exclude`), or all;
    /// only those of the selected kit when the matching is kept there.
    fn in_scope(&self, kit: Option<&str>, exclude: Option<&str>) -> Vec<(usize, Candidate<'a>)> {
        let kit = if self.kit_only { Some(self.kit) } else { kit };
        let in_it = |c: &Candidate<'a>| kit.is_none_or(|k| c.kit == k) && exclude.is_none_or(|k| c.kit != k);
        self.candidates.iter().copied().enumerate().filter(|(_, c)| in_it(c)).collect()
    }

    /// Candidates whose key is one of `names` (normalized).
    fn exact(&self, names: &[String], kit: Option<&str>, exclude: Option<&str>) -> Vec<usize> {
        self.in_scope(kit, exclude)
            .iter()
            .filter(|(_, c)| c.key.is_some_and(|key| names.contains(&normalize_name(key))))
            .map(|(i, _)| *i)
            .collect()
    }

    /// The candidate for a track named `name`: the one that matches it
    /// (`sample_matching`), else any; `None` when there is no candidate or no
    /// kit is selected (an empty name).
    pub fn sample_for(&mut self, name: &str) -> Option<usize> {
        if self.kit.is_empty() {
            return None; // no kit selected: the track keeps no sample
        }
        if let Some(found) = self.matching(name) {
            return Some(found);
        }
        let all: Vec<usize> = (0..self.candidates.len()).collect();
        self.pick_from(&all)
    }

    /// The candidate that matches a track named `name`, from any kit when the
    /// selected one has none; `None` when nothing matches it or no kit is
    /// selected.
    pub fn sample_matching(&mut self, name: &str) -> Option<usize> {
        if self.kit.is_empty() {
            return None;
        }
        self.matching(name)
    }

    /// The names a track named `name` is matched by: its own, and its catalog id when it differs.
    fn names_for(&self, name: &str) -> (Vec<String>, String) {
        let match_name = resolve_instrument_id(self.catalog, name);
        let mut names = vec![normalize_name(name)];
        if normalize_name(&match_name) != names[0] {
            names.push(normalize_name(&match_name));
        }
        (names, match_name)
    }

    /// A candidate of the selected kit whose key is the track name `name` (or its catalog id).
    fn in_kit(&mut self, name: &str) -> Option<usize> {
        let (names, _) = self.names_for(name);
        self.in_kit_by(&names)
    }

    /// A candidate of the selected kit whose key is one of `names`.
    fn in_kit_by(&mut self, names: &[String]) -> Option<usize> {
        let tier1 = self.exact(names, Some(self.kit), None);
        self.pick_from(&tier1)
    }

    /// A candidate of the selected kit whose key is a catalog substitute of the track name `name`,
    /// in the catalog's order. A melodic instrument takes only a melodic one: no tom for a bass.
    fn substitute_in_kit(&mut self, name: &str) -> Option<usize> {
        let catalog = self.catalog;
        let instrument = catalog.by_exact_id(&resolve_instrument_id(catalog, name))?;
        let fits = |id: &str| !instrument.is_melodic || catalog.by_exact_id(id).is_some_and(|i| i.is_melodic);
        let mut fitting = instrument.substitutes.iter().filter(|id| fits(id));
        fitting.find_map(|id| self.in_kit_by(&[normalize_name(id)]))
    }

    /// The candidate that matches the track name `name`: by key in the selected kit,
    /// by a substitute there, by key in another kit, then by a substitute from any.
    fn matching(&mut self, name: &str) -> Option<usize> {
        let (names, match_name) = self.names_for(name);
        if let Some(found) = self.in_kit_by(&names) {
            return Some(found);
        }
        if let Some(found) = self.substitute_in_kit(name) {
            return Some(found);
        }
        let kit = self.kit;
        let tier2 = self.exact(&names, None, Some(kit));
        if let Some(found) = self.pick_from(&tier2) {
            return Some(found);
        }
        self.equivalence(&match_name)
    }

    /// The catalog substitutes of `track_name`.
    fn equivalence(&mut self, track_name: &str) -> Option<usize> {
        let replacements = self.catalog.by_exact_id(track_name)?.substitutes.clone();
        let kit = self.kit;
        for target in &replacements {
            for scope in [Some(kit), None] {
                let ids = self.exact(&[normalize_name(target)], scope, None);
                if let Some(found) = self.pick_from(&ids) {
                    return Some(found);
                }
            }
        }
        for target in &replacements {
            if let Some(found) = self.by_track_name(target, Some(kit)).or_else(|| self.by_track_name(target, None)) {
                return Some(found);
            }
            let synonyms = self.catalog.by_exact_id(target).map(|i| i.synonyms.clone()).unwrap_or_default();
            for synonym in synonyms.iter().filter(|s| !s.contains(['.', '*', '^', '$'])) {
                if let Some(found) =
                    self.by_key_containing(Some(kit), synonym).or_else(|| self.by_key_containing(None, synonym))
                {
                    return Some(found);
                }
            }
        }
        None
    }

    /// A sample whose key contains `search` (any case), drawn among those in scope of `kit`.
    fn by_key_containing(&mut self, kit: Option<&str>, search: &str) -> Option<usize> {
        let search = normalize_name(search);
        if search.is_empty() {
            return None;
        }
        let ids: Vec<usize> = self
            .in_scope(kit, None)
            .iter()
            .filter(|(_, c)| c.key.is_some_and(|key| key.to_uppercase().contains(&search)))
            .map(|(i, _)| *i)
            .collect();
        self.pick_from(&ids)
    }

    /// Exact key, else a candidate of the same
    /// kind (only drum sounds for a drum instrument). The kind is the catalog
    /// category of a catalog id (a conga does not take a ride), else the coarse type.
    fn by_track_name(&mut self, name: &str, kit: Option<&str>) -> Option<usize> {
        let kind = instrument_family(name);
        let category = self.catalog.category_of(&normalize_name(name));
        let same_kind = |key: &str| match category {
            Some(category) => self.catalog.category_of(&normalize_name(key)) == Some(category),
            None => instrument_family(key) == kind,
        };
        let wanted = normalize_name(name);
        let drums_only = self.catalog.by_id(name).is_some_and(|i| i.is_drum);
        let is_drum_sound = |key: &str| self.catalog.by_id(key).is_none_or(|i| i.is_drum);
        let (mut exact, mut same_type) = (Vec::new(), Vec::new());
        for (i, candidate) in self.in_scope(kit, None) {
            let Some(key) = candidate.key else { continue };
            if normalize_name(key) == wanted {
                exact.push(i);
            } else if same_kind(key) && (!drums_only || is_drum_sound(key)) {
                same_type.push(i);
            }
        }
        let candidates = if exact.is_empty() { same_type } else { exact };
        self.pick_from(&candidates)
    }
}

/// A catalog id for the track name, else the name.
fn resolve_instrument_id(catalog: &Catalog, name: &str) -> String {
    if catalog.by_exact_id(name).is_some() {
        return name.to_owned();
    }
    match catalog.from_file_name(name) {
        Some(found) if catalog.by_exact_id(&found.id).is_some() => found.id.clone(),
        _ => name.to_owned(),
    }
}

/// The instrument a sample stands in for, when the auto-assignment gave a track
/// named `track_name` a sample of key `sample_key` for want of its own: a tom
/// for a conga track is `Some("CONGAS")`; `None` when the key is what the name
/// asks, or a variant of it (`HI_CONGAS` for a conga track). A sample of no
/// known instrument (`sample_key` `None`) always stands in.
pub fn substitute_for(track_name: &str, sample_key: Option<&str>) -> Option<String> {
    let wanted = resolve_instrument_id(instruments::catalog(), track_name);
    let Some(key) = sample_key.map(normalize_name) else { return Some(normalize_name(&wanted)) };
    // A variant of the instrument is not a stand-in: a high conga plays a conga track.
    let catalog = instruments::catalog();
    let group = |id: &str| catalog.by_exact_id(id).map(|i| i.variant_of.clone().unwrap_or_else(|| i.id.clone()));
    let same_group = group(&key).is_some() && group(&key) == group(&normalize_name(&wanted));
    (key != normalize_name(track_name) && key != normalize_name(&wanted) && !same_group)
        .then(|| normalize_name(&wanted))
}

/// Under this many samples of its own, an instrument is offered those of its kind too.
const FEW_SAMPLES: usize = 8;

/// The samples of `bank`, of any kit, that a track named `track_name` can
/// play in place of its own, by index: those of its instrument and its
/// variants, then, when they are few, those of the same kind (its category
/// in the catalog and its family: no snare for a kick). Each file once, in the order of the kits.
#[must_use]
pub fn samples_for_track(track_name: &str, bank: &SampleBank) -> Vec<usize> {
    let catalog = instruments::catalog();
    let wanted = normalize_name(&resolve_instrument_id(catalog, track_name));
    let group = |id: &str| catalog.by_exact_id(id).map(|i| i.variant_of.as_deref().unwrap_or(&i.id));
    let (own_group, own_kind) = (group(&wanted), catalog.category_of(&wanted));
    let is_own = |key: &str| key == wanted || (own_group.is_some() && group(key) == own_group);
    let family = instrument_family(&wanted);
    let is_kind =
        |key: &str| own_kind.is_some() && catalog.category_of(key) == own_kind && instrument_family(key) == family;
    let mut paths = HashSet::new();
    let mut keyed: Vec<(usize, String)> = Vec::new();
    for (i, s) in bank.samples().iter().enumerate() {
        if let Some(key) = &s.sample.key
            && paths.insert(s.sample.path.as_str())
        {
            keyed.push((i, normalize_name(key)));
        }
    }
    let (own, others): (Vec<_>, Vec<_>) = keyed.into_iter().partition(|(_, key)| is_own(key));
    let is_few = own.len() < FEW_SAMPLES;
    let kind = others.into_iter().filter(|(_, key)| is_few && is_kind(key));
    own.into_iter().chain(kind).map(|(i, _)| i).collect()
}

/// The synth preset whose name matches a track named `name`, by the rules of
/// the auto-assignment; `None` when none does.
pub fn synth_for(name: &str, synths: &SynthPresets, pick: &mut impl FnMut(usize) -> usize) -> Option<String> {
    let found = AutoAssign::over_synths(synths, pick).matching(name)?;
    synths.keys().get(found).map(|key| (*key).to_owned())
}

/// The synth preset named after a track named `name` (`KICK_SYNTH` for a kick,
/// `BASS_FM` for a bass), without the catalog's substitutes; `None` when none is.
fn synth_named(name: &str, synths: &SynthPresets, pick: &mut impl FnMut(usize) -> usize) -> Option<String> {
    let found = AutoAssign::over_synths(synths, pick).in_kit(name)?;
    synths.keys().get(found).map(|key| (*key).to_owned())
}

/// What `track` plays in kit `kit`: a synth track its preset (a random one
/// when missing or unknown) with the sample its random wave reads
/// (`track_sample`), a track with auto-assign its sample by name, another the
/// sample its `sampleId` names; `pick` draws among equal candidates.
pub fn assign_track(
    track: &Track,
    bank: &SampleBank,
    kit: &str,
    synths: &SynthPresets,
    pick: &mut impl FnMut(usize) -> usize,
) -> TrackSound {
    match assign_sound(track, bank, kit, synths, pick) {
        TrackSound::Synth { key, .. } => TrackSound::Synth { key, sample: track_sample(track, bank, kit) },
        sound => sound,
    }
}

/// The sample of `track` when it plays a synth: the one its `samplePath`
/// names, else the first sample of its instrument, in kit `kit` or another,
/// or of one the catalog gives in its place, as the auto-assignment finds
/// it; `None` when no sample matches it (the synth's random wave then draws
/// its own values), never a sample picked at random.
pub fn track_sample(track: &Track, bank: &SampleBank, kit: &str) -> Option<usize> {
    if !track.auto_assign
        && let Some(i) = track.sample_path.as_deref().and_then(|path| bank.find_path(path))
    {
        return Some(i);
    }
    // Its own draw: the assignment's picks stay as they were.
    AutoAssign::new(bank, kit, &mut |_| 0).sample_matching(&track.name)
}

/// The item of `items` that `pick` draws (an index under `items.len()`,
/// kept to the last); `None` when there is none.
fn pick_in<'t, T>(items: &'t [T], pick: &mut impl FnMut(usize) -> usize) -> Option<&'t T> {
    if items.is_empty() {
        return None;
    }
    items.get(pick(items.len()).min(items.len() - 1))
}

/// What `track` plays, a synth's sample left out.
fn assign_sound(
    track: &Track,
    bank: &SampleBank,
    kit: &str,
    synths: &SynthPresets,
    pick: &mut impl FnMut(usize) -> usize,
) -> TrackSound {
    if track.use_synth {
        let key = track.synth_preset.as_deref().filter(|k| synths.get(k).is_some()).map(str::to_owned);
        return match key {
            Some(key) => synth(key),
            None => pick_in(&synths.keys(), pick).map_or(TrackSound::None, |key| synth((*key).to_owned())),
        };
    }
    if !track.auto_assign {
        return track
            .sample_path
            .as_deref()
            .and_then(|path| bank.find_path(path))
            .map_or(TrackSound::None, TrackSound::Sample);
    }
    if bank.samples().is_empty() || kit.is_empty() {
        // No kit to play: only a melodic track gets its preset (below).
        return melodic_synth(track, synths, pick).unwrap_or_default();
    }
    // The instrument, or a variant of it, in the selected kit.
    let own = AutoAssign::new(bank, kit, pick).kit_only().matching(&track.name);
    if let Some(i) = own.filter(|&i| substitute_for(&track.name, bank.samples()[i].sample.key.as_deref()).is_none()) {
        return TrackSound::Sample(i);
    }
    // A sound the selected kit lacks: the synth preset of its name, before another kit's sample.
    if let Some(key) = synth_named(&track.name, synths, pick) {
        return synth(key);
    }
    // No preset either: what stands in for it in the selected kit, before another kit's sample.
    if let Some(i) = AutoAssign::new(bank, kit, pick).substitute_in_kit(&track.name) {
        return TrackSound::Sample(i);
    }
    let sample = AutoAssign::new(bank, kit, pick).sample_for(&track.name);
    let own = sample.filter(|&i| substitute_for(&track.name, bank.samples()[i].sample.key.as_deref()).is_none());
    if let Some(i) = own {
        return TrackSound::Sample(i);
    }
    melodic_synth(track, synths, pick).unwrap_or_else(|| sample.map_or(TrackSound::None, TrackSound::Sample))
}

/// For a melodic track no sample of its instrument plays: the synth preset of its
/// name or of a substitute, rather than a drum sound or another instrument's.
fn melodic_synth(track: &Track, synths: &SynthPresets, pick: &mut impl FnMut(usize) -> usize) -> Option<TrackSound> {
    if !is_melodic(&track.name) {
        return None;
    }
    synth_for(&track.name, synths, pick).map(synth)
}

/// The synth preset `key`, its sample not found yet.
fn synth(key: String) -> TrackSound {
    TrackSound::Synth { key, sample: None }
}

/// Whether a track named `name` plays a melodic instrument of the catalog (a lead, a pad, a piano).
fn is_melodic(name: &str) -> bool {
    let id = resolve_instrument_id(instruments::catalog(), name);
    instruments::catalog().by_exact_id(&id).is_some_and(|i| i.is_melodic)
}

#[cfg(test)]
mod tests;
