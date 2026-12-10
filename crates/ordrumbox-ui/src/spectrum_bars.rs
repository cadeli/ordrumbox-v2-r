//! The song mode's spectrum, in the header: the sound playing in
//! [`BAND_COUNT`] bands, drawn as bars of LED segments, each with a peak
//! that falls slowly after it.

use crate::canvas::Canvas;
use crate::panel::Rect;
use crate::scale::Scale;
use crate::spectrum::{Analyser, BAND_COUNT, FFT_SIZE, bands};
use crate::theme;

/// How far a peak falls each frame, on the 0–255 scale of the bands.
const PEAK_FALL: u8 = 3;
/// The space between two bars, and the height of a segment and of the
/// space under it (at scale 1).
const BAR_GAP: i32 = 1;
const SEGMENT: i32 = 2;
const SEGMENT_GAP: i32 = 1;

/// The analyser and the bands of the last frame, and their peaks.
#[derive(Debug, Clone)]
pub struct SpectrumBars {
    analyser: Analyser,
    bands: [u8; BAND_COUNT],
    peaks: [u8; BAND_COUNT],
}

impl Default for SpectrumBars {
    fn default() -> Self {
        Self { analyser: Analyser::default(), bands: [0; BAND_COUNT], peaks: [0; BAND_COUNT] }
    }
}

impl SpectrumBars {
    /// Take the last samples played (oldest first) at `sample_rate`: the
    /// analyser smooths them with the frames before, the peaks fall.
    pub fn update(&mut self, samples: &[f32; FFT_SIZE], sample_rate: f64) {
        self.bands = bands(&self.analyser.bytes(samples), sample_rate);
        for (peak, &band) in self.peaks.iter_mut().zip(&self.bands) {
            *peak = peak.saturating_sub(PEAK_FALL).max(band);
        }
    }

    /// Something still shows: a bar or a peak not yet fallen.
    #[must_use]
    pub fn is_moving(&self) -> bool {
        self.peaks.iter().any(|&p| p > 0)
    }

    /// The bars in `r`, left to right from the lowest band, on the plots' screen.
    pub fn draw(&self, canvas: &mut Canvas, r: Rect, s: Scale) {
        canvas.fill_rect(r.x, r.y, r.w, r.h, theme::screen());
        let count = BAND_COUNT as i32;
        let (gap, step) = (BAR_GAP * s, (SEGMENT + SEGMENT_GAP) * s);
        let segment_count = r.h / step.max(1);
        let top = r.y + r.h - segment_count * step;
        for (i, (&band, &peak)) in (0..count).zip(self.bands.iter().zip(&self.peaks)) {
            let x = r.x + gap + i * (r.w - gap) / count;
            let w = r.x + gap + (i + 1) * (r.w - gap) / count - x - gap;
            let lit = segments(band, segment_count);
            for k in 0..segment_count {
                let color = if k < lit { theme::LIVE } else { theme::panel_2() };
                canvas.fill_rect(x, top + (segment_count - 1 - k) * step, w, SEGMENT * s, color);
            }
            let held = segments(peak, segment_count);
            if held > lit {
                canvas.fill_rect(x, top + (segment_count - held) * step, w, SEGMENT * s, theme::ACCENT);
            }
        }
    }
}

/// The segments of `segment_count` a band at `value` (0–255) lights.
fn segments(value: u8, segment_count: i32) -> i32 {
    (i32::from(value) * segment_count + 254) / 255
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_peaks_hold_then_fall_to_silence() {
        let mut bars = SpectrumBars::default();
        let rate = 48_000.0;
        let tone: [f32; FFT_SIZE] =
            std::array::from_fn(|i| (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / rate).sin() as f32);
        for _ in 0..30 {
            bars.update(&tone, rate);
        }
        assert!(bars.is_moving());
        let loudest = bars.bands.iter().copied().max().unwrap();
        assert_eq!(bars.peaks.iter().copied().max().unwrap(), loudest);
        let silence = [0.0; FFT_SIZE];
        bars.update(&silence, rate);
        assert!(bars.peaks.iter().zip(&bars.bands).all(|(p, b)| p >= b), "a peak holds over its bar");
        for _ in 0..200 {
            bars.update(&silence, rate);
        }
        assert!(!bars.is_moving());
    }

    #[test]
    fn the_bars_draw_at_any_size() {
        let bars = SpectrumBars {
            bands: std::array::from_fn(|i| (i * 8) as u8),
            peaks: [255; BAND_COUNT],
            ..SpectrumBars::default()
        };
        for (w, h) in [(1, 1), (40, 30), (300, 60)] {
            let mut pixels = vec![0; w * h];
            let mut canvas = Canvas::new(&mut pixels, w, h);
            bars.draw(&mut canvas, Rect::new(0, 0, w as i32, h as i32), Scale::ONE);
        }
    }

    #[test]
    fn a_band_lights_its_share_of_the_segments() {
        assert_eq!(segments(0, 10), 0);
        assert_eq!(segments(1, 10), 1);
        assert_eq!(segments(128, 10), 6);
        assert_eq!(segments(255, 10), 10);
    }
}
