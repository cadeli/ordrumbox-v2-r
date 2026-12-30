//! What the kit editor shows about a sample: its envelope, length,
//! peak and RMS levels, and the note it sounds (autocorrelation over its
//! loudest frame).

use ordrumbox_core::midi_keys::{octave, pitch_class_name};
use ordrumbox_core::num::{db_to_gain, gain_to_db, round_to};
use ordrumbox_dsp::SampleBuffer;

use crate::fft::fft;
use crate::kit::KIT_PEAK_DB;

/// Points of the envelope.
const ENVELOPE_POINTS: usize = 128;
/// Samples of the frame the pitch is estimated on.
const PITCH_FRAME: usize = 4096;
/// The range of the pitches it looks for, Hz.
const MIN_FUNDAMENTAL_HZ: f64 = 40.0;
const MAX_FUNDAMENTAL_HZ: f64 = 2000.0;
/// Under this correlation, the sample has no pitch.
const MIN_CORRELATION: f64 = 0.1;
/// The first peak of correlation counts when it reaches this share of the
/// best one, and at least [`MIN_PEAK_CORRELATION`]: the fundamental, not a
/// multiple of its period.
const NEAR_BEST: f64 = 0.9;
const MIN_PEAK_CORRELATION: f64 = 0.6;

/// The nearest note of a frequency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NearestNote {
    pub name: &'static str,
    pub octave: i32,
    pub cents: i32,
    pub midi: i32,
}

impl std::fmt::Display for NearestNote {
    /// The note and its cents: "A4 +3ct".
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sign = if self.cents > 0 { "+" } else { "" };
        write!(f, "{}{} {sign}{}ct", self.name, self.octave, self.cents)
    }
}

/// The (fractional) MIDI note of `hz`: A4 = 440 Hz = 69.
#[must_use]
pub fn hz_to_midi_float(hz: f64) -> f64 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

/// The note `hz` sounds, and how far off it is; `None` for no pitch.
#[must_use]
pub fn hz_to_note(hz: f64) -> Option<NearestNote> {
    if !hz.is_finite() || hz <= 0.0 {
        return None;
    }
    let midi_float = hz_to_midi_float(hz);
    let midi = midi_float.round();
    let cents = ((midi_float - midi) * 100.0).round() as i32;
    let midi = midi as i32;
    Some(NearestNote { name: pitch_class_name(midi), octave: octave(midi), cents, midi })
}

/// A sample's analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// Peak of each of 128 slices, 6 decimals.
    pub envelope: Vec<f64>,
    pub duration_seconds: f64,
    pub peak_linear: f64,
    /// dB, 3 decimals; -∞ for silence.
    pub peak_db: f64,
    pub rms_linear: f64,
    pub rms_db: f64,
    pub fundamental_hz: Option<f64>,
    pub pitch_confidence: f64,
    pub note: Option<NearestNote>,
}

/// The sample in mono (the mean of its sides), in `f32`.
fn mono(buffer: &SampleBuffer) -> Vec<f32> {
    match buffer.right() {
        None => buffer.left().to_vec(),
        Some(right) => buffer.left().iter().zip(right).map(|(l, r)| (l + r) * 0.5).collect(),
    }
}

/// `value` in dB to 3 decimals; minus infinity for silence.
fn to_db(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 { f64::NEG_INFINITY } else { round_to(gain_to_db(value), 3) }
}

/// The loudest `target`-sample frame (zero-padded
/// when the sample is shorter).
fn analysis_frame(samples: &[f32], target: usize) -> Vec<f32> {
    let size = target.min(samples.len()).next_power_of_two().max(32);
    if samples.len() <= size {
        let mut frame = vec![0.0; size];
        frame[..samples.len()].copy_from_slice(samples);
        return frame;
    }
    let hop = (size / 4).max(1);
    let (mut best_offset, mut best_energy) = (0, -1.0);
    let mut offset = 0;
    while offset + size <= samples.len() {
        let energy: f64 = samples[offset..offset + size].iter().map(|&s| f64::from(s) * f64::from(s)).sum();
        if energy > best_energy {
            best_energy = energy;
            best_offset = offset;
        }
        offset += hop;
    }
    samples[best_offset..best_offset + size].to_vec()
}

/// The lag of the best normalized autocorrelation
/// (the first strong peak near it), as a frequency, with its confidence.
fn fundamental(frame: &[f32], sample_rate: f64) -> (Option<f64>, f64) {
    let mean = frame.iter().map(|&v| f64::from(v)).sum::<f64>() / frame.len() as f64;
    let normalized: Vec<f64> = frame.iter().map(|&v| f64::from(v) - mean).collect();
    let max_lag = (normalized.len() - 1).min((sample_rate / MIN_FUNDAMENTAL_HZ).floor() as usize);
    let min_lag = ((sample_rate / MAX_FUNDAMENTAL_HZ).floor() as usize).max(1);
    let energy: f64 = normalized.iter().map(|v| v * v).sum();
    if energy == 0.0 || max_lag <= min_lag {
        return (None, 0.0);
    }
    let (mut best_lag, mut best) = (0usize, 0.0f64);
    let mut correlations = vec![0.0f64; max_lag + 1];
    for lag in min_lag..=max_lag {
        let (mut num, mut energy_a, mut energy_b) = (0.0, 0.0, 0.0);
        for (&a, &b) in normalized.iter().zip(&normalized[lag..]) {
            num += a * b;
            energy_a += a * a;
            energy_b += b * b;
        }
        let denominator = (energy_a * energy_b).sqrt();
        let correlation = if denominator > 0.0 { num / denominator } else { 0.0 };
        correlations[lag] = correlation;
        if correlation > best {
            best = correlation;
            best_lag = lag;
        }
    }
    if best_lag == 0 || best < MIN_CORRELATION {
        return (None, round_to(best.max(0.0), 4));
    }
    let threshold = (best * NEAR_BEST).max(MIN_PEAK_CORRELATION);
    for lag in min_lag + 1..max_lag {
        let c = correlations[lag];
        if c >= threshold && c >= correlations[lag - 1] && c >= correlations[lag + 1] {
            best_lag = lag;
            best = c;
            break;
        }
    }
    (Some(round_to(sample_rate / best_lag as f64, 3)), round_to(best.clamp(0.0, 1.0), 4))
}

/// The size of the frame a sample's brightness is measured on.
const BRIGHTNESS_FRAME: usize = 4096;
/// The part of its energy a sample has given when it is over for the ear.
const HEARD_ENERGY: f64 = 0.99;

/// What tells the samples of one instrument apart at first hearing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundTraits {
    /// The mean frequency of its loudest moment, weighted by amplitude: low
    /// for a soft sound, high for a hard one.
    pub brightness_hz: f64,
    /// How long it is heard, whatever silence its file ends with.
    pub heard_seconds: f64,
}

/// The traits of `buffer`; both 0 for silence.
#[must_use]
pub fn sound_traits(buffer: &SampleBuffer) -> SoundTraits {
    let samples = mono(buffer);
    let rate = f64::from(buffer.sample_rate());
    SoundTraits { brightness_hz: brightness_hz(&samples, rate), heard_seconds: heard_count(&samples) as f64 / rate }
}

/// How many of `samples` hold [`HEARD_ENERGY`] of their energy.
fn heard_count(samples: &[f32]) -> usize {
    let energy = |s: &f32| f64::from(*s) * f64::from(*s);
    let heard = samples.iter().map(energy).sum::<f64>() * HEARD_ENERGY;
    let mut sum = 0.0;
    samples
        .iter()
        .take_while(|s| {
            let is_heard = sum < heard;
            sum += energy(s);
            is_heard
        })
        .count()
}

/// The amplitude-weighted mean frequency of the loudest frame of `samples`.
fn brightness_hz(samples: &[f32], sample_rate: f64) -> f64 {
    let frame = analysis_frame(samples, BRIGHTNESS_FRAME);
    // Faded out, so that where the frame is cut sounds like nothing; its
    // start is kept: it is the attack, which makes a sound hard.
    let fade = |i: usize| (std::f64::consts::FRAC_PI_2 * i as f64 / frame.len() as f64).cos().powi(2);
    let mut re: Vec<f64> = frame.iter().enumerate().map(|(i, &s)| f64::from(s) * fade(i)).collect();
    let mut im = vec![0.0; re.len()];
    fft(&mut re, &mut im);
    let bin_hz = sample_rate / re.len() as f64;
    let half = re.len() / 2;
    let (mut weighted, mut total) = (0.0, 0.0);
    for (bin, (re, im)) in re.iter().zip(&im).take(half).enumerate().skip(1) {
        let amplitude = re.hypot(*im);
        weighted += amplitude * bin as f64 * bin_hz;
        total += amplitude;
    }
    if total > 0.0 { weighted / total } else { 0.0 }
}

/// The peak of `samples`, linear.
fn peak(samples: &[f32]) -> f64 {
    samples.iter().fold(0.0f64, |m, &s| m.max(f64::from(s.abs())))
}

/// Analyse `buffer`.
#[must_use]
pub fn analyze(buffer: &SampleBuffer) -> Analysis {
    let samples = mono(buffer);
    let rate = f64::from(buffer.sample_rate());
    if samples.is_empty() {
        return Analysis {
            envelope: Vec::new(),
            duration_seconds: 0.0,
            peak_linear: 0.0,
            peak_db: f64::NEG_INFINITY,
            rms_linear: 0.0,
            rms_db: f64::NEG_INFINITY,
            fundamental_hz: None,
            pitch_confidence: 0.0,
            note: None,
        };
    }
    let len = samples.len();
    let points = ENVELOPE_POINTS.min(len);
    let envelope = (0..points)
        .map(|p| {
            let (start, end) = (p * len / points, ((p + 1) * len / points).min(len));
            let peak = samples[start..end].iter().fold(0.0f32, |m, s| m.max(s.abs()));
            round_to(f64::from(peak), 6)
        })
        .collect();
    let peak_linear = peak(&samples);
    let squares: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    let rms_linear = (squares / len as f64).sqrt();
    let (fundamental_hz, pitch_confidence) = fundamental(&analysis_frame(&samples, PITCH_FRAME), rate);
    Analysis {
        envelope,
        duration_seconds: len as f64 / rate,
        peak_linear,
        peak_db: to_db(peak_linear),
        rms_linear,
        rms_db: to_db(rms_linear),
        fundamental_hz,
        pitch_confidence,
        note: fundamental_hz.and_then(hz_to_note),
    }
}

/// The sample scaled to the peak of a kit's samples ([`KIT_PEAK_DB`]);
/// `None` when silent.
#[must_use]
pub fn normalized(buffer: &SampleBuffer) -> Option<SampleBuffer> {
    // The louder channel: each plays by itself, and their mix may cancel out.
    let peak_linear = peak(buffer.left()).max(buffer.right().map_or(0.0, peak));
    if peak_linear <= 0.0 {
        return None;
    }
    let gain = db_to_gain(KIT_PEAK_DB) / peak_linear;
    let scale = |channel: &[f32]| channel.iter().map(|&s| (f64::from(s) * gain) as f32).collect::<Vec<f32>>();
    Some(SampleBuffer::from_channels(scale(buffer.left()), buffer.right().map(scale), buffer.sample_rate()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes() {
        assert_eq!(hz_to_note(440.0).unwrap().to_string(), "A4 0ct");
        assert_eq!(hz_to_note(261.63).unwrap().to_string(), "C4 0ct");
        assert_eq!(hz_to_note(450.0).unwrap().to_string(), "A4 +39ct");
        assert_eq!(hz_to_note(0.0), None);
    }

    #[test]
    fn a_high_sound_is_bright_and_its_silence_is_not_heard() {
        let sine = |hz: f64, silence: usize| {
            let wave = (0..4410).map(|i| (std::f64::consts::TAU * hz * f64::from(i) / 44_100.0).sin() as f32);
            sound_traits(&SampleBuffer::mono(wave.chain(std::iter::repeat_n(0.0, silence)).collect(), 44_100))
        };
        let (low, high, long) = (sine(200.0, 0), sine(4000.0, 0), sine(200.0, 44_100));
        assert!(low.brightness_hz < high.brightness_hz / 4.0, "{low:?} {high:?}");
        assert!((high.brightness_hz / 4000.0 - 1.0).abs() < 0.1, "about its own frequency: {high:?}");
        assert!((low.heard_seconds - 0.1).abs() < 0.005, "{low:?}");
        assert!((long.heard_seconds - low.heard_seconds).abs() < 1e-9, "{long:?}");
        let silence = sound_traits(&SampleBuffer::mono(vec![0.0; 100], 44_100));
        assert_eq!(silence, SoundTraits { brightness_hz: 0.0, heard_seconds: 0.0 });
    }

    #[test]
    fn sine_is_found() {
        let rate = 44_100;
        let samples: Vec<f32> = (0..8000)
            .map(|i| (std::f64::consts::TAU * 220.0 * f64::from(i) / f64::from(rate)).sin() as f32 * 0.5)
            .collect();
        let analysis = analyze(&SampleBuffer::mono(samples, rate));
        assert_eq!(analysis.note.unwrap().name, "A");
        assert!((analysis.peak_db + 6.02).abs() < 0.01);
        assert_eq!(analysis.envelope.len(), 128);
        let louder = normalized(&SampleBuffer::mono(vec![0.25, -0.5], 8000)).unwrap();
        let peak = db_to_gain(KIT_PEAK_DB) as f32;
        assert!((louder.left()[1] + peak).abs() < 1e-6 && (louder.left()[0] - peak / 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_stereo_sample_is_normalized_to_its_louder_channel() {
        // Their mix cancels out: 0.05 at most, then nothing at all.
        for right in [-0.9, -1.0] {
            let buffer = SampleBuffer::from_channels(vec![0.0, 1.0], Some(vec![0.0, right]), 8000);
            let louder = normalized(&buffer).unwrap();
            let peak = db_to_gain(KIT_PEAK_DB) as f32;
            assert!((louder.left()[1] - peak).abs() < 1e-6 && (louder.right().unwrap()[1] - right * peak).abs() < 1e-6);
        }
    }
}
