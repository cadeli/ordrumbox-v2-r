//! The output panel's spectrum, computed as the Web Audio specification
//! describes an `AnalyserNode`'s byte frequency data, with the node's settings (`fftSize`
//! 4096, the default smoothing 0.8 and range -100 to -30 dB): a Blackman
//! window, an FFT, the magnitudes smoothed over time, in dB, as bytes.

use ordrumbox_core::num::gain_to_db;
use ordrumbox_engine::fft::fft;
use std::f64::consts::PI;

/// Samples per analysis (`analyser.fftSize`).
pub const FFT_SIZE: usize = ordrumbox_engine::SCOPE_SIZE;
/// Bins.
pub const BINS: usize = FFT_SIZE / 2;
const SMOOTHING: f64 = 0.8;
const MIN_DB: f64 = -100.0;
const MAX_DB: f64 = -30.0;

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
        Self { smoothed: vec![0.0; BINS], window }
    }
}

impl Analyser {
    /// `getByteFrequencyData` of `samples` (oldest first): one byte a bin.
    pub fn bytes(&mut self, samples: &[f32; FFT_SIZE]) -> Vec<u8> {
        let mut re: Vec<f64> = samples.iter().zip(&self.window).map(|(&s, w)| f64::from(s) * w).collect();
        let mut im = vec![0.0; FFT_SIZE];
        fft(&mut re, &mut im);
        let scale = 1.0 / FFT_SIZE as f64;
        (0..BINS)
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
        let peak = (0..BINS).max_by(|&a, &b| analyser.smoothed[a].total_cmp(&analyser.smoothed[b])).unwrap();
        assert_eq!(peak, 100);
        assert_eq!(bytes[100], 255);
        assert_eq!(bytes[1000], 0);
        let silence = [0.0f32; FFT_SIZE];
        for _ in 0..60 {
            bytes = analyser.bytes(&silence);
        }
        assert_eq!(bytes[100], 0);
    }
}
