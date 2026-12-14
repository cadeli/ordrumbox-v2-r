//! Repairs what `kit` flags in a sample: a late start trimmed, a loud end
//! faded out, DC removed, the peak set to the kit's level. A high-pass filter
//! and a shorter length are applied only when asked. Each repair is listed.

use ordrumbox_core::num::db_to_gain;
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::kit::KIT_PEAK_DB;

use crate::kit::{DC_LIMIT, END_LEVEL_LIMIT_DB, LEAD_IN_LIMIT_MS};
use crate::measure::{END_WINDOW_MS, LEAD_IN_LEVEL, amplitude_db, peak, rms};

/// Long enough to sound like the sample's own decay, short enough for a short sample.
pub const DEFAULT_FADE_OUT_MS: f64 = 130.0;
/// What a trimmed sample keeps before its start, faded in.
const PRE_ROLL_MS: f64 = 1.0;
/// A peak this close to the target is left as it is.
const PEAK_TOLERANCE_DB: f64 = 0.05;
/// A fade-out takes at most this share of what is left of the sample.
const MAX_FADE_OUT_SHARE: f64 = 0.5;
/// The Q of a 2nd-order Butterworth filter: the flattest pass band.
const BUTTERWORTH_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// What `fix` does beyond the flagged problems, and how.
#[derive(Debug, Clone, PartialEq)]
pub struct FixSettings {
    /// Peak level to set, dB; `None` keeps the sample's level.
    pub peak_db: Option<f64>,
    /// Length of a fade-out, ms.
    pub fade_out_ms: f64,
    /// Cut-off of a high-pass filter (12 dB/octave), Hz.
    pub highpass_hz: Option<f64>,
    /// Longest the sample may last, ms; a longer one is cut and faded out.
    pub length_ms: Option<f64>,
}

impl Default for FixSettings {
    fn default() -> Self {
        Self { peak_db: Some(KIT_PEAK_DB), fade_out_ms: DEFAULT_FADE_OUT_MS, highpass_hz: None, length_ms: None }
    }
}

/// A repaired sample and what was done to it, empty when nothing was.
#[derive(Debug, Clone, PartialEq)]
pub struct Fixed {
    pub buffer: SampleBuffer,
    pub changes: Vec<String>,
}

/// The frames of `ms` milliseconds at `rate`, rounded.
fn frames_of(ms: f64, rate: f64) -> usize {
    (ms * rate / 1000.0).round() as usize
}

/// The milliseconds of `frames` frames at `rate`.
fn ms_of(frames: usize, rate: f64) -> f64 {
    frames as f64 * 1000.0 / rate
}

/// The channels' mean, as `measure` hears the sample.
fn mono(channels: &[Vec<f64>]) -> Vec<f64> {
    let Some((first, rest)) = channels.split_first() else { return Vec::new() };
    let mut sum = first.clone();
    for channel in rest {
        sum.iter_mut().zip(channel).for_each(|(total, x)| *total += x);
    }
    let count = channels.len() as f64;
    sum.iter_mut().for_each(|total| *total /= count);
    sum
}

/// A 2nd-order Butterworth high-pass filter, run over `samples`.
fn highpass(samples: &mut [f64], cutoff_hz: f64, rate: f64) {
    let w0 = std::f64::consts::TAU * cutoff_hz / rate;
    let alpha = w0.sin() / (2.0 * BUTTERWORTH_Q);
    let cos = w0.cos();
    let a0 = 1.0 + alpha;
    let (b0, b1, b2) = ((1.0 + cos) / 2.0 / a0, -(1.0 + cos) / a0, (1.0 + cos) / 2.0 / a0);
    let (a1, a2) = (-2.0 * cos / a0, (1.0 - alpha) / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for sample in samples {
        let x = *sample;
        let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        (x2, x1, y2, y1) = (x1, x, y1, y);
        *sample = y;
    }
}

/// Raised cosine from 0 to 1 over `length` frames, at `frame`.
fn rise(frame: usize, length: usize) -> f64 {
    0.5 - 0.5 * (std::f64::consts::PI * frame as f64 / length as f64).cos()
}

/// A start later than [`LEAD_IN_LIMIT_MS`] trimmed to [`PRE_ROLL_MS`] before
/// it, faded in, on `channels` and the fades' `shape`; what was done.
fn trim_start(channels: &mut [Vec<f64>], shape: &mut Vec<f64>, rate: f64) -> Option<String> {
    let samples = mono(channels);
    let mono_peak = peak(&samples);
    let onset = samples.iter().position(|s| s.abs() >= LEAD_IN_LEVEL * mono_peak).unwrap_or(0);
    let lead_in_ms = ms_of(onset, rate);
    let is_late = lead_in_ms > LEAD_IN_LIMIT_MS;
    if !is_late {
        return None;
    }
    let pre_roll = frames_of(PRE_ROLL_MS, rate).min(onset);
    let start = onset - pre_roll;
    for track in channels.iter_mut().chain(std::iter::once(shape)) {
        track.drain(..start);
        for (frame, sample) in track[..pre_roll].iter_mut().enumerate() {
            *sample *= rise(frame, pre_roll);
        }
    }
    Some(format!("started {lead_in_ms:.0} ms late: trimmed to {PRE_ROLL_MS:.0} ms before its start"))
}

/// An end still loud (or `cut`) faded out over `fade_out_ms` at most, on
/// `channels` and the fades' `shape`; what was done.
fn fade_end(
    channels: &mut [Vec<f64>],
    shape: &mut [f64],
    (fade_out_ms, rate): (f64, f64),
    cut: bool,
) -> Option<String> {
    let samples = mono(channels);
    let frames = samples.len();
    let window = frames_of(END_WINDOW_MS, rate).clamp(1, frames);
    let level = peak(&samples);
    // Silent (a cut in the silence before the sound): no end is loud.
    let end_level_db =
        if level > 0.0 { amplitude_db(rms(&samples[frames - window..]) / level) } else { f64::NEG_INFINITY };
    let is_fading = cut || end_level_db > END_LEVEL_LIMIT_DB;
    if !is_fading {
        return None;
    }
    let fade = frames_of(fade_out_ms, rate).min((frames as f64 * MAX_FADE_OUT_SHARE) as usize).max(1);
    for track in channels.iter_mut().map(Vec::as_mut_slice).chain(std::iter::once(shape)) {
        for (frame, sample) in track[frames - fade..].iter_mut().enumerate() {
            *sample *= rise(fade - frame, fade).powi(2);
        }
    }
    let fade_ms = ms_of(fade, rate);
    Some(if cut {
        format!("faded out over its last {fade_ms:.0} ms")
    } else {
        format!("still loud at its end ({end_level_db:.0} dB): faded out over {fade_ms:.0} ms")
    })
}

/// A DC offset over [`DC_LIMIT`] taken out of `channels` along the fades'
/// `shape`, so a faded start or end stays at zero; what was done.
fn remove_dc(channels: &mut [Vec<f64>], shape: &[f64]) -> Option<String> {
    let mean = |track: &[f64]| track.iter().sum::<f64>() / track.len() as f64;
    let dc = mean(&mono(channels));
    let shape_mean = mean(shape);
    let has_dc = dc.abs() > DC_LIMIT && shape_mean > 0.0;
    if !has_dc {
        return None;
    }
    for channel in channels.iter_mut() {
        let offset = mean(channel) / shape_mean;
        channel.iter_mut().zip(shape).for_each(|(s, gain)| *s -= offset * gain);
    }
    Some(format!("DC {dc:.3} removed"))
}

/// The peak of `channels` set to `target_db`, unless it is within
/// [`PEAK_TOLERANCE_DB`]; what was done. A silent sample (cut before its
/// sound) has no peak to set: it is left as it is, and that is said.
fn set_peak(channels: &mut [Vec<f64>], target_db: f64) -> Option<String> {
    let level = channels.iter().map(|channel| peak(channel)).fold(0.0, f64::max);
    if level == 0.0 {
        return Some("silent once cut: peak left as it is".to_owned());
    }
    let level_db = amplitude_db(level);
    let is_off = (level_db - target_db).abs() > PEAK_TOLERANCE_DB;
    if !is_off {
        return None;
    }
    let gain = db_to_gain(target_db) / level;
    channels.iter_mut().flatten().for_each(|s| *s *= gain);
    Some(format!("peak {level_db:.1} dB set to {target_db:.1} dB"))
}

/// Repair `buffer` as `settings` say.
pub fn fix(buffer: &SampleBuffer, settings: &FixSettings) -> Fixed {
    let rate = f64::from(buffer.sample_rate());
    let wide = |channel: &[f32]| channel.iter().map(|&s| f64::from(s)).collect::<Vec<f64>>();
    let mut channels = vec![wide(buffer.left())];
    if let Some(right) = &buffer.right() {
        let frames = buffer.left().len().min(right.len());
        channels[0].truncate(frames);
        channels.push(wide(&right[..frames]));
    }
    let mut changes = Vec::new();
    if channels[0].is_empty() || peak(&mono(&channels)) == 0.0 {
        return Fixed { buffer: buffer.clone(), changes };
    }

    if let Some(cutoff_hz) = settings.highpass_hz {
        for channel in &mut channels {
            highpass(channel, cutoff_hz, rate);
        }
        changes.push(format!("high-passed at {cutoff_hz:.0} Hz"));
    }

    // The gain of the fades applied, frame by frame: DC is taken out along it,
    // so that a faded start or end stays at zero.
    let mut shape = vec![1.0; channels[0].len()];
    changes.extend(trim_start(&mut channels, &mut shape, rate));

    let mut cut = false;
    if let Some(length_ms) = settings.length_ms {
        let length = frames_of(length_ms, rate).max(1);
        if shape.len() > length {
            channels.iter_mut().chain(std::iter::once(&mut shape)).for_each(|track| track.truncate(length));
            changes.push(format!("cut to {length_ms:.0} ms"));
            cut = true;
        }
    }

    changes.extend(fade_end(&mut channels, &mut shape, (settings.fade_out_ms, rate), cut));
    changes.extend(remove_dc(&mut channels, &shape));
    if let Some(target_db) = settings.peak_db {
        changes.extend(set_peak(&mut channels, target_db));
    }

    let narrow = |channel: &[f64]| channel.iter().map(|&s| s as f32).collect::<Vec<f32>>();
    let fixed = SampleBuffer::from_channels(
        narrow(&channels[0]),
        channels.get(1).map(Vec::as_slice).map(&narrow),
        buffer.sample_rate(),
    );
    if changes.is_empty() {
        return Fixed { buffer: buffer.clone(), changes };
    }
    Fixed { buffer: fixed, changes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::measure;

    const RATE: u32 = 44_100;

    /// A decaying 200 Hz tone of `ms`, at `level`, after `silence_ms` of silence.
    fn hit(silence_ms: f64, ms: f64, level: f64, decay_per_s: f64) -> Vec<f32> {
        let rate = f64::from(RATE);
        let silence = frames_of(silence_ms, rate);
        let tone = (0..frames_of(ms, rate)).map(|i| {
            let t = i as f64 / rate;
            (level * (-decay_per_s * t).exp() * (std::f64::consts::TAU * 200.0 * t).sin()) as f32
        });
        std::iter::repeat_n(0.0, silence).chain(tone).collect()
    }

    fn fixed(samples: Vec<f32>, settings: &FixSettings) -> (Fixed, crate::measure::Measures) {
        let result = fix(&SampleBuffer::mono(samples, RATE), settings);
        let m = measure(&result.buffer);
        (result, m)
    }

    #[test]
    fn a_clean_sample_is_left_as_it_is() {
        let samples = hit(0.0, 300.0, db_to_gain(KIT_PEAK_DB), 40.0);
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let samples: Vec<f32> = samples.iter().map(|s| s * db_to_gain(KIT_PEAK_DB) as f32 / peak).collect();
        let (result, _) = fixed(samples.clone(), &FixSettings::default());
        assert_eq!(result.changes, Vec::<String>::new());
        assert_eq!(result.buffer.left(), samples);
    }

    #[test]
    fn a_cut_in_the_silence_before_the_sound_gives_no_nan() {
        let settings = FixSettings { length_ms: Some(1.0), ..FixSettings::default() };
        let (result, _) = fixed(hit(20.0, 300.0, 0.7, 40.0), &settings);
        assert!(result.buffer.left().iter().all(|s| s.is_finite()), "{:?}", result.changes);
        assert!(result.changes.iter().any(|c| c.starts_with("silent")), "{:?}", result.changes);
        assert!(result.changes.iter().all(|c| !c.contains("inf") && !c.contains("NaN")), "{:?}", result.changes);
    }

    #[test]
    fn a_late_start_is_trimmed() {
        let (result, m) = fixed(hit(20.0, 300.0, 0.7, 40.0), &FixSettings { peak_db: None, ..FixSettings::default() });
        assert_eq!(result.changes, ["started 20 ms late: trimmed to 1 ms before its start"]);
        assert!(m.lead_in_ms <= PRE_ROLL_MS + 0.1, "{}", m.lead_in_ms);
        assert!((m.duration_ms - 301.0).abs() < 0.1, "{}", m.duration_ms);
    }

    #[test]
    fn a_loud_end_is_faded_out() {
        let (result, m) = fixed(hit(0.0, 300.0, 0.7, 2.0), &FixSettings { peak_db: None, ..FixSettings::default() });
        assert_eq!(result.changes.len(), 1);
        assert!(result.changes[0].starts_with("still loud at its end"), "{:?}", result.changes);
        assert!(m.end_level_db.unwrap() < END_LEVEL_LIMIT_DB - 20.0, "{:?}", m.end_level_db);
    }

    #[test]
    fn the_peak_is_set_and_dc_removed() {
        let samples: Vec<f32> = hit(0.0, 300.0, 0.2, 40.0).iter().map(|s| s + 0.05).collect();
        let (result, m) = fixed(samples, &FixSettings { fade_out_ms: 50.0, ..FixSettings::default() });
        assert!(result.changes.iter().any(|change| change.starts_with("DC 0.0")), "{:?}", result.changes);
        assert!(result.changes.last().unwrap().ends_with("set to -3.0 dB"), "{:?}", result.changes);
        assert!((amplitude_db(m.peak) - KIT_PEAK_DB).abs() < 0.01, "{}", m.peak);
        assert!(m.dc.abs() < DC_LIMIT);
    }

    #[test]
    fn a_cut_fades_out_and_a_high_pass_takes_the_rumble() {
        let rate = f64::from(RATE);
        let rumble: Vec<f32> =
            (0..RATE as usize).map(|i| (0.5 * (std::f64::consts::TAU * 30.0 * i as f64 / rate).sin()) as f32).collect();
        let settings =
            FixSettings { peak_db: None, highpass_hz: Some(200.0), length_ms: Some(250.0), ..FixSettings::default() };
        let (result, m) = fixed(rumble, &settings);
        assert_eq!(result.changes, ["high-passed at 200 Hz", "cut to 250 ms", "faded out over its last 125 ms"]);
        assert!((m.duration_ms - 250.0).abs() < 0.1);
        assert!(m.peak < 0.5 * 0.1, "{}", m.peak);
    }

    #[test]
    fn stereo_stays_stereo_and_silence_stays_silent() {
        let left = hit(0.0, 100.0, 0.3, 40.0);
        let stereo = SampleBuffer::from_channels(left.clone(), Some(left), RATE);
        let result = fix(&stereo, &FixSettings::default());
        assert!(result.buffer.right().is_some());
        let silent = SampleBuffer::mono(vec![0.0; 100], RATE);
        assert_eq!(fix(&silent, &FixSettings::default()), Fixed { buffer: silent, changes: Vec::new() });
    }
}
