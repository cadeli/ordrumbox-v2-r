//! How loud a synth preset plays against a kit sample: one note of each,
//! through the voice the app plays it with, measured as the energy over the
//! same window. A drum hit and a held note of the same peak differ by far in
//! energy; this is what a mix hears.

use ordrumbox_core::instruments::catalog;
use ordrumbox_core::json::Value;
use ordrumbox_core::note::DEFAULT_VELOCITY;
use ordrumbox_dsp::{SampleBuffer, SampleVoice, VoiceStart};
use ordrumbox_engine::KitSample;
use ordrumbox_engine::engine::QUANTUM;

use crate::render::{NoteSettings, render_note};

/// The window the energy is measured over, seconds: a beat at 120 BPM.
pub const WINDOW_SECONDS: f64 = 0.5;
/// How long the note is held, seconds: two steps at 120 BPM, as a bass or a
/// lead of the demos holds it.
pub const GATE_SECONDS: f64 = 0.25;
/// The rate a sample voice is rendered at.
const SAMPLE_VOICE_RATE: u32 = 48_000;

/// The energy of `buffer` over its first `window_seconds`, both channels, dB
/// (mean square, as an RMS level over the window; silence past its end).
#[must_use]
pub fn energy_db(buffer: &SampleBuffer, window_seconds: f64) -> f64 {
    let frames = (window_seconds * f64::from(buffer.sample_rate)).round().max(1.0) as usize;
    let squares = |channel: &[f32]| channel.iter().take(frames).map(|s| f64::from(*s).powi(2)).sum::<f64>();
    let right = buffer.right.as_deref().unwrap_or(&buffer.left);
    let mean = (squares(&buffer.left) + squares(right)) / (2.0 * frames as f64);
    10.0 * mean.max(f64::MIN_POSITIVE).log10()
}

/// The energy of a note of `preset` at the default velocity, held [`GATE_SECONDS`].
pub fn preset_energy_db(preset: &Value) -> Result<f64, String> {
    let settings = NoteSettings { gate_seconds: Some(GATE_SECONDS), ..NoteSettings::default() };
    Ok(energy_db(&render_note(preset, &settings)?, WINDOW_SECONDS))
}

/// The energy of a note of kit sample `sample`, whose sound is `buffer`, at
/// the default velocity and its gain trim, held [`GATE_SECONDS`].
#[must_use]
pub fn sample_energy_db(sample: &KitSample, buffer: &SampleBuffer) -> f64 {
    let frames = (WINDOW_SECONDS * f64::from(SAMPLE_VOICE_RATE)).round() as usize;
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    let mut voice = SampleVoice::default();
    let start = VoiceStart {
        sample: 0,
        track: 0,
        ratio: 1.0,
        peak: (DEFAULT_VELOCITY * sample.gain()) as f32,
        decay: (sample.decay_ms() / 1000.0) as f32,
        pan: 0.0,
        delay: 0,
        length: GATE_SECONDS as f32,
        shape: sample.shape(),
    };
    voice.start(&start, buffer, SAMPLE_VOICE_RATE as f32, 1);
    for (l, r) in left.chunks_mut(QUANTUM).zip(right.chunks_mut(QUANTUM)) {
        voice.render(buffer, l, r);
    }
    energy_db(&SampleBuffer { left, right: Some(right), sample_rate: SAMPLE_VOICE_RATE }, WINDOW_SECONDS)
}

/// Whether `instrument` (a key of the catalog: `BASS`, `SYNTHLEAD`…) plays
/// notes rather than hits.
#[must_use]
pub fn is_melodic(instrument: &str) -> bool {
    catalog().by_exact_id(instrument).is_some_and(|i| i.melodic)
}
