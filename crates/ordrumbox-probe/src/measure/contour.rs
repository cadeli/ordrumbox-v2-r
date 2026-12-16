//! How a sound changes over time: its pitch and brightness contours and its
//! spectrogram.

use super::spectrum::{MIN_SPECTRUM_HZ, PITCH_FRAME, centroid, detect_pitch};
use super::{TimePoint, peak, power_db};
use crate::fft::power_spectrum;

/// The most points of the brightness contour.
const CONTOUR_POINTS: usize = 64;
/// The most points of the pitch contour.
const PITCH_CONTOUR_POINTS: usize = 32;
/// Over two periods of a 65 Hz note at 48 kHz: shorter, the centroid follows
/// each period of a low note instead of the sound's brightness.
const CENTROID_FRAME: usize = 2048;
/// Frames quieter than this relative to the loudest have no meaningful
/// pitch or brightness.
const CONTOUR_FLOOR: f64 = 0.01;
/// The spectrogram's columns, evenly over the sound.
pub const SPECTROGRAM_COLUMNS: usize = 160;
/// The spectrogram's bands, log-spaced from [`SPECTROGRAM_MIN_HZ`] to Nyquist.
pub const SPECTROGRAM_BANDS: usize = 48;
/// The lower edge of the spectrogram's first band.
pub const SPECTROGRAM_MIN_HZ: f64 = 30.0;
/// The frame of a spectrogram column, samples.
const SPECTROGRAM_FRAME: usize = 2048;

/// Start of each frame of `frame` samples, at most `count`, evenly over the sound.
fn frame_starts(length: usize, frame: usize, count: usize) -> Vec<usize> {
    if length < frame {
        return Vec::new();
    }
    let hop = ((length - frame) / count.max(1)).max(frame / 8).max(1);
    (0..=length - frame).step_by(hop).collect()
}

/// Pitch and centroid over time, on the frames loud enough to have them.
pub(super) fn contours(samples: &[f64], rate: u32) -> (Vec<TimePoint>, Vec<TimePoint>) {
    let rate = f64::from(rate);
    let loudest = peak(samples);
    let time_of = |start: usize, frame: usize| (start as f64 + frame as f64 / 2.0) * 1000.0 / rate;
    let loud = |frame: &[f64]| peak(frame) >= loudest * CONTOUR_FLOOR;

    let mut pitch = Vec::new();
    for start in frame_starts(samples.len(), PITCH_FRAME, PITCH_CONTOUR_POINTS) {
        let frame = &samples[start..start + PITCH_FRAME];
        if !loud(frame) {
            continue;
        }
        if let (Some(hz), _) = detect_pitch(frame, rate) {
            pitch.push(TimePoint { ms: time_of(start, PITCH_FRAME), value: hz });
        }
    }
    let bin_hz = rate / CENTROID_FRAME as f64;
    let first_bin = (MIN_SPECTRUM_HZ / bin_hz).ceil() as usize;
    let mut brightness = Vec::new();
    for start in frame_starts(samples.len(), CENTROID_FRAME, CONTOUR_POINTS) {
        let frame = &samples[start..start + CENTROID_FRAME];
        if !loud(frame) {
            continue;
        }
        if let Some(hz) = centroid(&power_spectrum(frame, CENTROID_FRAME), bin_hz, first_bin) {
            brightness.push(TimePoint { ms: time_of(start, CENTROID_FRAME), value: hz });
        }
    }
    (pitch, brightness)
}

/// `f(highest / lowest)` of a contour's values; `None` under two points.
pub(super) fn contour_range(contour: &[TimePoint], f: impl Fn(f64) -> f64) -> Option<f64> {
    if contour.len() < 2 {
        return None;
    }
    let low = contour.iter().fold(f64::INFINITY, |m, p| m.min(p.value));
    let high = contour.iter().fold(0.0f64, |m, p| m.max(p.value));
    (low > 0.0).then(|| f(high / low))
}

/// Frequency of the lower edge of a spectrogram band.
pub fn band_hz(band: usize, nyquist: f64) -> f64 {
    SPECTROGRAM_MIN_HZ * (nyquist / SPECTROGRAM_MIN_HZ).powf(band as f64 / SPECTROGRAM_BANDS as f64)
}

pub(super) fn spectrogram(samples: &[f64], rate: f64) -> Vec<Vec<f64>> {
    let bin_hz = rate / SPECTROGRAM_FRAME as f64;
    let nyquist = rate / 2.0;
    let hop = (samples.len() / SPECTROGRAM_COLUMNS).max(1);
    let powers: Vec<Vec<f64>> = (0..SPECTROGRAM_COLUMNS.min(samples.len()))
        .map(|column| {
            let start = column * hop;
            let end = (start + SPECTROGRAM_FRAME).min(samples.len());
            let power = power_spectrum(&samples[start..end], SPECTROGRAM_FRAME);
            (0..SPECTROGRAM_BANDS)
                .map(|band| {
                    let low = (band_hz(band, nyquist) / bin_hz).round() as usize;
                    let high = ((band_hz(band + 1, nyquist) / bin_hz).round() as usize).clamp(low, power.len() - 1);
                    power[low.min(high)..=high].iter().copied().fold(0.0, f64::max)
                })
                .collect()
        })
        .collect();
    let strongest = powers.iter().flatten().copied().fold(0.0, f64::max);
    powers.iter().map(|column| column.iter().map(|&p| power_db(p, strongest)).collect()).collect()
}
