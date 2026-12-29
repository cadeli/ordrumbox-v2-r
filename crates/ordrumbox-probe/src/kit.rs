//! What is worth a look in a kit: samples that are not what `AGENTS.md` asks
//! of a kit sample (mono, 44.1 kHz, peak at −3 dB), that clip, carry DC, are
//! still loud at their end, start late, stray from the kit's level, from the
//! note in their name or from the root note `kits.json` gives them.

use crate::balance::is_melodic;
use crate::measure::{Measures, amplitude_db, median};
use ordrumbox_core::midi_keys::{C3_KEY, parse_key_name};
use ordrumbox_engine::KitSample;
use ordrumbox_engine::analysis::hz_to_midi_float;
use ordrumbox_engine::kit::KIT_PEAK_DB;
use ordrumbox_engine::offline::EXPORT_RATE;

/// Mean of the samples, over the peak's scale: more than this offset is DC.
pub const DC_LIMIT: f64 = 0.02;
/// Last 5 ms over the peak: louder than this, the sample is cut or fades very
/// fast, which can click.
pub const END_LEVEL_LIMIT_DB: f64 = -40.0;
/// Silence before the sound reaches 1% of its peak: longer than this, it
/// plays late.
pub const LEAD_IN_LIMIT_MS: f64 = 5.0;
/// A peak this far from the one asked for is off: `fix` leaves it within
/// 0.05 dB, and 16-bit rounding moves it a little more.
const PEAK_OFF_DB: f64 = 0.1;
/// The rate of a kit sample, the rate the program renders at.
const KIT_SAMPLE_RATE: u32 = EXPORT_RATE;
const LEVEL_OUTLIER_DB: f64 = 6.0;
const DETUNE_LIMIT_CENTS: f64 = 25.0;
/// A pitch is steady when most of its contour stays this close to its median.
const STEADY_PITCH_CENTS: f64 = 50.0;
/// A harmonic this far over the fundamental: the fundamental is only what the
/// partials of an inharmonic sound (a cowbell) divide by, no note it sounds.
const INHARMONIC_DB: f64 = 40.0;

/// The note a sample's name declares: `piano-c4` is C4.
pub fn declared_note(name: &str) -> Option<i32> {
    let (_, last) = name.rsplit_once('-')?;
    parse_key_name(last).ok()
}

/// Cents from the pitch class of `midi` to `hz`, -600 to 600: the detector can
/// land on another octave of the same note, which is no detuning.
fn cents_from(midi: i32, hz: f64) -> f64 {
    let semitones = hz_to_midi_float(hz) - f64::from(midi);
    (semitones - (semitones / 12.0).round() * 12.0) * 100.0
}

/// What is worth a look in one sample, `kit_peak_db` the median peak of its
/// kit, `peak_db` the peak it should have (`None`: any).
pub fn sample_flags(name: &str, m: &Measures, kit_peak_db: f64, peak_db: Option<f64>) -> Vec<String> {
    let mut flags = Vec::new();
    if m.is_stereo {
        flags.push("stereo, played as mono".to_owned());
    }
    if m.sample_rate != KIT_SAMPLE_RATE {
        flags.push(format!("{} Hz, not {KIT_SAMPLE_RATE}", m.sample_rate));
    }
    if m.peak == 0.0 {
        flags.push("silent".to_owned());
        return flags;
    }
    let level_db = amplitude_db(m.peak);
    if let Some(target_db) = peak_db.filter(|target_db| (level_db - target_db).abs() > PEAK_OFF_DB) {
        flags.push(format!("peak {level_db:.1} dB, not {target_db:.1}"));
    }
    if m.clipped_frames > 0 {
        flags.push(format!("{} frames at full scale", m.clipped_frames));
    }
    if m.dc.abs() > DC_LIMIT {
        flags.push(format!("DC {:.3}", m.dc));
    }
    if let Some(level) = m.end_level_db.filter(|level| *level > END_LEVEL_LIMIT_DB) {
        flags.push(format!("still loud at its end ({level:.0} dB)"));
    }
    if m.lead_in_ms > LEAD_IN_LIMIT_MS {
        flags.push(format!("starts {:.0} ms late", m.lead_in_ms));
    }
    let from_kit = level_db - kit_peak_db;
    if from_kit.abs() > LEVEL_OUTLIER_DB {
        flags.push(format!("peak {from_kit:+.1} dB from the kit"));
    }
    let is_inharmonic = m.harmonics_db.iter().any(|&db| db > INHARMONIC_DB);
    if let Some(midi) = declared_note(name).filter(|_| !is_inharmonic) {
        match m.fundamental_hz {
            None => flags.push("named after a note, no pitch found".to_owned()),
            Some(hz) => {
                let cents = cents_from(midi, hz);
                if cents.abs() > DETUNE_LIMIT_CENTS {
                    flags.push(format!("{cents:+.0} ct from its name"));
                }
            }
        }
    }
    flags
}

/// The (fractional) MIDI note `m` holds: the median of its pitch contour, which
/// an attack does not move; `None` when most of the contour is elsewhere.
fn steady_key(m: &Measures) -> Option<f64> {
    let keys: Vec<f64> = m.pitch_track.iter().map(|point| hz_to_midi_float(point.value)).collect();
    let key = median(&keys)?;
    let near_count = keys.iter().filter(|k| (*k - key).abs() * 100.0 <= STEADY_PITCH_CENTS).count();
    (near_count * 2 > keys.len()).then_some(key)
}

/// What is wrong with the root note of `sample`, whose sound is `m`: the octave
/// counts, as its MIDI goes out at that note. Only a melodic instrument is
/// checked: a drum falls in pitch as it is struck, and goes out at its drum key.
#[must_use]
pub fn root_flag(sample: &KitSample, m: &Measures) -> Option<String> {
    if m.peak == 0.0 || !sample.key.as_deref().is_some_and(is_melodic) {
        return None;
    }
    let Some(key) = steady_key(m) else { return Some("melodic, no steady pitch found".to_owned()) };
    let key = key + sample.transpose;
    // Without a root note, the app takes C3.
    let root = sample.root_midi.unwrap_or(C3_KEY);
    let mut cents = (key - root) * 100.0;
    // Over a weaker fundamental, the octave can be the note heard: either is right.
    if let [first, second, ..] = m.harmonics_db[..]
        && second > first
        && (cents + 1200.0).abs() < cents.abs()
    {
        cents += 1200.0;
    }
    (cents.abs() > DETUNE_LIMIT_CENTS).then(|| format!("{cents:+.0} ct from its root note ({root})"))
}

/// One sample of a kit, measured.
#[derive(Debug, Clone)]
pub struct MeasuredSample<'a> {
    pub name: String,
    pub measures: Measures,
    /// What `kits.json` says of it; `None` when it was not read.
    pub described: Option<&'a KitSample>,
}

/// The lowest and highest of a set of levels, dB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DbRange {
    pub min: f64,
    pub max: f64,
}

impl DbRange {
    /// The span of `values`; `None` when there is none (a silent kit).
    #[must_use]
    pub fn of(values: &[f64]) -> Option<Self> {
        let min = values.iter().copied().min_by(f64::total_cmp)?;
        let max = values.iter().copied().max_by(f64::total_cmp)?;
        Some(Self { min, max })
    }
}

/// One kit's summary.
#[derive(Debug, Clone, PartialEq)]
pub struct KitSummary {
    pub name: String,
    pub sample_count: usize,
    /// The span of the samples' peaks; `None` when all are silent.
    pub peak_db: Option<DbRange>,
    /// The span of the samples' RMS levels; `None` when all are silent.
    pub rms_db: Option<DbRange>,
    pub sample_rates: Vec<u32>,
    /// Sample name and what is worth a look in it.
    pub flagged: Vec<(String, Vec<String>)>,
}

/// Summarize a kit from its measured samples.
pub fn summarize(name: &str, samples: &[MeasuredSample<'_>]) -> KitSummary {
    let measures = || samples.iter().map(|sample| &sample.measures);
    let peaks: Vec<f64> = measures().filter(|m| m.peak > 0.0).map(|m| amplitude_db(m.peak)).collect();
    let rms: Vec<f64> = measures().map(|m| m.rms_db).filter(|db| db.is_finite()).collect();
    let kit_peak_db = median(&peaks).unwrap_or(0.0);
    let mut sample_rates: Vec<u32> = measures().map(|m| m.sample_rate).collect();
    sample_rates.sort_unstable();
    sample_rates.dedup();
    let flagged = samples
        .iter()
        .map(|sample| {
            let mut flags = sample_flags(&sample.name, &sample.measures, kit_peak_db, Some(KIT_PEAK_DB));
            flags.extend(sample.described.and_then(|described| root_flag(described, &sample.measures)));
            (sample.name.clone(), flags)
        })
        .filter(|(_, flags)| !flags.is_empty())
        .collect();
    KitSummary {
        name: name.to_owned(),
        sample_count: samples.len(),
        peak_db: DbRange::of(&peaks),
        rms_db: DbRange::of(&rms),
        sample_rates,
        flagged,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::TimePoint;
    use ordrumbox_core::num::db_to_gain;

    /// A sample with nothing to say, its peak at the kit's.
    fn clean() -> Measures {
        let peak = db_to_gain(KIT_PEAK_DB);
        Measures { peak, rms_db: -20.0, sample_rate: 44_100, end_level_db: Some(-70.0), ..Measures::default() }
    }

    #[test]
    fn notes_are_read_from_names() {
        assert_eq!(declared_note("acid-synth-c4"), Some(60));
        assert_eq!(declared_note("kick"), None);
        assert_eq!(declared_note("kick-deep"), None);
    }

    #[test]
    fn a_clean_sample_has_no_flag() {
        assert!(sample_flags("kick", &clean(), KIT_PEAK_DB, Some(KIT_PEAK_DB)).is_empty());
    }

    #[test]
    fn each_problem_is_flagged() {
        let flags = |m: Measures| sample_flags("kick", &m, KIT_PEAK_DB, None);
        assert_eq!(flags(Measures { dc: -0.1, ..clean() }), ["DC -0.100"]);
        assert_eq!(flags(Measures { clipped_frames: 3, ..clean() }), ["3 frames at full scale"]);
        assert_eq!(flags(Measures { end_level_db: Some(-12.0), ..clean() }), ["still loud at its end (-12 dB)"]);
        assert_eq!(flags(Measures { lead_in_ms: 20.0, ..clean() }), ["starts 20 ms late"]);
        assert_eq!(flags(Measures { peak: 0.1, ..clean() }), ["peak -17.0 dB from the kit"]);
        assert_eq!(flags(Measures { peak: 0.0, ..clean() }), ["silent"]);
    }

    #[test]
    fn what_a_kit_sample_must_be_is_flagged() {
        let flags = |m: Measures| sample_flags("kick", &m, KIT_PEAK_DB, Some(KIT_PEAK_DB));
        assert_eq!(flags(Measures { is_stereo: true, ..clean() }), ["stereo, played as mono"]);
        assert_eq!(flags(Measures { sample_rate: 48_000, ..clean() }), ["48000 Hz, not 44100"]);
        assert_eq!(flags(Measures { peak: db_to_gain(-4.0), ..clean() }), ["peak -4.0 dB, not -3.0"]);
        assert!(flags(Measures { peak: db_to_gain(-3.05), ..clean() }).is_empty(), "within what fix leaves");
        // No peak asked for (`fix --peak keep`): none flagged.
        assert!(sample_flags("kick", &Measures { peak: 0.5, ..clean() }, -6.0, None).is_empty());
    }

    #[test]
    fn only_a_named_note_is_checked_and_octaves_do_not_count() {
        let at = |hz: f64| Measures { fundamental_hz: Some(hz), ..clean() };
        let flags = |name: &str, m: &Measures| sample_flags(name, m, KIT_PEAK_DB, None);
        assert!(flags("piano-c4", &at(261.6)).is_empty());
        assert!(flags("piano-c4", &at(130.8)).is_empty());
        assert_eq!(flags("piano-c4", &at(277.2)), ["+100 ct from its name"]);
        assert_eq!(flags("piano-c4", &clean()), ["named after a note, no pitch found"]);
        assert!(flags("kick", &at(277.2)).is_empty());
        let cowbell = Measures { harmonics_db: vec![0.0, 79.0], ..at(267.8) };
        assert!(flags("cow-c5", &cowbell).is_empty(), "no one pitch to check");
    }

    /// A sound whose pitch contour is `hz`, its octave `octave_db` over its fundamental.
    fn sounding(hz: &[f64], octave_db: f64) -> Measures {
        let pitch_track = hz.iter().map(|&value| TimePoint { ms: 0.0, value }).collect();
        Measures { pitch_track, harmonics_db: vec![0.0, octave_db], ..clean() }
    }

    #[test]
    fn a_melodic_sample_is_checked_against_its_root_note_octave_included() {
        let sample = |key: &str, root_midi| KitSample { key: Some(key.to_owned()), root_midi, ..KitSample::default() };
        let flag = |root: f64, m: &Measures| root_flag(&sample("BASS", Some(root)), m);
        let c3 = sounding(&[140.0, 130.8, 130.8, 130.8], -6.0);
        assert_eq!(flag(48.0, &c3), None, "the attack does not count");
        assert_eq!(flag(36.0, &c3).as_deref(), Some("+1200 ct from its root note (36)"));
        assert_eq!(flag(49.0, &c3).as_deref(), Some("-100 ct from its root note (49)"));
        assert_eq!(flag(60.0, &c3).as_deref(), Some("-1200 ct from its root note (60)"));
        let strong_octave = sounding(&[130.8; 4], 6.0);
        assert_eq!((flag(48.0, &strong_octave), flag(60.0, &strong_octave)), (None, None));
        assert!(flag(36.0, &strong_octave).is_some());
        let falling = sounding(&[260.0, 200.0, 150.0, 100.0], -6.0);
        assert_eq!(flag(48.0, &falling).as_deref(), Some("melodic, no steady pitch found"));
        assert_eq!(root_flag(&sample("BASS", None), &c3), None, "C3 without a root note");
        let tuned = KitSample { transpose: -12.0, ..sample("BASS", Some(36.0)) };
        assert_eq!(root_flag(&tuned, &c3), None, "the kit's transposition counts");
        assert_eq!(root_flag(&sample("KICK", Some(36.0)), &c3), None, "a drum is not checked");
    }

    /// A sample no `kits.json` describes.
    fn undescribed(name: &str, measures: Measures) -> MeasuredSample<'static> {
        MeasuredSample { name: name.to_owned(), measures, described: None }
    }

    #[test]
    fn the_summary_spans_the_kit() {
        let samples = [
            undescribed("a", clean()),
            undescribed("b", clean()),
            undescribed("c", Measures { peak: 0.1, rms_db: -40.0, sample_rate: 48_000, ..clean() }),
        ];
        let summary = summarize("kit", &samples);
        assert_eq!(summary.sample_count, 3);
        let peak = summary.peak_db.expect("the kit has a peak");
        assert!((peak.max - peak.min - 17.0).abs() < 0.01);
        assert_eq!(summary.rms_db, Some(DbRange { min: -40.0, max: -20.0 }));
        assert_eq!(summary.sample_rates, [44_100, 48_000]);
        assert_eq!(summary.flagged.len(), 1);
        assert_eq!(summary.flagged[0].0, "c");
    }

    #[test]
    fn a_silent_kit_has_no_level_span() {
        let silent = Measures { peak: 0.0, rms_db: f64::NEG_INFINITY, ..clean() };
        let summary = summarize("kit", &[undescribed("a", silent)]);
        assert_eq!((summary.peak_db, summary.rms_db), (None, None));
    }
}
