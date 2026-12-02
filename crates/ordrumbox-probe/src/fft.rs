//! The windowed power spectrum of a segment, through the engine's FFT.

use std::f64::consts::PI;

use ordrumbox_engine::fft::fft;

/// Power per bin (`size / 2 + 1` bins) of `segment` under a Hann window as
/// long as the segment, zero-padded to `size`, a power of two. A sine of
/// amplitude `a` centred on a bin reads `a * a`.
pub fn power_spectrum(segment: &[f64], size: usize) -> Vec<f64> {
    let used = segment.len().min(size);
    let (mut re, mut im) = (vec![0.0; size], vec![0.0; size]);
    let mut window_sum = 0.0;
    for (i, sample) in segment[..used].iter().enumerate() {
        let window = 0.5 - 0.5 * (2.0 * PI * (i as f64 + 0.5) / used as f64).cos();
        re[i] = sample * window;
        window_sum += window;
    }
    fft(&mut re, &mut im);
    let scale = if window_sum > 0.0 { 2.0 / window_sum } else { 0.0 };
    (0..=size / 2).map(|i| (re[i] * re[i] + im[i] * im[i]) * scale * scale).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn a_sine_reads_its_amplitude_in_its_bin() {
        let size = 1024;
        let samples: Vec<f64> = (0..size).map(|i| 0.5 * (TAU * 64.0 * i as f64 / size as f64).sin()).collect();
        let power = power_spectrum(&samples, size);
        assert_eq!(power.len(), size / 2 + 1);
        assert!((power[64].sqrt() - 0.5).abs() < 0.01);
        assert!(power[200] < 1e-12);
    }
}
