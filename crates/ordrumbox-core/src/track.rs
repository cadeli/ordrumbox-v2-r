//! A track of a pattern: its parameters, its
//! notes, and how it is loaded and saved.

use std::collections::HashMap;
use std::ops::RangeInclusive;

use crate::auto_values::{AutoDensity, LineSeed};
use crate::chance::Chance;
use crate::drum_taxonomy::{mono_from_track_name, pan_from_track_name};
use crate::effect_types::{DelayType, FilterSlope, FilterType, ReverbType, SaturationType};
use crate::groove::Groove;
use crate::json::{Object, Value};
use crate::json_record;
use crate::lfo;
use crate::note::{Note, decode_notes, encode_notes};
use crate::num::round2;
use crate::pattern::{DEFAULT_BEAT_COUNT, GROOVE_AMOUNT_RANGE};
use crate::record::{Issue, JsonField, SetField, check_duplicate, out_of_range};
use crate::steps::{MAX_BEATS, MAX_LOADED_BEATS, MAX_LOADED_STEPS, MAX_LOADED_STEPS_PER_BEAT, absolute_step};

json_record! {
    /// One track. Table fields are saved only when they differ from their
    /// default (except `pan`, see `Track::to_json`); their order is the
    /// order of the keys in the file.
    pub struct Track {
        /// Display name; also picks the default pan (`KICK`, `SNARE`…).
        name: String = String::new() => "name",
        /// Pick the sample from the track name.
        auto_assign: bool = true => "autoAssign" | "useAutoAssignSound",
        /// The sample this track plays when it is not auto-assigned: its
        /// path in the kits (`real/kick.wav`); `None` for none.
        sample_path: Option<String> = None => "samplePath" | "sampleId",
        /// Beats in the track (independent of the pattern's).
        beat_count: i32 = DEFAULT_BEAT_COUNT => "beatCount",
        /// Grid subdivision: steps per beat, 1–8 for an edit, up to
        /// [`MAX_LOADED_STEPS_PER_BEAT`] from a file ([`Track::steps_per_beat`]).
        steps_per_beat: i32 = DEFAULT_STEPS_PER_BEAT => "stepsPerBeat",
        /// Loop point in steps; `None` loops over the track length.
        loop_steps: Option<i32> = None => "loopLength" | "loopAtStep",
        /// The track's own groove, which it plays in place of its pattern's
        /// (`Pattern::groove_of`); `None`: it plays the pattern's.
        groove: Option<Groove> = None => "groove",
        /// How much of its own groove plays, 0–1: the delay, in beats, of its
        /// latest step. Without a groove of its own, the pattern's amount plays.
        groove_amount: f64 = 0.0 => "grooveAmount" | "swingAmount",
        volume: f64 = 1.0 => "volume" | "velocity",
        /// LFO objects (`{freq, min, max, phase, type}`) are kept as written
        /// and read leniently when played (see [`crate::lfo`]).
        volume_lfo: Option<Object> = None => "volumeLfo" | "velocityLfo",
        /// Transposition in semitones.
        transpose: f64 = 0.0 => "transpose" | "pitch",
        transpose_lfo: Option<Object> = None => "transposeLfo" | "pitchLfo",
        pan: f64 = 0.0 => "pan",
        pan_lfo: Option<Object> = None => "panLfo",
        solo: bool = false => "solo",
        mute: bool = false => "mute",
        /// Auto mode: the generation engine drives the track.
        auto_mode: bool = false => "autoMode" | "auto",
        use_synth: bool = false => "useSynth" | "useSoftSynth",
        mono: bool = false => "mono",
        /// Each note lasts until the next one of the track starts (the last one, to the pass end).
        legato: bool = false => "legato",
        /// Choke group, 1 to [`MAX_CHOKE_GROUPS`]: a note of a track of the
        /// group cuts the sound of every track of it (an open hi-hat by a
        /// closed one). `None`: the track cuts nothing.
        choke_group: Option<i32> = None => "chokeGroup",
        /// Variation amounts, 0–100.
        hit_variation: f64 = 0.0 => "hitVariation" | "variation",
        note_variation: f64 = 0.0 => "noteVariation" | "variation2",
        /// Base probability of every note, 0–1.
        probability: f64 = 1.0 => "probability",
        /// Per-note chances of the auto engine (files: 0–100).
        auto_pitch_chance: Chance = Chance::new(0.5) => "autoPitchChance" | "probPitch" | "prob_pitch",
        auto_velocity_chance: Chance = Chance::new(0.5) => "autoVelocityChance" | "probVelocity" | "prob_velocity",
        auto_silence_chance: Chance = Chance::new(0.5) => "autoSilenceChance" | "probSilence" | "prob_silence",
        auto_fill_chance: Chance = Chance::new(0.5) => "autoFillChance" | "probFill" | "prob_fill",
        auto_ghost_chance: Chance = Chance::new(0.5) => "autoGhostChance" | "probGhost" | "prob_ghost",
        auto_retrigger_chance: Chance = Chance::new(0.5) => "autoRetriggerChance" | "probRetrigger" | "prob_retrig",
        auto_euclidean_chance: Chance = Chance::new(0.5) => "autoEuclideanChance" | "probEuclidean" | "prob_euclid",
        auto_note_probability_chance: Chance = Chance::new(0.5) => "autoNoteProbabilityChance" | "probNote" | "prob_note",
        auto_note_probability_range: f64 = 100.0 => "autoNoteProbabilityRange" | "probNoteDepth" | "prob_note_depth",
        auto_arp_chance: Chance = Chance::new(0.5) => "autoArpChance" | "probArp" | "prob_arp",
        /// Semitone span of pitch randomization, 1–24.
        pitch_range: f64 = 12.0 => "pitchRange" | "pitch_range",
        pitch_scale_lock: bool = false => "pitchScaleLock" | "pitch_scale_lock",
        auto_variant: String = String::new() => "autoVariant" | "auto_variant",
        /// How full a melodic line plays in auto mode; none: the section's.
        auto_density: AutoDensity = AutoDensity::default() => "autoDensity" | "auto_density",
        /// Drum generation (`compose`): hits in a measure; `None` = the style's.
        compose_hits_per_measure: Option<f64> = None => "composeHitsPerMeasure",
        /// 0–100: weights flattened toward the weak steps; `None` = the style's.
        compose_complexity: Option<f64> = None => "composeComplexity",
        /// 0–100: how syncopated the line is; `None` = the style's.
        compose_syncopation: Option<f64> = None => "composeSyncopation",
        /// -100–100: avoids (−) or follows (+) the style's coupled part; `None` = the style's.
        compose_coupling: Option<f64> = None => "composeCoupling",
        /// 0–100: hits moved from one loop to the next in auto mode; `None` = the style's.
        compose_variation: Option<f64> = None => "composeVariation",
        /// 0–100: how much the style's weights count against the plain meter.
        compose_style_weight: f64 = 100.0 => "composeStyleWeight",
        /// Seed of the drum line; none: a new line each time.
        compose_seed: LineSeed = LineSeed::default() => "composeSeed",
        /// The generation leaves the track as it is (its line, its settings).
        compose_lock: bool = false => "composeLock",
        filter_type: FilterType = FilterType::Allpass => "filterType",
        filter_cutoff_lfo: Option<Object> = None => "filterCutoffLfo" | "filterFreqLfo",
        /// Hz.
        filter_cutoff: f64 = MIN_FILTER_FREQ => "filterCutoff" | "filterFreq",
        filter_q_lfo: Option<Object> = None => "filterQLfo",
        filter_q: f64 = 0.707 => "filterQ",
        filter_slope: FilterSlope = FilterSlope::Db12 => "filterSlope",
        reverb_type: ReverbType = ReverbType::None => "reverbType",
        reverb_mix: f64 = 0.0 => "reverbMix" | "reverbAmount",
        delay_type: DelayType = DelayType::Tape => "delayType",
        delay_beats: f64 = 1.0 => "delayBeats" | "delayTime",
        delay_mix: f64 = 0.0 => "delayMix" | "delayDepth",
        /// Share of each repeat fed back, 0–0.95 (not for `slap`: one echo).
        delay_feedback: f64 = 0.4 => "delayFeedback",
        /// Send to the shared echo return, 0–1, after volume and pan.
        echo_send: f64 = 0.0 => "echoSend",
        /// Send to the shared reverb return, 0–1, after volume and pan.
        reverb_send: f64 = 0.0 => "reverbSend",
        saturation_type: SaturationType = SaturationType::Soft => "saturationType",
        saturation_mix: f64 = 0.0 => "saturationMix" | "saturationAmount",
        saturation_on: bool = true => "saturationOn" | "sat",
        /// Bitcrusher amount, 0–1, in the saturation's panel (its LED counts).
        bitcrush: f64 = 0.0 => "bitcrush",
        /// Hard clipper amount, 0–1, in the saturation's panel (its LED counts).
        hard_clip: f64 = 0.0 => "hardClip",
        reverb_on: bool = true => "reverbOn",
        delay_on: bool = true => "delayOn",
        /// Compressor dry/wet, 0–1 (parallel compression); 0 is off.
        comp_mix: f64 = 0.0 => "compMix",
        /// Compressor threshold, dBFS, -60–0.
        comp_threshold_db: f64 = -18.0 => "compThresholdDb",
        /// Compressor ratio, 1–20 (dB in for one dB out over the threshold).
        comp_ratio: f64 = 4.0 => "compRatio",
        /// Compressor attack and release, ms.
        comp_attack_ms: f64 = 10.0 => "compAttackMs",
        comp_release_ms: f64 = 100.0 => "compReleaseMs",
        /// Name of the track whose sound is this track's sidechain key (its
        /// compressor listens to it, and `duck_amount` lowers the volume by
        /// it); empty is none.
        sidechain_source: String = String::new() => "sidechainSource",
        /// Share of the volume a key at full level takes off, 0–1; 0 is off.
        duck_amount: f64 = 0.0 => "duckAmount",
        /// Milliseconds the volume takes to come back once the key falls.
        duck_release_ms: f64 = 150.0 => "duckReleaseMs",
        /// Synth preset played when `use_synth` is on.
        synth_preset: Option<String> = None => "synthPreset" | "synthSoundKey",
        // Not settings of the track editor: written by the auto generator / scale picker,
        // saved only when set.
        /// Hit variation amount in auto mode, 0–100 (Groovy's Var Hits); the
        /// generator picks one while it is `None`.
        auto_hit_variation: Option<f64> = None => "autoHitVariation" | "auto_variation",
        /// Note variation amount in auto mode, 0–100 (Engine's Var Notes); the
        /// generator picks one while it is `None`.
        auto_note_variation: Option<f64> = None => "autoNoteVariation" | "auto_variation2",
        /// Scale (a key of scales.json) the pitch variation snaps to when `pitch_scale_lock` is on.
        scale_name: Option<String> = None => "scaleName",
    }
    other_fields {
        notes: Vec<Note> = Vec::new(),
        /// Keys this model does not know, kept and written back as they were.
        extra: Object = Object::new(),
    }
}

/// The bounds of the numeric settings an edit clamps to.
const VALUE_RANGES: [(&str, f64, f64); 50] = [
    ("volume", VOLUME_RANGE.0, VOLUME_RANGE.1),
    ("pan", PAN_RANGE.0, PAN_RANGE.1),
    ("transpose", TRANSPOSE_RANGE.0, TRANSPOSE_RANGE.1),
    ("beatCount", 1.0, MAX_BEATS as f64),
    ("stepsPerBeat", 1.0, MAX_STEPS_PER_BEAT as f64),
    ("loopLength", 0.0, MAX_LOOP_STEPS),
    ("chokeGroup", 1.0, MAX_CHOKE_GROUPS as f64),
    ("grooveAmount", GROOVE_AMOUNT_RANGE.0, GROOVE_AMOUNT_RANGE.1),
    ("filterCutoff", MIN_FILTER_FREQ, MAX_FILTER_FREQ),
    ("filterQ", MIN_FILTER_Q, MAX_FILTER_Q),
    ("filterSlope", 12.0, 24.0),
    ("reverbMix", 0.0, 1.0),
    ("delayBeats", 0.0, 4.0),
    ("delayMix", 0.0, 1.0),
    ("delayFeedback", DELAY_FEEDBACK_RANGE.0, DELAY_FEEDBACK_RANGE.1),
    ("echoSend", 0.0, 1.0),
    ("reverbSend", 0.0, 1.0),
    ("saturationMix", 0.0, 1.0),
    ("bitcrush", 0.0, 1.0),
    ("hardClip", 0.0, 1.0),
    ("compMix", 0.0, 1.0),
    ("compThresholdDb", COMP_THRESHOLD_DB_RANGE.0, COMP_THRESHOLD_DB_RANGE.1),
    ("compRatio", COMP_RATIO_RANGE.0, COMP_RATIO_RANGE.1),
    ("compAttackMs", COMP_ATTACK_MS_RANGE.0, COMP_ATTACK_MS_RANGE.1),
    ("compReleaseMs", COMP_RELEASE_MS_RANGE.0, COMP_RELEASE_MS_RANGE.1),
    ("duckAmount", 0.0, 1.0),
    ("duckReleaseMs", DUCK_RELEASE_MS_RANGE.0, DUCK_RELEASE_MS_RANGE.1),
    ("hitVariation", 0.0, 100.0),
    ("noteVariation", 0.0, 100.0),
    ("autoPitchChance", 0.0, 100.0),
    ("autoVelocityChance", 0.0, 100.0),
    ("autoSilenceChance", 0.0, 100.0),
    ("autoFillChance", 0.0, 100.0),
    ("autoGhostChance", 0.0, 100.0),
    ("autoRetriggerChance", 0.0, 100.0),
    ("autoEuclideanChance", 0.0, 100.0),
    ("autoNoteProbabilityChance", 0.0, 100.0),
    ("autoNoteProbabilityRange", 0.0, 100.0),
    ("autoArpChance", 0.0, 100.0),
    ("pitchRange", 1.0, 24.0),
    ("autoDensity", -1.0, 1.0),
    ("autoHitVariation", 0.0, 100.0),
    ("autoNoteVariation", 0.0, 100.0),
    ("composeHitsPerMeasure", 0.0, 64.0),
    ("composeComplexity", 0.0, 100.0),
    ("composeSyncopation", 0.0, 100.0),
    ("composeCoupling", -100.0, 100.0),
    ("composeVariation", 0.0, 100.0),
    ("composeStyleWeight", 0.0, 100.0),
    ("composeSeed", 0.0, 9999.0),
];

/// Ranges of the compressor's settings: threshold (dBFS), ratio, attack
/// and release (ms).
pub const COMP_THRESHOLD_DB_RANGE: (f64, f64) = (-60.0, 0.0);
pub const COMP_RATIO_RANGE: (f64, f64) = (1.0, 20.0);
pub const COMP_ATTACK_MS_RANGE: (f64, f64) = (0.1, 200.0);
pub const COMP_RELEASE_MS_RANGE: (f64, f64) = (10.0, 2000.0);
/// Range of the sidechain ducking's release, ms.
pub const DUCK_RELEASE_MS_RANGE: (f64, f64) = (10.0, 2000.0);

/// The `samplePath` the web version writes for "no sample": read as `None`.
const WEB_NO_SAMPLE: &str = "NOT_DEFINED";

/// Table keys that are not track settings:
/// an edit never sets them.
const NOT_SETTINGS: [&str; 1] = ["scaleName"];

/// Variation amounts an auto track uses until the generator has picked its own.
const AUTO_HIT_VARIATION_FALLBACK: f64 = 60.0;
const AUTO_NOTE_VARIATION_FALLBACK: f64 = 40.0;

/// Keys written rounded to 2 decimals.
const ROUND_2D: [&str; 17] = [
    "volume",
    "pan",
    "reverbMix",
    "delayMix",
    "delayFeedback",
    "delayBeats",
    "echoSend",
    "reverbSend",
    "saturationMix",
    "bitcrush",
    "hardClip",
    "compMix",
    "compRatio",
    "duckAmount",
    "grooveAmount",
    "filterCutoff",
    "filterQ",
];

/// Tracks a pattern plays, each through its own strip: an edit adds no
/// track past them, a load reports the tracks beyond.
pub const MAX_TRACKS: usize = 64;
/// What a file may give for a track's lengths, by key; a value out of it
/// is reported and the default kept.
const LOADED_RANGES: [(&str, RangeInclusive<i32>); 4] = [
    ("beatCount", 1..=MAX_LOADED_BEATS),
    ("stepsPerBeat", 1..=MAX_LOADED_STEPS_PER_BEAT),
    ("loopLength", 0..=MAX_LOADED_STEPS),
    ("chokeGroup", 0..=MAX_CHOKE_GROUPS),
];
/// Choke groups a track can be in, numbered from 1.
pub const MAX_CHOKE_GROUPS: i32 = 8;
/// Steps a beat can be divided into.
pub const MAX_STEPS_PER_BEAT: i32 = 8;
/// Steps per beat of a new track: the usual sixteenth-note grid.
pub const DEFAULT_STEPS_PER_BEAT: i32 = 4;
/// The bounds of a track's volume, its pan (left to right) and its
/// transposition in semitones.
pub const VOLUME_RANGE: (f64, f64) = (0.0, 1.0);
pub const PAN_RANGE: (f64, f64) = (-1.0, 1.0);
pub const TRANSPOSE_RANGE: (f64, f64) = (-24.0, 24.0);
/// The bounds of the delay's feedback: under 1, so that the echoes die out.
pub const DELAY_FEEDBACK_RANGE: (f64, f64) = (0.0, 0.95);
/// The longest loop a track's `loopLength` may set, in steps.
pub const MAX_LOOP_STEPS: f64 = 1024.0;
/// Lowest frequency a filter cutoff can take, in Hz.
pub const MIN_FILTER_FREQ: f64 = 20.0;
/// Highest frequency a filter cutoff can take, in Hz.
pub const MAX_FILTER_FREQ: f64 = 20_000.0;
/// Lowest Q (resonance) a filter can take.
pub const MIN_FILTER_Q: f64 = 0.707;
/// Highest Q (resonance) a filter can take.
pub const MAX_FILTER_Q: f64 = 18.707;

impl Track {
    /// A new track: `beat_count` beats at `steps_per_beat` (1 to
    /// [`MAX_STEPS_PER_BEAT`]), looping over its whole length, panned from its name, mono when it
    /// is a bass.
    pub fn new(name: &str, beat_count: i32, steps_per_beat: i32) -> Self {
        assert!((1..=MAX_STEPS_PER_BEAT).contains(&steps_per_beat), "steps per beat {steps_per_beat}");
        Self {
            name: name.to_owned(),
            beat_count,
            steps_per_beat,
            loop_steps: Some(beat_count * steps_per_beat),
            pan: pan_from_track_name(name),
            mono: mono_from_track_name(name),
            ..Self::default()
        }
    }

    /// Steps per beat, at least one: what a damaged file gives below it
    /// counts as one, as everything that plays or draws the track reads it.
    #[must_use]
    pub fn steps_per_beat(&self) -> i32 {
        self.steps_per_beat.max(1)
    }

    /// Beats in the track, at least one (as [`Track::steps_per_beat`]).
    #[must_use]
    pub fn beat_count(&self) -> i32 {
        self.beat_count.max(1)
    }

    /// Steps in the whole track, its beats by its steps per beat, as they
    /// play and are drawn.
    #[must_use]
    pub fn step_count(&self) -> i64 {
        i64::from(self.beat_count()) * i64::from(self.steps_per_beat())
    }

    /// The loop point at the track's end, where it loops over its whole
    /// length: [`Track::step_count`] as a loop length.
    #[must_use]
    pub fn whole_loop_steps(&self) -> i32 {
        self.beat_count().saturating_mul(self.steps_per_beat())
    }

    /// Whether its loop point is set at its end ([`Track::whole_loop_steps`]).
    #[must_use]
    pub fn loops_whole(&self) -> bool {
        self.loop_steps == Some(self.whole_loop_steps())
    }

    /// The hit variation amount (0–100) of a track in auto mode: its own, else the fallback.
    pub fn auto_hit_amount(&self) -> f64 {
        self.auto_hit_variation.unwrap_or(AUTO_HIT_VARIATION_FALLBACK)
    }

    /// The note variation amount (0–100) of a track in auto mode: its own, else the fallback.
    pub fn auto_note_amount(&self) -> f64 {
        self.auto_note_variation.unwrap_or(AUTO_NOTE_VARIATION_FALLBACK)
    }

    /// The track's choke group, when it is in one of 1 to [`MAX_CHOKE_GROUPS`].
    #[must_use]
    pub fn choke(&self) -> Option<u8> {
        self.choke_group.filter(|g| (1..=MAX_CHOKE_GROUPS).contains(g)).and_then(|g| u8::try_from(g).ok())
    }

    /// Whether `key` is a track setting an edit may change.
    /// A web-version key (`prob_pitch`, `velocity`…) counts as its current one.
    pub fn is_setting(key: &str) -> bool {
        Self::canonical_key(key).is_some_and(|key| !NOT_SETTINGS.contains(&key))
    }

    /// The chance each of its notes plays, before the note's own: its
    /// probability, a manual-mode control (1 in auto mode).
    #[must_use]
    pub fn effective_probability(&self) -> f64 {
        if self.auto_mode { 1.0 } else { self.probability }
    }

    /// Bounds an edit clamps the numeric setting `key` to.
    pub fn value_range(key: &str) -> Option<(f64, f64)> {
        let key = Self::canonical_key(key)?;
        VALUE_RANGES.iter().find(|(k, _, _)| *k == key).map(|&(_, min, max)| (min, max))
    }

    /// Load a track: decode compact notes, take
    /// the pan from the name when the file has none, fill defaults, switch
    /// auto-assign off for synth tracks, fold note steps past their beat.
    /// Values of the wrong type are reported and replaced by their default.
    pub(crate) fn from_json(value: &Value, at: &str, issues: &mut Vec<Issue>) -> Option<Self> {
        let Some(object) = value.as_object() else {
            issues.push(Issue::new(at, "track is not an object, skipped"));
            return None;
        };
        let mut track = Self::default();
        let mut seen = Vec::new();
        let mut swing_resolution = None;
        let mut toolbar_auto = false;
        for (key, value) in object.iter() {
            check_duplicate(&mut seen, Self::canonical_key(key), key, at, issues);
            match key {
                // `fxSelected`: an editor tab the web version saved with the track.
                "notes" | "noteKeys" | "fxSelected" => {}
                // Older files: the swing's grid, read as a groove below.
                "swingResolution" => match i32::from_json(value) {
                    Some(resolution) => swing_resolution = Some(resolution),
                    None => issues.push(Issue::new(format!("{at}.{key}"), i32::refusal(value))),
                },
                // Earlier releases: the ♫ buttons' own auto flag, beside
                // `autoMode`; either one on is auto mode.
                "_toolbarAuto" => toolbar_auto = value.is_true(),
                _ if Self::canonical_key(key)
                    .and_then(|field| LOADED_RANGES.iter().find(|(k, _)| *k == field))
                    .is_some_and(|(_, range)| out_of_range(value, range, format!("{at}.{key}"), issues)) => {}
                _ => match track.set_field(key, value) {
                    SetField::Set => {}
                    SetField::WrongType if key == "pan" => {
                        let message = format!("not a number ({value}), pan taken from the track name");
                        issues.push(Issue::new(format!("{at}.pan"), message));
                    }
                    SetField::WrongType => {
                        issues.push(Issue::new(format!("{at}.{key}"), Self::refusal(key, value)));
                    }
                    SetField::Unknown => {
                        track.extra.insert(key, value.clone());
                    }
                },
            }
        }
        track.auto_mode |= toolbar_auto;
        // A straight swing plays the pattern's groove, straight in those files.
        if let Some(resolution) = swing_resolution.filter(|_| !object.contains_key("groove")) {
            track.groove = Some(Groove::swing(resolution)).filter(|groove| !groove.is_straight());
        }
        if !object.get("pan").is_some_and(|pan| pan.as_f64().is_some()) {
            track.pan = pan_from_track_name(&track.name);
        }
        track.report_lfos(at, issues);
        if track.use_synth {
            track.auto_assign = false;
        }
        if track.sample_path.as_deref().is_some_and(|path| path.is_empty() || path == WEB_NO_SAMPLE) {
            track.sample_path = None;
        }
        match object.get("notes") {
            Some(Value::Array(notes)) => track.notes = decode_notes(notes, object.get("noteKeys"), at, issues),
            Some(Value::Null) | None => {}
            Some(_) => issues.push(Issue::new(format!("{at}.notes"), "notes is not an array, skipped")),
        }
        let spb = track.steps_per_beat();
        for note in &mut track.notes {
            note.wrap_grid_position(spb);
        }
        Some(track)
    }

    /// What the track's LFOs cannot read, as issues at `at`.
    fn report_lfos(&self, at: &str, issues: &mut Vec<Issue>) {
        let lfos = [
            ("volumeLfo", &self.volume_lfo),
            ("transposeLfo", &self.transpose_lfo),
            ("panLfo", &self.pan_lfo),
            ("filterCutoffLfo", &self.filter_cutoff_lfo),
            ("filterQLfo", &self.filter_q_lfo),
        ];
        for (key, lfo) in lfos {
            let problems = lfo.as_ref().map(lfo::problems).unwrap_or_default();
            issues.extend(problems.into_iter().map(|p| Issue::new(format!("{at}.{key}.{}", p.at), p.message)));
        }
    }

    /// Save a track: non-default fields only
    /// (some rounded to 2 decimals), unknown keys as they came, then the notes
    /// in compact form. `pan` is also written when it differs from the pan the
    /// name implies, even at 0: a renamed track must not be re-panned on load.
    pub(crate) fn to_json(&self) -> Value {
        let name_pan = pan_from_track_name(&self.name);
        let mut object = Object::new();
        for (key, value, is_default) in self.table_fields() {
            let keep = !is_default || (key == "pan" && self.pan != name_pan);
            if keep {
                let value = match value {
                    Value::Number(n) if ROUND_2D.contains(&key) => Value::Number(round2(n)),
                    other => other,
                };
                object.insert(key, value);
            }
        }
        for (key, value) in self.extra.iter() {
            object.insert(key, value.clone());
        }
        if !self.notes.is_empty() {
            let (header, notes) = encode_notes(&self.notes, self.steps_per_beat());
            object.insert("noteKeys", Value::Array(header));
            object.insert("notes", Value::Array(notes));
        }
        Value::Object(object)
    }
}

/// What a note sounds like, wherever it is:
/// every field but its beat and step — its `stepPercent` included, as in
/// the app every note has one, so only notes on the same step
/// of their beat compare equal.
fn audible_signature(note: &Note, steps_per_beat: i32) -> String {
    let mut signature: Vec<String> = note
        .table_fields()
        .into_iter()
        .filter(|(key, ..)| !matches!(*key, "beat" | "step"))
        .map(|(key, value, _)| format!("{key}={}", value.to_json()))
        .collect();
    signature.push(format!("stepPercent={}", Value::from(note.step_percent(steps_per_beat)).to_json()));
    signature.join(",")
}

impl Track {
    /// Whether a note of the track locks a parameter of its strip.
    #[must_use]
    pub fn has_locks(&self) -> bool {
        self.notes.iter().any(Note::has_lock)
    }

    /// Steps the track spans: its beats, widened to its last note.
    fn step_length(&self) -> i64 {
        let spb = self.steps_per_beat();
        let last = self.notes.iter().map(|n| absolute_step(n.beat, n.step, spb) + 1).max().unwrap_or(0);
        self.step_count().max(last)
    }

    /// The signatures of the notes on each step, `map` folding the steps.
    fn step_signatures<'a>(
        notes: impl Iterator<Item = &'a Note>,
        spb: i32,
        map: impl Fn(i64) -> i64,
    ) -> HashMap<i64, String> {
        let mut steps: HashMap<i64, Vec<String>> = HashMap::new();
        for note in notes {
            let step = map(absolute_step(note.beat, note.step, spb));
            if step >= 0 {
                steps.entry(step).or_default().push(audible_signature(note, spb));
            }
        }
        steps
            .into_iter()
            .map(|(step, mut signatures)| {
                signatures.sort();
                (step, signatures.join("|"))
            })
            .collect()
    }

    /// Shorten the track to its shortest loop, when its notes repeat one
    /// (the tools panel's Compact Tracks): the
    /// loop point set, the notes past it removed, the rest sorted by step.
    /// The loop is taken only when it removes a note. Whether it changed.
    pub fn compact_loop(&mut self) -> bool {
        let spb = self.steps_per_beat();
        let total = self.step_length();
        if total <= 1 || self.notes.is_empty() {
            return false;
        }
        let current = self.loop_steps.map(i64::from).filter(|&l| l > 0).unwrap_or(total);
        let step_of = |n: &Note| absolute_step(n.beat, n.step, spb);
        let original = Self::step_signatures(self.notes.iter(), spb, |s| s);
        let Some(loop_at) = (1..current).find(|&loop_at| {
            let looped =
                Self::step_signatures(self.notes.iter().filter(|n| step_of(n) < loop_at), spb, |s| s % loop_at);
            (0..total).all(|step| original.get(&step) == looped.get(&(step % loop_at)))
        }) else {
            return false;
        };
        // A loop past every note (notes gathered at the track end) would
        // only move the loop point: nothing to compact.
        if self.notes.iter().all(|n| step_of(n) < loop_at) {
            return false;
        }
        self.notes.retain(|n| step_of(n) < loop_at);
        self.notes.sort_by_key(step_of);
        self.loop_steps = Some(loop_at as i32);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    #[test]
    fn step_count_reads_the_clamped_steps_per_beat_and_beats() {
        let track = Track::new("KICK", 4, 4);
        assert_eq!(track.step_count(), 16);
        let damaged = Track { steps_per_beat: 0, beat_count: -2, ..track };
        assert_eq!(damaged.step_count(), 1);
    }

    fn load(text: &str) -> (Track, Vec<Issue>) {
        let mut issues = Vec::new();
        let track = Track::from_json(&json::parse(text).unwrap(), "t", &mut issues).unwrap();
        (track, issues)
    }

    #[test]
    fn an_unknown_filter_or_delay_type_is_reported_and_the_default_kept() {
        let (track, issues) = load(r#"{"filterType":"lopass","delayType":"pingpong"}"#);
        assert_eq!((track.filter_type, track.delay_type), (FilterType::Allpass, DelayType::PingPong));
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].at, "t.filterType");
        assert!(issues[0].message.starts_with(r#"unknown name ("lopass"), default kept; one of allpass, lowpass"#));
        assert_eq!(load(r#"{"filterType":"notch"}"#).0.to_json().get("filterType"), Some(&Value::from("notch")));
    }

    #[test]
    fn the_old_toolbar_auto_flag_is_auto_mode_and_is_not_written() {
        let (track, issues) = load(r#"{"_toolbarAuto":true}"#);
        assert!(issues.is_empty() && track.auto_mode);
        assert_eq!(track.to_json().get("_toolbarAuto"), None);
        assert!(!load(r#"{"autoMode":false,"_toolbarAuto":false}"#).0.auto_mode);
    }

    #[test]
    fn the_web_no_sample_is_no_sample() {
        assert_eq!(load(r#"{"sampleId":"NOT_DEFINED"}"#).0.sample_path, None);
        assert_eq!(load(r#"{"samplePath":""}"#).0.sample_path, None);
        assert_eq!(load(r#"{"samplePath":"real/kick.wav"}"#).0.sample_path.as_deref(), Some("real/kick.wav"));
        assert_eq!(load(r#"{"sampleId":"NOT_DEFINED"}"#).0.to_json().get("samplePath"), None);
    }

    #[test]
    fn a_new_bass_track_is_mono() {
        assert!(Track::new("BASS", 4, 4).mono);
        assert!(Track::new("Synth Bass", 4, 4).mono);
        assert!(!Track::new("KICK", 4, 4).mono);
        assert!(!load(r#"{"name":"BASS"}"#).0.mono, "a loaded track keeps its own setting");
    }

    #[test]
    fn a_choke_group_is_read_written_and_bounded() {
        let (_, issues) = load(r#"{"panLfo":{"freq":"fast","type":"sinus"},"volumeLfo":{"type":2,"min":0.2}}"#);
        assert_eq!(
            issues,
            [
                Issue::new("t.panLfo.freq", r#"not a number ("fast"), 1 played"#),
                Issue::new(
                    "t.panLfo.type",
                    r#"unknown waveform ("sinus"), sine played; one of sine, triangle, sawtooth, square, random"#
                ),
            ]
        );
        let (track, issues) = load(r#"{"name":"OHH","chokeGroup":2}"#);
        assert_eq!((track.choke(), issues.len()), (Some(2), 0));
        assert_eq!(track.to_json().as_object().and_then(|o| o.get("chokeGroup").cloned()), Some(Value::Number(2.0)));
        assert_eq!(Track::default().to_json().as_object().and_then(|o| o.get("chokeGroup").cloned()), None);
        let (track, issues) = load(r#"{"name":"OHH","chokeGroup":9}"#);
        assert_eq!(track.choke(), None);
        assert_eq!(issues, [Issue::new("t.chokeGroup", "past 8 (9), default kept")]);
        assert_eq!(Track { choke_group: Some(0), ..Track::default() }.choke(), None);
        assert_eq!(Track::value_range("chokeGroup"), Some((1.0, 8.0)));
    }

    #[test]
    fn an_old_swing_is_read_as_a_groove() {
        let (track, issues) = load(r#"{"name":"HAT","swingResolution":2,"swingAmount":0.3}"#);
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!((track.groove.clone(), track.groove_amount), (Some(Groove::swing(2)), 0.3));
        assert!(track.extra.is_empty(), "no key kept as unknown");
        assert_eq!(
            track.to_json().to_json(),
            r#"{"name":"HAT","groove":{"timing":[0,1]},"grooveAmount":0.3}"#,
            "written as a groove only"
        );
        let (track, _) = load(r#"{"name":"HAT","swingResolution":3,"groove":{"timing":[0,0.5]},"grooveAmount":0.3}"#);
        assert_eq!(track.groove.and_then(|g| g.swing_resolution()), None, "the groove written wins over the old grid");
        let (track, _) = load(r#"{"name":"HAT","swingResolution":1,"swingAmount":0.3}"#);
        assert_eq!(track.groove, None, "a straight swing plays the pattern's groove");
        let (_, issues) = load(r#"{"swingResolution":"two"}"#);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].at, "t.swingResolution");
    }

    #[test]
    fn pan_comes_from_the_name_only_when_missing() {
        assert_eq!(load(r#"{"name":"SNARE"}"#).0.pan, 0.3);
        assert_eq!(load(r#"{"name":"SNARE","pan":0}"#).0.pan, 0.0);
        assert_eq!(load(r#"{"name":"SNARE","pan":"left"}"#).0.pan, 0.3);
    }

    #[test]
    fn pan_is_saved_when_it_differs_from_the_name() {
        let saved = |text: &str| load(text).0.to_json().get("pan").cloned();
        assert_eq!(saved(r#"{"name":"KICK","pan":0}"#), None);
        assert_eq!(saved(r#"{"name":"SNARE"}"#), Some(Value::Number(0.3)));
        assert_eq!(saved(r#"{"name":"SNARE","pan":0}"#), Some(Value::Number(0.0)));
    }

    #[test]
    fn synth_tracks_do_not_auto_assign() {
        let (track, _) = load(r#"{"useSoftSynth":true,"useAutoAssignSound":true}"#);
        assert!(!track.auto_assign);
    }

    #[test]
    fn keeps_unknown_keys_and_reports_wrong_types() {
        let (track, issues) = load(r#"{"name":"X","custom":[1],"mono":"yes","loopAtStep":null}"#);
        assert_eq!(track.extra.get("custom"), Some(&json::parse("[1]").unwrap()));
        assert!(!track.mono);
        assert_eq!(track.loop_steps, None);
        assert_eq!(issues, [Issue::new("t.mono", "wrong type (\"yes\"), default kept")]);
        assert_eq!(track.to_json().to_json(), r#"{"name":"X","custom":[1]}"#);
    }

    #[test]
    fn folds_steps_with_the_track_grid() {
        let (track, _) = load(r#"{"stepsPerBeat":3,"notes":[{"beatStep":7}]}"#);
        assert_eq!((track.notes[0].beat, track.notes[0].step), (2, 1));
    }

    #[test]
    fn reads_the_web_key_names() {
        let (track, issues) =
            load(r#"{"name":"KICK","velocity":0.5,"delayDepth":0.3,"prob_pitch":10,"sat":false,"synthSoundKey":"B1"}"#);
        assert!(issues.is_empty());
        assert_eq!((track.volume, track.delay_mix, track.auto_pitch_chance), (0.5, 0.3, Chance::new(0.1)));
        assert!(!track.saturation_on);
        assert_eq!(
            track.to_json().to_json(),
            r#"{"name":"KICK","volume":0.5,"autoPitchChance":10,"delayMix":0.3,"saturationOn":false,"synthPreset":"B1"}"#
        );
        assert!(Track::is_setting("prob_pitch") && Track::is_setting("autoPitchChance"));
        assert!(Track::is_setting("auto_variation") && !Track::is_setting("scaleName"));
        assert_eq!(Track::value_range("delayDepth"), Some((0.0, 1.0)));
    }

    #[test]
    fn a_setting_given_twice_is_reported() {
        let (track, issues) = load(r#"{"name":"KICK","volume":0.5,"velocity":0.8}"#);
        assert_eq!(track.volume, 0.8);
        assert_eq!(issues, [Issue::new("t.velocity", "same setting as an earlier key (volume), this value used")]);
    }

    #[test]
    fn rounds_mix_parameters() {
        let (track, _) = load(r#"{"name":"KICK","velocity":0.876,"filterFreq":1234.567,"filterQ":0.707}"#);
        assert_eq!(track.to_json().to_json(), r#"{"name":"KICK","volume":0.88,"filterCutoff":1234.57}"#);
    }

    /// A track of `beat_count` beats on a grid of `spb`, a note on each of `steps`.
    fn with_notes(beat_count: i32, spb: i32, steps: impl IntoIterator<Item = i32>) -> Track {
        let mut track = Track::new("KICK", beat_count, spb);
        track.notes = steps.into_iter().map(|s| Note { beat: s / spb, step: s % spb, ..Note::default() }).collect();
        track
    }

    #[test]
    fn a_loop_may_last_a_fractional_number_of_ticks() {
        // Every 4 steps at 5 a beat repeats (one `stepPercent` for all, so
        // swing does not tell them apart). 4 steps are 76.8 ticks: the
        // engine rounds each repeat from its own step, so the loop is exact.
        let mut track = with_notes(8, 5, (0..40).step_by(4));
        track.notes.iter_mut().for_each(|n| n.step_percent = Some(0.0));
        assert!(track.compact_loop());
        assert_eq!(track.loop_steps, Some(4));
        assert_eq!(track.notes.len(), 1);
    }

    #[test]
    fn a_loop_that_removes_no_note_is_not_set() {
        // Notes gathered at the end: a loop just past them would repeat
        // nothing, only move the loop point.
        let mut track = with_notes(4, 4, [12, 13]);
        let before = track.clone();
        assert!(!track.compact_loop());
        assert_eq!(track, before);
    }
}
