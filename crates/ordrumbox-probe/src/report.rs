//! Measurements as JSON, as text, and the differences between two reports.

use ordrumbox_core::json::{Object, Value};

use crate::kit::{DbRange, KitSummary};
use crate::measure::{BandLevel, Measures, SpectralPeak, TimePoint};
use crate::mix::{BandHits, Hit, MixMeasures};
use crate::render::Repeat;

/// Points kept of the envelope in a report.
const ENVELOPE_REPORT_POINTS: usize = 200;
/// A change under this share of the value, or of 1, is not reported.
const COMPARE_TOLERANCE: f64 = 0.005;
/// Holds the curves, which a comparison leaves out.
const CURVES_KEY: &str = "curves";

/// A number to 3 decimals; null when it is not finite (the dB of silence).
fn number(value: f64) -> Value {
    if value.is_finite() { Value::Number((value * 1000.0).round() / 1000.0) } else { Value::Null }
}

/// A count as a report number.
fn count(value: usize) -> Value {
    // A count of frames or hits is far under 2^53: exact in an f64.
    number(value as f64)
}

/// [`number`] of `value`; null when there is none.
fn optional(value: Option<f64>) -> Value {
    value.map_or(Value::Null, number)
}

/// A curve as rows of (ms, value).
fn curve(points: &[TimePoint]) -> Value {
    let row = |p: &TimePoint| Value::from(vec![number(p.ms), number(p.value)]);
    Value::from(points.iter().map(row).collect::<Vec<Value>>())
}

/// Each band's share of the energy and level, by band name.
fn bands_to_json(bands: &[BandLevel]) -> Value {
    let mut by_name = Object::new();
    for band in bands {
        let mut level = Object::new();
        level.insert("share", number(band.share));
        level.insert("db", number(band.db));
        by_name.insert(band.name, Value::from(level));
    }
    Value::from(by_name)
}

/// The keys a sound and a mix both have, which [`compare`] matches by name:
/// the name, the length and the levels, the spectrum's centre and bands.
fn shared_keys(name: &str, measures: &Measures) -> Object {
    let mut keys = Object::new();
    keys.insert("name", Value::from(name));
    keys.insert("sampleRate", Value::from(measures.sample_rate));
    keys.insert("durationMs", number(measures.duration_ms));
    keys.insert("peak", number(measures.peak));
    keys.insert("rmsDb", number(measures.rms_db));
    keys.insert("dc", number(measures.dc));
    keys.insert("clippedFrames", count(measures.clipped_frames));
    keys.insert("balanceDb", number(measures.balance_db));
    keys.insert("centroidHz", optional(measures.centroid_hz));
    keys.insert("rolloffHz", optional(measures.rolloff_hz));
    keys.insert("bands", bands_to_json(&measures.bands));
    keys
}

fn bands_to_text(bands: &[BandLevel]) -> String {
    let band = |b: &BandLevel| format!("{} {:.0}% {:.0} dB", b.name, b.share * 100.0, b.db);
    bands.iter().map(band).collect::<Vec<String>>().join(", ")
}

/// One sound of a report.
pub fn sound_to_json(name: &str, measures: &Measures, repeat: Option<Repeat>) -> Value {
    let mut keys = shared_keys(name, measures);
    keys.insert("crestDb", number(measures.crest_db));
    keys.insert("attackMs", optional(measures.attack_ms));
    keys.insert("envelopePeakMs", optional(measures.envelope_peak_ms));
    keys.insert("decay20dbMs", optional(measures.decay_20db_ms));
    keys.insert("endMs", optional(measures.end_ms));
    keys.insert("leadInMs", number(measures.lead_in_ms));
    keys.insert("endLevelDb", optional(measures.end_level_db));
    keys.insert("flatness", optional(measures.flatness));
    keys.insert("fundamentalHz", optional(measures.fundamental_hz));
    keys.insert("note", measures.note.as_deref().map_or(Value::Null, Value::from));
    keys.insert("pitchConfidence", number(measures.pitch_confidence));
    keys.insert("harmonicsDb", Value::from(measures.harmonics_db.iter().map(|&db| number(db)).collect::<Vec<Value>>()));
    keys.insert("subOctaveDb", optional(measures.sub_octave_db));
    keys.insert("pitchRangeCents", optional(measures.pitch_range_cents));
    keys.insert("brightnessRangeOctaves", optional(measures.brightness_range_octaves));
    if let Some(repeat) = repeat {
        let difference = match repeat {
            Repeat::Identical | Repeat::FirstSilent => None,
            Repeat::Differs(db) => Some(db),
        };
        keys.insert("repeatDifferenceDb", optional(difference));
        keys.insert("repeatFirstSilent", Value::from(repeat == Repeat::FirstSilent));
    }
    let peak = |p: &SpectralPeak| Value::from(vec![number(p.hz), number(p.db)]);
    keys.insert("peaks", Value::from(measures.peaks.iter().map(peak).collect::<Vec<Value>>()));
    let step = (measures.envelope_db.len() / ENVELOPE_REPORT_POINTS).max(1);
    let envelope: Vec<TimePoint> = measures.envelope_db.iter().step_by(step).copied().collect();
    let mut curves = Object::new();
    curves.insert("envelopeDb", curve(&envelope));
    curves.insert("pitchHz", curve(&measures.pitch_track));
    curves.insert("centroidHz", curve(&measures.centroid_track));
    keys.insert(CURVES_KEY, Value::from(curves));
    Value::from(keys)
}

/// A report: what was rendered and its sounds.
pub fn report_to_json(settings: Object, sounds: Vec<Value>) -> Value {
    let mut keys = Object::new();
    keys.insert("settings", Value::from(settings));
    keys.insert("sounds", Value::from(sounds));
    Value::from(keys)
}

fn text_or_none(value: Option<f64>, unit: &str, decimals: usize) -> String {
    value.map_or_else(|| "none".to_owned(), |v| format!("{v:.decimals$}{unit}"))
}

/// A few lines about one sound, for the terminal.
pub fn sound_to_text(name: &str, measures: &Measures, repeat: Option<Repeat>) -> String {
    let mut text = format!("{name}\n");
    text += &format!(
        "  level     peak {:.3}  rms {:.1} dB  crest {:.1} dB  dc {:.3}  clipped {}  balance {:.1} dB\n",
        measures.peak, measures.rms_db, measures.crest_db, measures.dc, measures.clipped_frames, measures.balance_db
    );
    text += &format!(
        "  envelope  length {:.0} ms  attack {}  peak at {}  decay -20 dB {}  end -60 dB {}\n",
        measures.duration_ms,
        text_or_none(measures.attack_ms, " ms", 1),
        text_or_none(measures.envelope_peak_ms, " ms", 0),
        text_or_none(measures.decay_20db_ms, " ms", 0),
        text_or_none(measures.end_ms, " ms", 0),
    );
    text += &format!(
        "  spectrum  centroid {}  rolloff {}  flatness {}  brightness moves {}\n",
        text_or_none(measures.centroid_hz, " Hz", 0),
        text_or_none(measures.rolloff_hz, " Hz", 0),
        text_or_none(measures.flatness, "", 3),
        text_or_none(measures.brightness_range_octaves, " oct", 2),
    );
    text += &format!("  bands     {}\n", bands_to_text(&measures.bands));
    let peaks: Vec<String> = measures.peaks.iter().take(5).map(|p| format!("{:.0} Hz {:.0} dB", p.hz, p.db)).collect();
    text += &format!("  peaks     {}\n", peaks.join(", "));
    let harmonics: Vec<String> = measures.harmonics_db.iter().map(|db| format!("{db:.0}")).collect();
    text += &format!(
        "  pitch     {} ({}, confidence {:.2})  moves {}  sub-octave {}  harmonics dB [{}]\n",
        text_or_none(measures.fundamental_hz, " Hz", 1),
        measures.note.as_deref().unwrap_or("no note"),
        measures.pitch_confidence,
        text_or_none(measures.pitch_range_cents, " ct", 0),
        text_or_none(measures.sub_octave_db, " dB", 0),
        harmonics.join(" "),
    );
    if let Some(repeat) = repeat {
        let text_of = match repeat {
            Repeat::Identical => "identical".to_owned(),
            Repeat::Differs(db) => format!("{db:.1} dB of difference"),
            Repeat::FirstSilent => "sounds, the first note was silent".to_owned(),
        };
        text += &format!("  repeat    a later note: {text_of}\n");
    }
    text
}

/// One mix of a report: what holds over a whole mix, no attack or pitch.
pub fn mix_to_json(name: &str, measures: &Measures, mix: &MixMeasures) -> Value {
    let mut keys = shared_keys(name, measures);
    keys.insert("integratedLufs", optional(mix.integrated_lufs));
    keys.insert("maxMomentaryLufs", optional(mix.max_momentary_lufs));
    keys.insert("maxShortTermLufs", optional(mix.max_short_term_lufs));
    keys.insert("loudnessRangeLu", optional(mix.loudness_range_lu));
    keys.insert("truePeak", number(mix.true_peak));
    keys.insert("peakToLoudnessDb", optional(mix.peak_to_loudness_db));
    keys.insert("hitCount", count(mix.hits.len()));
    let mut by_band = Object::new();
    for band in &mix.band_hits {
        let mut hits = Object::new();
        hits.insert("count", count(band.count));
        hits.insert("levelSpreadDb", number(band.level_spread_db));
        by_band.insert(band.band.name, Value::from(hits));
    }
    keys.insert("hitsByBand", Value::from(by_band));
    if let Some(grid) = mix.grid {
        let mut fit = Object::new();
        fit.insert("offsetMs", number(grid.offset_ms));
        fit.insert("maxDeviationMs", number(grid.max_deviation_ms));
        fit.insert("offGridCount", count(grid.off_grid_count));
        keys.insert("grid", Value::from(fit));
    }
    let hit = |h: &Hit| Value::from(vec![number(h.time_ms), number(h.peak), Value::from(h.band.name)]);
    let mut curves = Object::new();
    curves.insert("hits", Value::from(mix.hits.iter().map(hit).collect::<Vec<Value>>()));
    keys.insert(CURVES_KEY, Value::from(curves));
    Value::from(keys)
}

/// A few lines about one mix, for the terminal.
pub fn mix_to_text(name: &str, measures: &Measures, mix: &MixMeasures) -> String {
    let mut text = format!("{name}\n");
    text += &format!(
        "  loudness  {} integrated  {} momentary max  {} short-term max  range {}\n",
        text_or_none(mix.integrated_lufs, " LUFS", 1),
        text_or_none(mix.max_momentary_lufs, " LUFS", 1),
        text_or_none(mix.max_short_term_lufs, " LUFS", 1),
        text_or_none(mix.loudness_range_lu, " LU", 1),
    );
    text += &format!(
        "  peaks     true peak {:.3} ({:.1} dBTP)  sample peak {:.3}  clipped {}  peak to loudness {}\n",
        mix.true_peak,
        crate::measure::amplitude_db(mix.true_peak),
        measures.peak,
        measures.clipped_frames,
        text_or_none(mix.peak_to_loudness_db, " dB", 1),
    );
    text += &format!(
        "  stereo    balance {:.1} dB  dc {:.3}  length {:.0} ms\n",
        measures.balance_db, measures.dc, measures.duration_ms
    );
    text += &format!(
        "  spectrum  centroid {}  rolloff {}\n",
        text_or_none(measures.centroid_hz, " Hz", 0),
        text_or_none(measures.rolloff_hz, " Hz", 0)
    );
    text += &format!("  bands     {}\n", bands_to_text(&measures.bands));
    let by_band = |b: &BandHits| format!("{} {} (spread {:.1} dB)", b.band.name, b.count, b.level_spread_db);
    let list: Vec<String> = mix.band_hits.iter().map(by_band).collect();
    text += &format!("  hits      {}: {}\n", mix.hits.len(), list.join(", "));
    if let Some(grid) = mix.grid {
        text += &format!(
            "  grid      offset {:.1} ms  largest deviation {:.1} ms  {} hits over 10 ms off\n",
            grid.offset_ms, grid.max_deviation_ms, grid.off_grid_count
        );
    }
    text
}

/// A kit's summary, for a report.
pub fn kit_to_json(summary: &KitSummary) -> Value {
    let mut keys = Object::new();
    keys.insert("name", Value::from(summary.name.as_str()));
    keys.insert("sampleCount", number(summary.sample_count as f64));
    keys.insert("peakMinDb", optional(summary.peak_db.map(|r| r.min)));
    keys.insert("peakMaxDb", optional(summary.peak_db.map(|r| r.max)));
    keys.insert("rmsMinDb", optional(summary.rms_db.map(|r| r.min)));
    keys.insert("rmsMaxDb", optional(summary.rms_db.map(|r| r.max)));
    let rates: Vec<Value> = summary.sample_rates.iter().map(|&rate| Value::from(rate)).collect();
    keys.insert("sampleRates", Value::from(rates));
    let mut flagged = Object::new();
    for (sample, flags) in &summary.flagged {
        let list: Vec<Value> = flags.iter().map(|flag| Value::from(flag.as_str())).collect();
        flagged.insert(sample.as_str(), Value::from(list));
    }
    keys.insert("flagged", Value::from(flagged));
    Value::from(keys)
}

/// A span of levels for the terminal, `none` for a silent kit.
fn db_range_to_text(range: Option<DbRange>) -> String {
    range.map_or_else(|| "none".to_owned(), |r| format!("{:.1} to {:.1} dB", r.min, r.max))
}

/// A kit's summary and what is worth a look in it, for the terminal.
pub fn kit_to_text(summary: &KitSummary) -> String {
    let rates: Vec<String> = summary.sample_rates.iter().map(u32::to_string).collect();
    let mut text = format!(
        "{}: {} samples  peak {}  rms {}  {} Hz\n",
        summary.name,
        summary.sample_count,
        db_range_to_text(summary.peak_db),
        db_range_to_text(summary.rms_db),
        rates.join(", ")
    );
    for (sample, flags) in &summary.flagged {
        text += &format!("  {sample}: {}\n", flags.join(", "));
    }
    text
}

/// The scalars of a sound under their keys, arrays by index, curves left out.
fn flatten(prefix: &str, value: &Value, out: &mut Vec<(String, Value)>) {
    match value {
        Value::Object(object) => {
            for (key, item) in object.iter().filter(|(key, _)| *key != CURVES_KEY) {
                let path = if prefix.is_empty() { key.to_owned() } else { format!("{prefix}.{key}") };
                flatten(&path, item, out);
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                flatten(&format!("{prefix}[{i}]"), item, out);
            }
        }
        scalar => out.push((prefix.to_owned(), scalar.clone())),
    }
}

/// Whether two values of a report differ by more than [`COMPARE_TOLERANCE`]
/// (numbers), or at all (anything else).
fn differs(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() > COMPARE_TOLERANCE * a.abs().max(1.0),
        _ => a != b,
    }
}

fn scalar_text(value: Option<&Value>) -> String {
    value.map_or_else(|| "absent".to_owned(), Value::to_json)
}

fn sounds(report: &Value) -> Result<&[Value], String> {
    report.get("sounds").and_then(Value::as_array).ok_or_else(|| "a report holds a \"sounds\" array".to_owned())
}

/// What changed from report `before` to report `after`, sound by sound.
pub fn compare(before: &Value, after: &Value) -> Result<String, String> {
    let (old_sounds, new_sounds) = (sounds(before)?, sounds(after)?);
    let name_of = |sound: &Value| sound.get("name").and_then(Value::as_str).map(str::to_owned);
    let mut text = String::new();
    let mut changed_count = 0;
    for old in old_sounds {
        let Some(name) = name_of(old) else { return Err("a sound of a report has no name".to_owned()) };
        let Some(new) = new_sounds.iter().find(|s| name_of(s).as_deref() == Some(&name)) else {
            text += &format!("{name}: only in the first report\n");
            continue;
        };
        let (mut old_flat, mut new_flat) = (Vec::new(), Vec::new());
        flatten("", old, &mut old_flat);
        flatten("", new, &mut new_flat);
        let find = |flat: &'_ [(String, Value)], key: &str| flat.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        let mut keys: Vec<&str> = old_flat.iter().map(|(k, _)| k.as_str()).collect();
        keys.extend(new_flat.iter().map(|(k, _)| k.as_str()).filter(|k| !old_flat.iter().any(|(old, _)| old == k)));
        let mut lines = String::new();
        for key in keys {
            let (a, b) = (find(&old_flat, key), find(&new_flat, key));
            let changed = match (&a, &b) {
                (Some(a), Some(b)) => differs(a, b),
                _ => true,
            };
            if changed {
                lines += &format!("  {key}: {} -> {}\n", scalar_text(a.as_ref()), scalar_text(b.as_ref()));
            }
        }
        if !lines.is_empty() {
            changed_count += 1;
            text += &format!("{name}\n{lines}");
        }
    }
    for new in new_sounds {
        if let Some(name) = name_of(new)
            && !old_sounds.iter().any(|s| name_of(s).as_deref() == Some(&name))
        {
            text += &format!("{name}: only in the second report\n");
        }
    }
    text += &format!("{changed_count} of {} sounds changed\n", old_sounds.len());
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::json;

    #[test]
    fn compare_reports_real_changes_only() {
        let before = json::parse(
            r#"{"sounds":[{"name":"A","peak":0.5,"dc":0.0,"harmonicsDb":[0,-6],"curves":{"x":[1]}},{"name":"B","peak":1},{"name":"C","peak":1}]}"#,
        )
        .unwrap();
        let after = json::parse(
            r#"{"sounds":[{"name":"A","peak":0.502,"dc":0.6,"harmonicsDb":[0,-12],"curves":{"x":[2]}},{"name":"B","peak":1},{"name":"D","peak":1}]}"#,
        )
        .unwrap();
        let text = compare(&before, &after).unwrap();
        assert!(text.contains("dc: 0 -> 0.6"), "{text}");
        assert!(text.contains("harmonicsDb[1]: -6 -> -12"), "{text}");
        assert!(!text.contains("peak") && !text.contains("curves"), "{text}");
        assert!(
            text.contains("C: only in the first report") && text.contains("D: only in the second report"),
            "{text}"
        );
        assert!(text.contains("1 of 3 sounds changed"), "{text}");
        assert!(compare(&Value::Null, &after).is_err());
    }
}
