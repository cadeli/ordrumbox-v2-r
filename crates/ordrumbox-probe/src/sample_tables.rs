//! The wavetables made from kit samples: each sample's spectrum, harmonic by
//! harmonic, at eight places along its sound, written as the `data.rs` the
//! synth's wavetable recipes read (`DEVELOPMENT.md`, "Kits").

use ordrumbox_core::midi_keys::C3_KEY;
use ordrumbox_core::midi_keys::semitone_ratio;
use ordrumbox_core::num::db_to_gain;
use ordrumbox_dsp::synth::{SAMPLED_LEVEL_STEP_DB, SampledFrames, SampledLevels};

use crate::fft::power_spectrum;
use crate::measure::{amplitude_db, peak};

/// The tables, in the order of their waves (`Wave::Crash` on): the constant
/// `data.rs` names, and the sample it is made from, under `assets/kits/`.
pub const SOURCES: [(&str, &str); 5] = [
    ("CRASH", "human/Crash.wav"),
    ("COWBELL", "delagrange/cow.wav"),
    ("TOM", "delagrange/tom.wav"),
    ("HI_TOM", "human/HiTom.wav"),
    ("RIDE", "matt/RIDE.wav"),
];
/// The folder of the checkout the tables are written to.
pub const DATA_FOLDER: &str = "crates/ordrumbox-dsp/src/synth/wavetable/recipes";
/// The file of [`DATA_FOLDER`] that holds them.
pub const DATA_FILE: &str = "data.rs";

/// MIDI key of A4, the 440 Hz the pitch is counted from.
const A4_KEY: f64 = 69.0;
const A4_HZ: f64 = 440.0;
/// Periods of [`table_pitch`] a frame is measured over: enough to tell one
/// harmonic from the next.
const WINDOW_PERIODS: f64 = 4.0;
/// Bins of the spectrum the window is padded to.
const FFT_SIZE: usize = 8192;
/// Where a sample's sound ends, under its peak: the frames are spread up to
/// there, not over the silence of its fade-out.
const AUDIBLE_DB: f64 = -40.0;
/// Harmonics written on a line of `data.rs`.
const LINE_LEVELS: usize = 24;

/// The pitch whose harmonics a table is read at: C3, so that a note at C3
/// plays the frequencies of the sample.
#[must_use]
pub fn table_pitch() -> f64 {
    A4_HZ * semitone_ratio(C3_KEY - A4_KEY)
}

/// The frames of `samples`, spread from the start to where the sound falls
/// under [`AUDIBLE_DB`]: each the energy of the band around each harmonic of
/// [`table_pitch`].
#[must_use]
pub fn frames(samples: &[f64], sample_rate: f64) -> SampledFrames {
    let pitch = table_pitch();
    let window = (WINDOW_PERIODS * sample_rate / pitch).round() as usize;
    let threshold = peak(samples) * db_to_gain(AUDIBLE_DB);
    let end = samples.iter().rposition(|x| x.abs() >= threshold).unwrap_or(0);
    let span = end.saturating_sub(window);
    let mut frames: SampledFrames = [[u8::MAX; _]; _];
    let last = frames.len() - 1;
    for (frame, levels) in frames.iter_mut().enumerate() {
        let start = (span * frame / last).min(samples.len());
        let segment = &samples[start..(start + window).min(samples.len())];
        set_levels(levels, &power_spectrum(segment, FFT_SIZE), sample_rate / FFT_SIZE as f64, pitch);
    }
    frames
}

/// Set `levels` to those of each harmonic of `pitch` in `power` (one value a
/// bin of `bin_hz`): the square root of the power from half a harmonic under
/// it to half a harmonic over, in steps under the loudest.
fn set_levels(levels: &mut SampledLevels, power: &[f64], bin_hz: f64, pitch: f64) {
    let amplitudes: Vec<f64> = (1..=levels.len())
        .map(|k| {
            let low = ((k as f64 - 0.5) * pitch / bin_hz).ceil() as usize;
            let high = ((k as f64 + 0.5) * pitch / bin_hz).ceil() as usize;
            power.get(low..high.min(power.len())).map_or(0.0, |band| band.iter().sum::<f64>().sqrt())
        })
        .collect();
    let loudest = amplitudes.iter().copied().fold(0.0, f64::max);
    for (level, amplitude) in levels.iter_mut().zip(amplitudes) {
        let under_db = if loudest > 0.0 { -amplitude_db(amplitude / loudest) } else { f64::INFINITY };
        // `as` saturates: a silent harmonic (infinity) is the last step.
        *level = (under_db / SAMPLED_LEVEL_STEP_DB).round().clamp(0.0, f64::from(u8::MAX)) as u8;
    }
}

/// The text of `data.rs`: one constant a table, named as in [`SOURCES`].
#[must_use]
pub fn to_rust(tables: &[(&str, &str, SampledFrames)]) -> String {
    let mut text = String::from(
        "//! The spectra of the wavetables made from kit samples, written by\n\
         //! `ordrumbox-probe tables --write` (`DEVELOPMENT.md`, \"Kits\"): never edited by hand.\n\n\
         use super::SampledFrames;\n",
    );
    for (name, source, frames) in tables {
        text.push_str(&format!(
            "\n/// `assets/kits/{source}`.\n#[rustfmt::skip]\npub(super) const {name}: SampledFrames = [\n"
        ));
        for frame in frames {
            text.push_str("    [\n");
            for line in frame.chunks(LINE_LEVELS) {
                let values: Vec<String> = line.iter().map(u8::to_string).collect();
                text.push_str(&format!("        {},\n", values.join(", ")));
            }
            text.push_str("    ],\n");
        }
        text.push_str("];\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: f64 = 44_100.0;

    #[test]
    fn the_pitch_is_c3() {
        assert!((table_pitch() - ordrumbox_dsp::C3_HZ).abs() < 1e-9);
    }

    #[test]
    fn a_harmonic_of_the_pitch_lands_on_its_level() {
        let pitch = table_pitch();
        let tone: Vec<f64> = (0..20_000)
            .map(|i| {
                let t = i as f64 / RATE;
                (TAU * 3.0 * pitch * t).sin() + 0.1 * (TAU * 10.0 * pitch * t).sin()
            })
            .collect();
        for frame in &frames(&tone, RATE) {
            assert_eq!(frame[2], 0, "the third harmonic is the loudest");
            // 0.1 is 20 dB under: 40 steps, give or take the window's spread.
            assert!((38..=42).contains(&frame[9]), "{}", frame[9]);
            // Only the window's leak, over 50 dB under.
            assert!(frame[0] > 100, "{}", frame[0]);
        }
    }

    #[test]
    fn the_frames_follow_the_sound_not_its_silence() {
        // A tone, then a long silence: every frame reads the tone.
        let mut samples: Vec<f64> = (0..8000).map(|i| (TAU * table_pitch() * i as f64 / RATE).sin()).collect();
        samples.extend(std::iter::repeat_n(0.0, 80_000));
        assert!(frames(&samples, RATE).iter().all(|frame| frame[0] == 0));
    }

    #[test]
    fn silence_is_the_last_step_everywhere() {
        assert!(frames(&[0.0; 4000], RATE).iter().flatten().all(|level| *level == u8::MAX));
    }

    #[test]
    fn the_text_declares_each_table() {
        let frames: SampledFrames = [[0; _]; _];
        let text = to_rust(&[("CRASH", "human/Crash.wav", frames)]);
        assert!(text.contains("pub(super) const CRASH: SampledFrames = [\n    [\n        0, 0,"));
        assert_eq!(text.matches("    ],\n").count(), frames.len());
    }
}
