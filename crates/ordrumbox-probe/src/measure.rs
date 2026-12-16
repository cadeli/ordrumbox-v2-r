//! The measurements of one sound.

use ordrumbox_core::num::{gain_to_db, power_to_db};
use ordrumbox_dsp::SampleBuffer;

mod contour;
mod spectrum;
pub use contour::{SPECTROGRAM_BANDS, SPECTROGRAM_COLUMNS, SPECTROGRAM_MIN_HZ, band_hz};
use contour::{contour_range, contours, spectrogram};
use spectrum::measure_spectrum;
pub use spectrum::{BANDS, Band, BandLevel, SpectralPeak, band_levels};

/// Lowest level reported relative to the strongest bin.
const FLOOR_DB: f64 = -120.0;
/// The window of the RMS envelope, ms.
const ENVELOPE_WINDOW_MS: f64 = 10.0;
/// The envelope's step, ms.
const ENVELOPE_HOP_MS: f64 = 1.0;

/// Last part of a sound compared to its peak.
pub const END_WINDOW_MS: f64 = 5.0;
/// Share of the peak where a sound counts as started.
pub const LEAD_IN_LEVEL: f64 = 0.01;

/// The middle value, the higher of the two middle ones in an even count;
/// `None` when empty.
pub fn median(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len() / 2).copied()
}

/// A value at a time, milliseconds from the start of the sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimePoint {
    pub ms: f64,
    pub value: f64,
}

/// Everything measured on a sound. Levels are of the stereo signal, the rest
/// of its mono sum.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Measures {
    pub sample_rate: u32,
    /// Whether the file has a right channel.
    pub is_stereo: bool,
    pub duration_ms: f64,
    /// Highest absolute sample, either channel.
    pub peak: f64,
    pub rms_db: f64,
    pub dc: f64,
    /// Peak over RMS of the mono sum, dB.
    pub crest_db: f64,
    /// Frames at or over full scale.
    pub clipped_frames: usize,
    /// Left RMS over right RMS, dB.
    pub balance_db: f64,
    /// From 10% to 90% of the peak, on the samples themselves: a low note
    /// adds up to a quarter of its period.
    pub attack_ms: Option<f64>,
    /// Where the 10 ms RMS envelope is highest.
    pub envelope_peak_ms: Option<f64>,
    /// From the envelope's peak to its last point within 20 dB of it.
    pub decay_20db_ms: Option<f64>,
    /// The envelope's last point within 60 dB of its peak.
    pub end_ms: Option<f64>,
    pub centroid_hz: Option<f64>,
    /// Frequency under which 85% of the energy lies.
    pub rolloff_hz: Option<f64>,
    /// Geometric over arithmetic mean of the power: near 0 for tones, higher
    /// for noise.
    pub flatness: Option<f64>,
    pub peaks: Vec<SpectralPeak>,
    /// Period of the loudest frame, `MIN_PITCH_HZ` to `MAX_PITCH_HZ` (YIN).
    pub fundamental_hz: Option<f64>,
    pub note: Option<String>,
    pub pitch_confidence: f64,
    /// Level of each multiple of the fundamental, dB relative to the first.
    pub harmonics_db: Vec<f64>,
    /// Level an octave under the fundamental, dB relative to the fundamental.
    pub sub_octave_db: Option<f64>,
    pub pitch_track: Vec<TimePoint>,
    /// Highest over lowest tracked pitch, cents.
    pub pitch_range_cents: Option<f64>,
    pub centroid_track: Vec<TimePoint>,
    /// Highest over lowest tracked centroid, octaves.
    pub brightness_range_octaves: Option<f64>,
    /// RMS, dB, every millisecond.
    pub envelope_db: Vec<TimePoint>,
    /// Bins from 0 Hz, each `spectrum_bin_hz` wide, dB relative to the
    /// strongest, power averaged over the sound.
    pub spectrum_db: Vec<f64>,
    pub spectrum_bin_hz: f64,
    pub bands: Vec<BandLevel>,
    /// Before the sound reaches 1% of its peak.
    pub lead_in_ms: f64,
    /// Last 5 ms over the peak, dB: near 0 for a sound that is cut off.
    pub end_level_db: Option<f64>,
    /// Columns of [`SPECTROGRAM_BANDS`] log-spaced bands, dB relative to the
    /// strongest cell.
    pub spectrogram_db: Vec<Vec<f64>>,
}

/// Amplitude to dB; -∞ for silence.
pub fn amplitude_db(value: f64) -> f64 {
    if value > 0.0 { gain_to_db(value) } else { f64::NEG_INFINITY }
}

fn power_db(power: f64, reference: f64) -> f64 {
    if power > 0.0 && reference > 0.0 { power_to_db(power / reference).max(FLOOR_DB) } else { FLOOR_DB }
}

/// Largest absolute value of `samples`, 0 when there are none.
#[must_use]
pub fn peak<T: Copy + Into<f64>>(samples: &[T]) -> f64 {
    samples.iter().fold(0.0, |m, &s| m.max(s.into().abs()))
}

/// Root mean square of `samples`, 0 when there are none.
pub fn rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f64>() / samples.len() as f64).sqrt()
}

/// Measure `buffer`.
pub fn measure(buffer: &SampleBuffer) -> Measures {
    let rate = f64::from(buffer.sample_rate());
    let left = buffer.left();
    let right = buffer.right().unwrap_or(left);
    let frames = left.len().min(right.len());
    let samples: Vec<f64> = left.iter().zip(right).map(|(&l, &r)| (f64::from(l) + f64::from(r)) * 0.5).collect();
    let mut result = Measures {
        sample_rate: buffer.sample_rate(),
        is_stereo: buffer.right().is_some(),
        duration_ms: frames as f64 * 1000.0 / rate,
        ..Measures::default()
    };
    let wide = |channel: &[f32]| channel[..frames].iter().map(|&s| f64::from(s)).collect::<Vec<f64>>();
    let (left_wide, right_wide) = (wide(left), wide(right));
    result.peak = peak(&left_wide).max(peak(&right_wide));
    result.clipped_frames = left_wide.iter().zip(&right_wide).filter(|(l, r)| l.abs() >= 1.0 || r.abs() >= 1.0).count();
    let total_rms = rms(&samples);
    result.rms_db = amplitude_db(total_rms);
    if frames == 0 || result.peak == 0.0 {
        return result;
    }
    result.dc = samples.iter().sum::<f64>() / frames as f64;
    let mono_peak = peak(&samples);
    result.crest_db = if total_rms > 0.0 { amplitude_db(mono_peak / total_rms) } else { 0.0 };
    let (left_rms, right_rms) = (rms(&left_wide), rms(&right_wide));
    result.balance_db = if left_rms > 0.0 && right_rms > 0.0 { amplitude_db(left_rms / right_rms) } else { 0.0 };

    measure_envelope(&samples, rate, &mut result);
    if mono_peak > 0.0 {
        let first_at = |level: f64| samples.iter().position(|s| s.abs() >= level * mono_peak);
        if let (Some(low), Some(high)) = (first_at(0.1), first_at(0.9)) {
            result.attack_ms = Some((high - low) as f64 * 1000.0 / rate);
        }
        let started = samples.iter().position(|s| s.abs() >= LEAD_IN_LEVEL * mono_peak).unwrap_or(0);
        result.lead_in_ms = started as f64 * 1000.0 / rate;
        let window = ((END_WINDOW_MS * rate / 1000.0) as usize).clamp(1, frames);
        result.end_level_db = Some(amplitude_db(rms(&samples[frames - window..]) / mono_peak));
    }

    measure_spectrum(&samples, rate, &mut result);

    (result.pitch_track, result.centroid_track) = contours(&samples, buffer.sample_rate());
    result.pitch_range_cents = contour_range(&result.pitch_track, |ratio| 1200.0 * ratio.log2());
    result.brightness_range_octaves = contour_range(&result.centroid_track, f64::log2);
    result.spectrogram_db = spectrogram(&samples, rate);
    result
}

/// The RMS envelope and the times read from it.
fn measure_envelope(samples: &[f64], rate: f64, result: &mut Measures) {
    let window = ((ENVELOPE_WINDOW_MS * rate / 1000.0) as usize).clamp(1, samples.len());
    let hop = ((ENVELOPE_HOP_MS * rate / 1000.0) as usize).max(1);
    let mut cumulative = Vec::with_capacity(samples.len() + 1);
    cumulative.push(0.0);
    for s in samples {
        cumulative.push(cumulative[cumulative.len() - 1] + s * s);
    }
    let levels: Vec<TimePoint> = (0..=samples.len() - window)
        .step_by(hop)
        .map(|start| {
            let energy = (cumulative[start + window] - cumulative[start]).max(0.0);
            TimePoint {
                ms: (start as f64 + window as f64 / 2.0) * 1000.0 / rate,
                value: (energy / window as f64).sqrt(),
            }
        })
        .collect();
    let Some(top) = levels.iter().copied().max_by(|a, b| a.value.total_cmp(&b.value)) else { return };
    if top.value <= 0.0 {
        return;
    }
    let last_within = |ratio: f64| levels.iter().rev().find(|p| p.value >= top.value * ratio).map(|p| p.ms);
    result.envelope_peak_ms = Some(top.ms);
    result.decay_20db_ms = last_within(0.1).map(|ms| ms - top.ms);
    result.end_ms = last_within(0.001);
    result.envelope_db = levels.iter().map(|p| TimePoint { ms: p.ms, value: amplitude_db(p.value) }).collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: u32 = 48_000;

    fn signal(seconds: f64, f: impl Fn(f64) -> f64) -> SampleBuffer {
        let frames = (seconds * f64::from(RATE)) as usize;
        SampleBuffer::mono((0..frames).map(|i| f(i as f64 / f64::from(RATE)) as f32).collect(), RATE)
    }

    #[test]
    fn a_sine_has_one_harmonic_and_the_right_levels() {
        let m = measure(&signal(0.5, |t| 0.5 * (TAU * 440.0 * t).sin()));
        assert!((m.peak - 0.5).abs() < 1e-3);
        assert!((m.rms_db - amplitude_db(0.5 / 2f64.sqrt())).abs() < 0.01);
        assert!((m.crest_db - 3.01).abs() < 0.05);
        assert!(m.dc.abs() < 1e-3);
        assert_eq!(m.clipped_frames, 0);
        assert!((m.fundamental_hz.unwrap() - 440.0).abs() < 2.0);
        assert!(m.note.as_deref().unwrap().starts_with("A4"));
        assert!((m.peaks[0].hz - 440.0).abs() < 1.0);
        assert!((m.centroid_hz.unwrap() - 440.0).abs() < 25.0, "{:?}", m.centroid_hz);
        assert_eq!(m.harmonics_db[0], 0.0);
        assert!(m.harmonics_db[1] < -60.0);
        assert!(m.sub_octave_db.unwrap() < -60.0);
    }

    #[test]
    fn a_low_dull_tone_is_found_and_not_its_octave() {
        let low = measure(&signal(1.0, |t| (TAU * 32.7 * t).sin() + 0.1 * (TAU * 65.4 * t).sin()));
        assert!((low.fundamental_hz.unwrap() - 32.7).abs() < 0.5, "{:?}", low.fundamental_hz);
        assert!(low.pitch_range_cents.unwrap() < 20.0, "{:?}", low.pitch_range_cents);
        let strong_octave = measure(&signal(1.0, |t| 0.3 * (TAU * 65.4 * t).sin() + (TAU * 130.8 * t).sin()));
        assert!((strong_octave.fundamental_hz.unwrap() - 65.4).abs() < 0.5, "{:?}", strong_octave.fundamental_hz);
    }

    #[test]
    fn bands_read_their_share_and_level() {
        let m = measure(&signal(0.5, |t| 0.5 * (TAU * 1000.0 * t).sin() + 0.25 * (TAU * 100.0 * t).sin()));
        let band = |name: &str| *m.bands.iter().find(|b| b.name == name).unwrap();
        assert!((band("mid").db + 6.02).abs() < 0.3, "{:?}", m.bands);
        assert!((band("low").db + 12.04).abs() < 0.3, "{:?}", m.bands);
        assert!((band("mid").share - 0.8).abs() < 0.01);
        assert!(band("high").share < 1e-6);
    }

    #[test]
    fn the_start_and_the_end_are_read() {
        let late =
            measure(&signal(
                0.2,
                |t| if t < 0.02 { 0.0 } else { (-(t - 0.02) / 0.01).exp() * (TAU * 1000.0 * t).sin() },
            ));
        assert!((late.lead_in_ms - 20.0).abs() < 0.5, "{}", late.lead_in_ms);
        assert!(late.end_level_db.unwrap() < -60.0);
        let cut = measure(&signal(0.2, |t| (TAU * 1000.0 * t).sin()));
        assert!(cut.end_level_db.unwrap() > -6.0, "{:?}", cut.end_level_db);
    }

    #[test]
    fn harmonics_read_their_levels() {
        let m = measure(&signal(0.5, |t| 0.5 * (TAU * 200.0 * t).sin() + 0.25 * (TAU * 400.0 * t).sin()));
        assert!((m.harmonics_db[1] + 6.02).abs() < 0.3, "{:?}", m.harmonics_db);
    }

    #[test]
    fn a_rectified_sine_shows_dc_and_nothing_an_octave_under() {
        let m = measure(&signal(0.5, |t| (TAU * 50.0 * t).sin().abs()));
        assert!((m.dc - 2.0 / std::f64::consts::PI).abs() < 0.01);
        assert!((m.fundamental_hz.unwrap() - 100.0).abs() < 1.0);
        assert!(m.sub_octave_db.unwrap() < -60.0);
    }

    #[test]
    fn attack_and_decay_are_timed() {
        let attack = measure(&signal(0.2, |t| (t / 0.02).min(1.0) * (TAU * 1000.0 * t).sin()));
        assert!((attack.attack_ms.unwrap() - 16.0).abs() < 1.5, "{:?}", attack.attack_ms);
        // 20 dB every 100 ms.
        let decay = measure(&signal(0.6, |t| 10f64.powf(-t / 0.1) * (TAU * 1000.0 * t).sin()));
        assert!((decay.decay_20db_ms.unwrap() - 100.0).abs() < 3.0, "{:?}", decay.decay_20db_ms);
        assert!((decay.end_ms.unwrap() - 300.0).abs() < 8.0, "{:?}", decay.end_ms);
    }

    #[test]
    fn a_sweep_moves_pitch_and_brightness() {
        // 200 to 400 Hz over the second: the phase is the integral of the frequency.
        let m = measure(&signal(1.0, |t| (TAU * 200.0 * (2f64.powf(t) - 1.0) / std::f64::consts::LN_2).sin()));
        assert!((m.pitch_range_cents.unwrap() - 1200.0).abs() < 150.0, "{:?}", m.pitch_range_cents);
        assert!((m.brightness_range_octaves.unwrap() - 1.0).abs() < 0.4, "{:?}", m.brightness_range_octaves);
        let steady = measure(&signal(1.0, |t| (TAU * 300.0 * t).sin()));
        assert!(steady.pitch_range_cents.unwrap() < 20.0);
    }

    #[test]
    fn noise_is_flatter_than_a_tone() {
        let mut state = 12_345u32;
        let noise: Vec<f32> = (0..24_000)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (f64::from(state) / f64::from(u32::MAX) * 2.0 - 1.0) as f32
            })
            .collect();
        let noisy = measure(&SampleBuffer::mono(noise, RATE));
        let tone = measure(&signal(0.5, |t| (TAU * 440.0 * t).sin()));
        assert!(noisy.flatness.unwrap() > 0.3 && tone.flatness.unwrap() < 0.01);
        assert!(noisy.fundamental_hz.is_none());
    }

    #[test]
    fn clipping_balance_and_silence() {
        let hot =
            measure(&SampleBuffer::from_channels(vec![1.2, 0.5, 1.0, 0.0], Some(vec![0.6, 0.25, 0.5, 0.0]), RATE));
        assert_eq!(hot.clipped_frames, 2);
        assert!((hot.balance_db - 6.02).abs() < 0.01);
        let silent = measure(&SampleBuffer::mono(vec![0.0; 1000], RATE));
        assert_eq!(silent.peak, 0.0);
        assert_eq!(silent.rms_db, f64::NEG_INFINITY);
        assert_eq!(silent.attack_ms, None);
        assert_eq!(measure(&SampleBuffer::mono(Vec::new(), RATE)).duration_ms, 0.0);
    }
}
