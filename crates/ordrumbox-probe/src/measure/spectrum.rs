//! The spectrum of a sound and what is read from it: centroid, rolloff,
//! flatness, peaks, bands, and its pitch (YIN) with its harmonics.

use ordrumbox_engine::analysis::hz_to_note;

use super::{Measures, amplitude_db, power_db};
use crate::fft::power_spectrum;

/// The frame of the averaged spectrum, samples.
const SPECTRUM_SIZE: usize = 8192;
/// The step between two frames of the averaged spectrum, samples.
const SPECTRUM_HOP: usize = 2048;
/// Below this a bin is DC or the leak of DC, not part of the sound's spectrum.
pub(super) const MIN_SPECTRUM_HZ: f64 = 20.0;
/// The share of the energy under the rolloff frequency.
const ROLLOFF_ENERGY: f64 = 0.85;
/// The spectral peaks reported.
const PEAK_COUNT: usize = 8;
/// Bins two peaks stay apart: the width of a Hann window's main lobe.
const PEAK_SPACING_BINS: usize = 4;
/// A peak below this, dB relative to the strongest bin, is not reported.
const PEAK_FLOOR_DB: f64 = -60.0;
/// The harmonics whose level is reported, the fundamental first.
const HARMONIC_COUNT: usize = 8;
/// A periodicity below this is not a pitch.
const MIN_PITCH_CONFIDENCE: f64 = 0.5;
/// YIN's threshold: the first dip under it is the period, which keeps a
/// strong octave from winning over the true fundamental.
const PITCH_DIP: f64 = 0.15;
/// The lowest and the highest pitch YIN looks for.
const MIN_PITCH_HZ: f64 = 25.0;
const MAX_PITCH_HZ: f64 = 4000.0;
/// Largest share of a peak's level a frequency between two bins can lose
/// under a Hann window, dB.
const MAX_BIN_LOSS_DB: f64 = 1.5;
/// Long enough for two periods of [`MIN_PITCH_HZ`] at 48 kHz, so a contour does
/// not see pitch moves much shorter than 85 ms.
pub(super) const PITCH_FRAME: usize = 4096;
/// Width of a Hann window's main lobe in bins: the bins a sine's power spreads
/// over, summed, read this many times its power.
const HANN_ENERGY_BINS: f64 = 1.5;

/// A frequency band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub name: &'static str,
    pub low_hz: f64,
    pub high_hz: f64,
}

/// The bands energy is reported in.
pub const BANDS: [Band; 6] = [
    Band { name: "sub", low_hz: 20.0, high_hz: 60.0 },
    Band { name: "low", low_hz: 60.0, high_hz: 250.0 },
    Band { name: "lowMid", low_hz: 250.0, high_hz: 500.0 },
    Band { name: "mid", low_hz: 500.0, high_hz: 2000.0 },
    Band { name: "highMid", low_hz: 2000.0, high_hz: 6000.0 },
    Band { name: "high", low_hz: 6000.0, high_hz: f64::INFINITY },
];

/// A band's energy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandLevel {
    pub name: &'static str,
    /// Of the energy of all bands, 0 to 1.
    pub share: f64,
    /// A full-scale sine in the band reads 0 dB.
    pub db: f64,
}

/// The energy of each of [`BANDS`] in a power spectrum.
pub fn band_levels(power: &[f64], bin_hz: f64) -> Vec<BandLevel> {
    let energies: Vec<f64> = BANDS
        .iter()
        .map(|band| {
            // The bins rise in frequency: those of the band are one run.
            let hz = |i: usize| i as f64 * bin_hz;
            let bins = power.iter().enumerate().skip_while(|&(i, _)| hz(i) < band.low_hz);
            bins.take_while(|&(i, _)| hz(i) < band.high_hz).map(|(_, p)| p).sum()
        })
        .collect();
    let total: f64 = energies.iter().sum();
    BANDS
        .iter()
        .zip(energies)
        .map(|(band, energy)| BandLevel {
            name: band.name,
            share: if total > 0.0 { energy / total } else { 0.0 },
            db: amplitude_db((energy / HANN_ENERGY_BINS).sqrt()),
        })
        .collect()
}

/// A frequency with its level, dB relative to the strongest bin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralPeak {
    pub hz: f64,
    pub db: f64,
}

/// The parabola through `(-1, a)`, `(0, b)` and `(1, c)`: three bins or
/// lags around a peak or a dip, read between them.
#[derive(Debug, Clone, Copy)]
struct Parabola {
    /// Its curvature: below 0 a peak, above 0 a dip, 0 a line.
    bend: f64,
    /// Where its vertex is, from the middle point (0 for a line).
    offset: f64,
    /// Its value at the vertex (`b` for a line).
    top: f64,
}

impl Parabola {
    fn through(a: f64, b: f64, c: f64) -> Self {
        let bend = a - 2.0 * b + c;
        if bend == 0.0 {
            return Self { bend, offset: 0.0, top: b };
        }
        Self { bend, offset: 0.5 * (a - c) / bend, top: b - (a - c) * (a - c) / (8.0 * bend) }
    }
}

/// Power per bin over the whole sound, frame powers averaged.
fn average_spectrum(samples: &[f64]) -> Vec<f64> {
    let mut total = vec![0.0; SPECTRUM_SIZE / 2 + 1];
    let last = samples.len().saturating_sub(SPECTRUM_SIZE);
    let mut frame_count = 0.0;
    for start in (0..=last).step_by(SPECTRUM_HOP) {
        let end = (start + SPECTRUM_SIZE).min(samples.len());
        for (sum, power) in total.iter_mut().zip(power_spectrum(&samples[start..end], SPECTRUM_SIZE)) {
            *sum += power;
        }
        frame_count += 1.0;
    }
    total.iter_mut().for_each(|p| *p /= frame_count);
    total
}

/// Energy-weighted mean frequency of the bins from `first_bin` on. Weighing
/// by amplitude would let thousands of quiet bins outweigh the sound.
pub(super) fn centroid(power: &[f64], bin_hz: f64, first_bin: usize) -> Option<f64> {
    let (mut weighted, mut sum) = (0.0, 0.0);
    for (i, p) in power.iter().enumerate().skip(first_bin) {
        weighted += p * i as f64 * bin_hz;
        sum += p;
    }
    (sum > 0.0).then_some(weighted / sum)
}

/// The strongest local maxima, strongest first, their frequency refined from
/// their neighbours.
fn spectral_peaks(db: &[f64], bin_hz: f64, first_bin: usize) -> Vec<SpectralPeak> {
    let mut candidates: Vec<(usize, f64)> = (first_bin.max(1)..db.len().saturating_sub(1))
        .filter(|&i| db[i] >= PEAK_FLOOR_DB && db[i] > db[i - 1] && db[i] >= db[i + 1])
        .map(|i| (i, db[i]))
        .collect();
    candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut chosen: Vec<(usize, f64)> = Vec::new();
    for candidate in candidates {
        if chosen.len() == PEAK_COUNT {
            break;
        }
        if chosen.iter().all(|c| c.0.abs_diff(candidate.0) >= PEAK_SPACING_BINS) {
            chosen.push(candidate);
        }
    }
    chosen
        .into_iter()
        .map(|(i, level)| {
            let offset = Parabola::through(db[i - 1], db[i], db[i + 1]).offset;
            SpectralPeak { hz: (i as f64 + offset) * bin_hz, db: level }
        })
        .collect()
}

/// Level around `hz`, dB relative to the strongest bin; `None` above Nyquist.
fn level_at(db: &[f64], bin_hz: f64, hz: f64) -> Option<f64> {
    let bin = (hz / bin_hz).round() as usize;
    if bin + 1 >= db.len() {
        return None;
    }
    let low = bin.saturating_sub(1);
    let strongest = (low..=bin + 1).fold(low, |best, i| if db[i] > db[best] { i } else { best });
    if strongest == 0 || strongest + 1 >= db.len() {
        return Some(db[strongest]);
    }
    // A frequency between two bins reads low: the top of the parabola through
    // the three bins around it is its level.
    let b = db[strongest];
    let parabola = Parabola::through(db[strongest - 1], b, db[strongest + 1]);
    let gain = if parabola.bend < 0.0 { parabola.top - b } else { 0.0 };
    Some(b + gain.min(MAX_BIN_LOSS_DB))
}

/// YIN over `frame`: the frequency of its period and how periodic it is, 0 to
/// 1; the frequency is `None` under [`MIN_PITCH_CONFIDENCE`].
pub(super) fn detect_pitch(frame: &[f64], rate: f64) -> (Option<f64>, f64) {
    let max_lag = ((rate / MIN_PITCH_HZ) as usize).min(frame.len() / 2);
    let min_lag = ((rate / MAX_PITCH_HZ) as usize).max(2);
    if max_lag <= min_lag + 1 {
        return (None, 0.0);
    }
    let compared = frame.len() - max_lag;
    let mut normalized = vec![1.0; max_lag + 1];
    let mut running = 0.0;
    for lag in 1..=max_lag {
        let difference: f64 = (0..compared).map(|j| (frame[j] - frame[j + lag]).powi(2)).sum();
        running += difference;
        normalized[lag] = if running > 0.0 { difference * lag as f64 / running } else { 1.0 };
    }
    let mut best = min_lag;
    for lag in min_lag..max_lag {
        if normalized[lag] < PITCH_DIP {
            best = lag;
            while best < max_lag - 1 && normalized[best + 1] < normalized[best] {
                best += 1;
            }
            break;
        }
        if normalized[lag] < normalized[best] {
            best = lag;
        }
    }
    let confidence = (1.0 - normalized[best]).clamp(0.0, 1.0);
    if confidence < MIN_PITCH_CONFIDENCE {
        return (None, confidence);
    }
    let parabola = Parabola::through(normalized[best - 1], normalized[best], normalized[best + 1]);
    let offset = if parabola.bend > 0.0 { parabola.offset.clamp(-1.0, 1.0) } else { 0.0 };
    (Some(rate / (best as f64 + offset)), confidence)
}

/// The loudest [`PITCH_FRAME`] samples of the sound, or all of it.
fn loudest_frame(samples: &[f64]) -> &[f64] {
    if samples.len() <= PITCH_FRAME {
        return samples;
    }
    let energy = |start: usize| samples[start..start + PITCH_FRAME].iter().map(|s| s * s).sum::<f64>();
    let starts = (0..=samples.len() - PITCH_FRAME).step_by(PITCH_FRAME / 8);
    let best = starts.map(|start| (start, energy(start))).max_by(|a, b| a.1.total_cmp(&b.1));
    let start = best.map_or(0, |(start, _)| start);
    &samples[start..start + PITCH_FRAME]
}

/// The spectrum of `samples` and what is read from it: centroid, rolloff,
/// flatness, peaks, pitch and its harmonics, band levels.
pub(super) fn measure_spectrum(samples: &[f64], rate: f64, result: &mut Measures) {
    let power = average_spectrum(samples);
    let bin_hz = rate / SPECTRUM_SIZE as f64;
    result.spectrum_bin_hz = bin_hz;
    let first_bin = (MIN_SPECTRUM_HZ / bin_hz).ceil() as usize;
    let strongest = power[first_bin..].iter().copied().fold(0.0, f64::max);
    let db: Vec<f64> = power.iter().map(|&p| power_db(p, strongest)).collect();
    result.centroid_hz = centroid(&power, bin_hz, first_bin);
    let energy: f64 = power[first_bin..].iter().sum();
    let mut running = 0.0;
    result.rolloff_hz = power.iter().enumerate().skip(first_bin).find_map(|(i, p)| {
        running += p;
        (energy > 0.0 && running >= energy * ROLLOFF_ENERGY).then_some(i as f64 * bin_hz)
    });
    let count = (power.len() - first_bin) as f64;
    if energy > 0.0 {
        let log_mean = power[first_bin..].iter().map(|p| p.max(1e-30).ln()).sum::<f64>() / count;
        result.flatness = Some(log_mean.exp() / (energy / count));
    }
    result.peaks = spectral_peaks(&db, bin_hz, first_bin);

    (result.fundamental_hz, result.pitch_confidence) = detect_pitch(loudest_frame(samples), rate);
    if let Some(f0) = result.fundamental_hz {
        result.note = hz_to_note(f0).map(|note| note.to_string());
        if let Some(reference) = level_at(&db, bin_hz, f0) {
            result.harmonics_db = (1..=HARMONIC_COUNT)
                .map_while(|k| level_at(&db, bin_hz, f0 * k as f64))
                .map(|level| level - reference)
                .collect();
            if f0 / 2.0 >= MIN_SPECTRUM_HZ {
                result.sub_octave_db = level_at(&db, bin_hz, f0 / 2.0).map(|level| level - reference);
            }
        }
    }
    result.spectrum_db = db;
    result.bands = band_levels(&power, bin_hz);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_level_rises_above_what_a_bin_can_lose() {
        // A bin next to the floor would otherwise bend the parabola far up.
        let db = [-120.0, -120.0, -100.0, -120.0];
        assert!(level_at(&db, 1.0, 2.0).unwrap() <= -100.0 + MAX_BIN_LOSS_DB);
    }
}
