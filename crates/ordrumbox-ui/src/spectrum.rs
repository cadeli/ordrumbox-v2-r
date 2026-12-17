//! The output panel's spectrum, computed as the Web Audio specification
//! describes an `AnalyserNode`'s byte frequency data, with the node's settings (`fftSize`
//! 4096, the default smoothing 0.8 and range -100 to -30 dB): a Blackman
//! window, an FFT, the magnitudes smoothed over time, in dB, as bytes.
//! The song mode's header groups those bins in [`BAND_COUNT`] bands.

use ordrumbox_core::num::gain_to_db;
use ordrumbox_engine::fft::fft;
use std::f64::consts::PI;

/// Samples per analysis (`analyser.fftSize`).
pub const FFT_SIZE: usize = ordrumbox_engine::SCOPE_SAMPLE_COUNT;
/// The frequency bins of an analysis: half its samples.
pub const BIN_COUNT: usize = FFT_SIZE / 2;
/// How much of the previous analysis a bin keeps (`smoothingTimeConstant`).
const SMOOTHING: f64 = 0.8;
/// The levels a bin's byte spans, dB: 0 at `MIN_DB` and under, 255 at
/// `MAX_DB` and over.
const MIN_DB: f64 = -100.0;
const MAX_DB: f64 = -30.0;
/// The bands of the song mode's spectrum, a third of an octave or so each...
pub const BAND_COUNT: usize = 32;
/// ...spaced evenly in pitch from the lowest band's bottom to the highest's top.
const LOWEST_HZ: f64 = 30.0;
const HIGHEST_HZ: f64 = 16_000.0;

/// The [`BAND_COUNT`] bands of `bins` (from [`Analyser::bytes`]) at
/// `sample_rate`: each the loudest bin from the one under its bottom to the
/// one under the next band's, at least one (the low bands are narrower than
/// a bin and share it).
#[must_use]
pub fn bands(bins: &[u8], sample_rate: f64) -> [u8; BAND_COUNT] {
    let bin_hz = sample_rate / FFT_SIZE as f64;
    let ratio = HIGHEST_HZ / LOWEST_HZ;
    // The bin under a band's bottom: truncation is meant.
    let bin = |band: usize| (LOWEST_HZ * ratio.powf(band as f64 / BAND_COUNT as f64) / bin_hz) as usize;
    std::array::from_fn(|band| {
        let first = bin(band);
        let end = bin(band + 1).max(first + 1);
        bins.get(first..end.min(bins.len())).and_then(|b| b.iter().max()).copied().unwrap_or(0)
    })
}

/// An analyser: the smoothed magnitudes of the last call.
#[derive(Debug, Clone)]
pub struct Analyser {
    smoothed: Vec<f64>,
    window: Vec<f64>,
}

impl Default for Analyser {
    fn default() -> Self {
        // The Blackman window, alpha 0.16.
        let (a0, a1, a2) = (0.42, 0.5, 0.08);
        let n = FFT_SIZE as f64;
        let window = (0..FFT_SIZE)
            .map(|i| a0 - a1 * (2.0 * PI * i as f64 / n).cos() + a2 * (4.0 * PI * i as f64 / n).cos())
            .collect();
        Self { smoothed: vec![0.0; BIN_COUNT], window }
    }
}

impl Analyser {
    /// `getByteFrequencyData` of `samples` (oldest first): one byte a bin.
    pub fn bytes(&mut self, samples: &[f32; FFT_SIZE]) -> Vec<u8> {
        let mut re: Vec<f64> = samples.iter().zip(&self.window).map(|(&s, w)| f64::from(s) * w).collect();
        let mut im = vec![0.0; FFT_SIZE];
        fft(&mut re, &mut im);
        let scale = 1.0 / FFT_SIZE as f64;
        (0..BIN_COUNT)
            .map(|k| {
                let magnitude = (re[k] * re[k] + im[k] * im[k]).sqrt() * scale;
                let smoothed = SMOOTHING * self.smoothed[k] + (1.0 - SMOOTHING) * magnitude;
                self.smoothed[k] = if smoothed.is_finite() { smoothed } else { 0.0 };
                let db = gain_to_db(self.smoothed[k]);
                (255.0 / (MAX_DB - MIN_DB) * (db - MIN_DB)).floor().clamp(0.0, 255.0) as u8
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_lights_its_bin_and_silence_decays() {
        let mut analyser = Analyser::default();
        // Bin 100 exactly, at full scale.
        let mut samples = [0.0f32; FFT_SIZE];
        for (i, s) in samples.iter_mut().enumerate() {
            *s = (2.0 * PI * 100.0 * i as f64 / FFT_SIZE as f64).sin() as f32;
        }
        let mut bytes = Vec::new();
        for _ in 0..30 {
            bytes = analyser.bytes(&samples);
        }
        // The window spreads the tone over its neighbours: the peak is its bin.
        let peak = (0..BIN_COUNT).max_by(|&a, &b| analyser.smoothed[a].total_cmp(&analyser.smoothed[b])).unwrap();
        assert_eq!(peak, 100);
        assert_eq!(bytes[100], 255);
        assert_eq!(bytes[1000], 0);
        let silence = [0.0f32; FFT_SIZE];
        for _ in 0..60 {
            bytes = analyser.bytes(&silence);
        }
        assert_eq!(bytes[100], 0);
    }

    #[test]
    fn a_tone_lights_its_band_only() {
        let rate = 48_000.0;
        let bin_hz = rate / FFT_SIZE as f64;
        let mut bins = vec![0u8; BIN_COUNT];
        // 1 kHz: log2(1000 / 30) / log2(16000 / 30) of the way up.
        bins[(1000.0 / bin_hz).round() as usize] = 200;
        let bands = bands(&bins, rate);
        let expected = ((1000.0f64 / LOWEST_HZ).ln() / (HIGHEST_HZ / LOWEST_HZ).ln() * BAND_COUNT as f64) as usize;
        let lit: Vec<usize> = (0..BAND_COUNT).filter(|&b| bands[b] > 0).collect();
        assert_eq!(lit, [expected]);
        assert_eq!(bands[expected], 200);
    }

    #[test]
    fn every_band_spans_a_bin_even_the_lowest() {
        let bins = vec![7u8; BIN_COUNT];
        assert_eq!(bands(&bins, 44_100.0), [7; BAND_COUNT]);
        assert_eq!(bands(&[], 44_100.0), [0; BAND_COUNT]);
    }
}
