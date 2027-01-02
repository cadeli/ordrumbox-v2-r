
use std::f64::consts::TAU;

use super::patch::{MATRIX_SIZE, MatrixRoute, MatrixTarget, SynthBypass};
use super::*;
use crate::slope::FilterSlope;
use ordrumbox_test_support::peak;

/// The left side of `frames` frames of `voice` from the start of the clock.
fn render(voice: &mut SynthVoice, frames: usize) -> Vec<f32> {
    render_from(voice, 0, frames)
}

/// The left side of `frames` frames of `voice` from clock frame `first_frame`.
fn render_from(voice: &mut SynthVoice, first_frame: u64, frames: usize) -> Vec<f32> {
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    voice.render(48_000.0, first_frame, &[], &mut l, &mut r);
    l
}

/// No filter and no amplitude envelope: the oscillators as they are.
fn raw_bypass() -> SynthBypass {
    SynthBypass { filter: true, env: true, ..SynthBypass::default() }
}

#[test]
fn a_value_not_a_number_takes_the_low_bound() {
    assert_eq!([f64::NAN, -1.0, 0.5, 7.0].map(|x| within(x, 0.0, 1.0)), [0.0, 0.0, 0.5, 1.0]);
}

#[test]
fn note_starts_on_time_and_ends_after_its_release() {
    let mut voice = SynthVoice::default();
    let patch = SynthPatch { volume: 1.0, ..SynthPatch::default() };
    voice.start(&patch, 3, 100.0 / 48_000.0, 7);
    voice.release_at(0.05);
    assert!(voice.is_active() && voice.track() == 3 && voice.serial() == 7);
    let out = render(&mut voice, 48_000 / 4);
    assert!(out[..100].iter().all(|&s| s == 0.0));
    assert!(out[100..2400].iter().any(|s| s.abs() > 0.01));
    // Release 0.1 s from 0.05 s: silent from 0.15 s.
    assert!(out[7300..].iter().all(|&s| s == 0.0));
    assert!(!voice.is_active());
}

#[test]
fn a_hold_keeps_the_peak_before_the_decay() {
    let envelope = Adsr { attack: 0.003, decay: 0.1, sustain: 0.0, release: 0.01 };
    let bypass = SynthBypass { filter: true, ..SynthBypass::default() };
    // The peaks of a note over 10 ms from 3 ms, then from 23 ms.
    let peaks = |hold_seconds: f64| {
        let patch = SynthPatch { envelope, hold_seconds, bypass, ..SynthPatch::default() };
        let mut voice = SynthVoice::default();
        voice.start(&patch, 0, 0.0, 1);
        let out = render(&mut voice, 7_200);
        (peak(&out[144..624]), peak(&out[1_104..1_584]), peak(&out[6_200..]))
    };
    let (plain, held) = (peaks(0.0), peaks(0.03));
    assert!(held.1 > 0.99 * held.0, "held at its peak: {held:?}");
    assert!(plain.1 < 0.6 * held.1, "without one, already falling: {plain:?}");
    assert!(held.2 < 0.01 * held.0, "then it falls: {held:?}");
}

#[test]
fn a_direct_noise_ignores_the_filters_and_the_drive() {
    let noise = |is_noise_direct: bool, filter_freq: f64, drive: f64| {
        let patch = SynthPatch {
            noise_mix: 1.0,
            noise_filter_type: FilterMode::Highpass,
            is_noise_direct,
            filter_freq,
            drive,
            ..SynthPatch::default()
        };
        let mut voice = SynthVoice::default();
        voice.start(&patch, 0, 0.0, 1);
        render(&mut voice, 4_800)
    };
    assert_eq!(noise(true, 100.0, 1.0), noise(true, 20_000.0, 0.0));
    assert!(peak(&noise(false, 100.0, 0.0)) < 0.1 * peak(&noise(true, 100.0, 0.0)), "through the filter, it is cut");
}

#[test]
fn a_release_at_time_zero_is_taken() {
    let mut voice = SynthVoice::default();
    let patch = SynthPatch { volume: 1.0, ..SynthPatch::default() };
    voice.start(&patch, 0, 0.0, 1);
    voice.release_at(0.0);
    assert!(!voice.is_held(0.0));
    // Released at once: silent once the release (0.1 s) is over.
    let out = render(&mut voice, 48_000 / 4);
    assert!(out[5_000..].iter().all(|&s| s == 0.0));
    assert!(!voice.is_active());
}

/// A held note of `patch` at 100 Hz, with no filter and no envelope, from
/// its start. Oscillators not set are silent.
fn held(patch: SynthPatch, frames: usize) -> Vec<f32> {
    let mut voice = SynthVoice::default();
    let bypass = SynthBypass { filter: true, env: true, ..patch.bypass };
    let base = SynthPatch { osc_freq: [100.0; 3], volume: 1.0, bypass, ..patch };
    voice.start(&base, 0, 0.0, 1);
    render(&mut voice, frames)
}

/// Strength of `freq` in `signal` at 48 kHz.
fn tone_level(signal: &[f32], freq: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &x) in signal.iter().enumerate() {
        let phase = TAU * freq * i as f64 / 48_000.0;
        re += f64::from(x) * phase.cos();
        im += f64::from(x) * phase.sin();
    }
    (re * re + im * im).sqrt() / signal.len() as f64
}

/// Rising zero crossings of `signal`.
fn cycles(signal: &[f32]) -> usize {
    signal.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count()
}

#[test]
fn the_pitch_envelope_starts_off_the_note_and_falls_back_to_it() {
    let swept = |amount: f64| {
        let pitch_env = super::patch::PitchEnv { amount, decay: 0.05 };
        held(SynthPatch { osc_gain: [1.0, 0.0, 0.0], pitch_env, ..SynthPatch::default() }, 24_000)
    };
    let (up, down, plain) = (swept(24.0), swept(-12.0), swept(0.0));
    // The first cycle ends after 480 samples at 100 Hz, sooner from above, later from below.
    let first_cycle = |out: &[f32]| out.windows(2).position(|pair| pair[0] < 0.0 && pair[1] >= 0.0);
    let (up_end, down_end) = (first_cycle(&up).unwrap(), first_cycle(&down).unwrap());
    assert!(up_end < 200 && down_end > 600 && first_cycle(&plain) == Some(479), "{up_end} {down_end}");
    // Back on the note: 20 cycles in the last 0.2 s, one more or less by where its phase stands.
    assert!(cycles(&up[14_400..]).abs_diff(cycles(&plain[14_400..])) <= 1);
}

#[test]
fn a_bypassed_pitch_envelope_ignores_the_matrix() {
    let route = MatrixRoute { source: MatrixSource::Velocity, target: MatrixTarget::PitchEnvAmount, amount: 1.0 };
    let pitch_env = super::patch::PitchEnv { amount: 0.0, decay: 0.05 };
    let patch = SynthPatch { velocity: 1.0, pitch_env, ..routed(route) };
    let plain = held(SynthPatch { matrix: [MatrixRoute::default(); MATRIX_SIZE], ..patch }, 4_800);
    assert_ne!(held(patch, 4_800), plain, "the route sweeps the pitch");
    let bypass = SynthBypass { pitch_env: true, ..SynthBypass::default() };
    assert_eq!(held(SynthPatch { bypass, ..patch }, 4_800), plain);
    // Nor its own amount: the patch keeps it for when it is switched back on.
    let own = super::patch::PitchEnv { amount: 12.0, ..pitch_env };
    assert_eq!(held(SynthPatch { bypass, pitch_env: own, ..patch }, 4_800), plain);
}

/// Oscillator 2 alone, a sawtooth 17 semitones above oscillator 1 (100 Hz).
fn osc2_saw(is_osc2_synced: bool, unison_count: usize) -> Vec<f32> {
    let patch = SynthPatch {
        osc_gain: [0.0, 1.0, 0.0],
        osc_wave: [Wave::Sine, Wave::Sawtooth, Wave::Sine],
        osc_detune: [0.0, 1700.0, 0.0],
        is_osc2_synced,
        unison_count,
        unison_detune: 20.0,
        ..SynthPatch::default()
    };
    held(patch, 4800)
}

#[test]
fn a_synced_oscillator_2_repeats_with_oscillator_1() {
    // One cycle of oscillator 1 at 100 Hz is 480 samples.
    let largest_gap =
        |out: &[f32]| out[480..4320].iter().zip(&out[960..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(largest_gap(&osc2_saw(true, 1)) < 0.05, "{}", largest_gap(&osc2_saw(true, 1)));
    assert!(largest_gap(&osc2_saw(false, 1)) > 0.5);
    let layered = osc2_saw(true, 4);
    assert!(layered.iter().all(|s| s.is_finite()) && layered.iter().any(|s| s.abs() > 0.1));
}

#[test]
fn ring_modulation_leaves_the_sum_and_difference() {
    let ring_of = |ring: f64| {
        let patch = SynthPatch {
            osc_gain: [0.0, 1.0, 0.0],
            // Oscillator 2 at 300 Hz.
            osc_detune: [0.0, 1200.0 * 3.0_f64.log2(), 0.0],
            ring,
            ..SynthPatch::default()
        };
        let out = held(patch, 48_000);
        [200.0, 300.0, 400.0].map(|freq| tone_level(&out, freq))
    };
    let (plain, ringed) = (ring_of(0.0), ring_of(1.0));
    assert!(plain[1] > 0.3 && plain[0] < 0.01, "{plain:?}");
    // sin(a) sin(b) = (cos(a - b) - cos(a + b)) / 2.
    assert!(ringed[1] < 0.01 && ringed[0] > 0.08 && ringed[2] > 0.08, "{ringed:?}");
}

#[test]
fn a_24_db_lowpass_falls_12_db_per_octave_faster() {
    let saw = |filter_slope: FilterSlope| {
        let mut voice = SynthVoice::default();
        let patch = SynthPatch {
            osc_freq: [100.0; 3],
            osc_gain: [1.0, 0.0, 0.0],
            osc_wave: [Wave::Sawtooth; 3],
            filter_freq: 1_000.0,
            filter_slope,
            volume: 1.0,
            bypass: SynthBypass { env: true, ..SynthBypass::default() },
            ..SynthPatch::default()
        };
        voice.start(&patch, 0, 0.0, 1);
        let out = render(&mut voice, 48_000);
        [2_000.0, 4_000.0].map(|f| 20.0 * tone_level(&out[24_000..], f).log10())
    };
    let (one, two) = (saw(FilterSlope::Db12), saw(FilterSlope::Db24));
    let extra = (one[1] - two[1]) - (one[0] - two[0]);
    assert!((extra - 12.0).abs() < 2.0, "{one:?} {two:?}");
}

#[test]
fn an_oscillator_switched_off_is_not_heard_and_modulates_nothing() {
    let fm = SynthPatch { osc_gain: [1.0, 0.0, 0.0], fm_amount: 1.0, ..SynthPatch::default() };
    let plain = held(SynthPatch { fm_amount: 0.0, ..fm }, 4_800);
    assert_ne!(held(fm, 4_800), plain, "silent, oscillator 2 modulates");
    let off = SynthBypass { osc: [false, true, false], ..SynthBypass::default() };
    assert_eq!(held(SynthPatch { bypass: off, ..fm }, 4_800), plain);
    assert_eq!(
        held(SynthPatch { osc_gain: [1.0; 3], bypass: off, ..fm }, 4_800),
        held(SynthPatch { osc_gain: [1.0, 0.0, 1.0], fm_amount: 0.0, ..fm }, 4_800)
    );
    let first_off = SynthBypass { osc: [true, false, false], ..SynthBypass::default() };
    let sub = SynthPatch { osc_gain: [1.0, 0.0, 0.0], sub_gain: 1.0, bypass: first_off, ..SynthPatch::default() };
    assert!(held(sub, 4_800).iter().all(|s| *s == 0.0), "oscillator 1 takes its sub-oscillator with it");
}

#[test]
fn the_sub_sounds_an_octave_below_with_no_dc() {
    let out = held(SynthPatch { osc_gain: [0.0; 3], sub_gain: 1.0, ..SynthPatch::default() }, 48_000);
    let dc = out.iter().map(|&x| f64::from(x)).sum::<f64>() / out.len() as f64;
    assert!(dc.abs() < 1e-3, "{dc}");
    assert!(tone_level(&out, 50.0) > 100.0 * tone_level(&out, 100.0));
}

#[test]
fn the_sub_plays_its_wave_an_octave_below() {
    let sub = |sub_wave| {
        let out = held(SynthPatch { osc_gain: [0.0; 3], sub_gain: 1.0, sub_wave, ..SynthPatch::default() }, 48_000);
        [50.0, 100.0, 150.0].map(|f| tone_level(&out, f))
    };
    let [sine, triangle, square] = [Wave::Sine, Wave::Triangle, Wave::Square].map(sub);
    for [fundamental, second, third] in [sine, triangle, square] {
        assert!(fundamental > 100.0 * second, "odd partials only");
        assert!(fundamental > third, "the octave below the oscillator");
    }
    assert!(sine[2] < 0.01 * sine[0], "{sine:?}");
    // The square's third partial is a third of its fundamental, the triangle's a ninth.
    assert!(square[2] > 0.25 * square[0], "{square:?}");
    assert!(triangle[2] > 0.08 * triangle[0] && triangle[2] < 0.15 * triangle[0], "{triangle:?}");
}

#[test]
fn fm_keeps_the_pitch_and_follows_the_note() {
    // The carrier goes well below zero on every cycle of its modulator.
    let spectrum = |freq: f64| {
        let mut voice = SynthVoice::default();
        let bypass = raw_bypass();
        let patch = SynthPatch {
            osc_freq: [freq, freq * 2.0, freq],
            osc_gain: [1.0, 0.0, 0.0],
            fm_amount: 1.0,
            bypass,
            ..SynthPatch::default()
        };
        voice.start(&patch, 0, 0.0, 1);
        let out = render(&mut voice, 48_000);
        [1.0, 1.5, 3.0, 5.0].map(|k| tone_level(&out, freq * k))
    };
    let (low, high) = (spectrum(200.0), spectrum(400.0));
    // Only odd multiples of the note: sidebands at the carrier ± 2n × the note.
    assert!(low[0] > 50.0 * low[1], "{low:?}");
    for (a, b) in low.iter().zip(&high) {
        assert!((a - b).abs() < 0.03, "{low:?} {high:?}");
    }
}

#[test]
fn each_note_has_its_own_noise_and_replays_it() {
    let note = |serial: u64| {
        let mut voice = SynthVoice::default();
        let patch = SynthPatch { noise_mix: 1.0, ..SynthPatch::default() };
        voice.start(&patch, 0, 0.0, serial);
        render(&mut voice, 2048)
    };
    assert_eq!(note(3), note(3));
    assert_ne!(note(3), note(4));
}

/// A patch of one oscillator with `route` in the matrix.
fn routed(route: MatrixRoute) -> SynthPatch {
    let mut matrix = [MatrixRoute::default(); MATRIX_SIZE];
    matrix[3] = route;
    SynthPatch { osc_gain: [1.0, 0.0, 0.0], matrix, ..SynthPatch::default() }
}

#[test]
fn an_empty_matrix_changes_nothing() {
    let plain = SynthPatch { osc_gain: [1.0, 0.0, 0.0], ..SynthPatch::default() };
    let silent_routes = routed(MatrixRoute { source: MatrixSource::Lfo1, target: MatrixTarget::Volume, amount: 0.0 });
    assert_eq!(held(plain, 2_000), held(silent_routes, 2_000));
}

#[test]
fn a_noise_turned_off_leaves_the_oscillators_whole() {
    let noise_off = SynthBypass { noise: true, ..SynthBypass::default() };
    let tone = |noise_mix| {
        held(SynthPatch { osc_gain: [1.0, 0.0, 0.0], noise_mix, bypass: noise_off, ..SynthPatch::default() }, 2_000)
    };
    assert_eq!(tone(0.5), tone(0.0));
}

#[test]
fn the_matrix_raises_the_noise_and_lowers_the_oscillators() {
    let all_noise =
        held(SynthPatch { osc_gain: [1.0, 0.0, 0.0], noise_mix: 1.0, velocity: 1.0, ..SynthPatch::default() }, 2_000);
    let route = MatrixRoute { source: MatrixSource::Velocity, target: MatrixTarget::NoiseMix, amount: 1.0 };
    let routed_noise = held(SynthPatch { noise_mix: 0.0, velocity: 1.0, ..routed(route) }, 2_000);
    assert_eq!(routed_noise, all_noise);
}

#[test]
fn velocity_through_the_matrix_sets_the_volume() {
    let route = |velocity| {
        let patch = routed(MatrixRoute { source: MatrixSource::Velocity, target: MatrixTarget::Volume, amount: -1.0 });
        // The volume of 1 falls to 1 - velocity.
        peak(&held(SynthPatch { velocity, ..patch }, 2_000))
    };
    assert!(route(0.0) > 0.4, "no velocity leaves the volume");
    assert!(route(0.9) < route(0.0) * 0.2, "a high velocity takes it down");
}

#[test]
fn a_negative_amount_inverts_the_source() {
    let at = |amount| {
        let patch = routed(MatrixRoute { source: MatrixSource::Key, target: MatrixTarget::Osc1Detune, amount });
        let mut voice = SynthVoice::default();
        voice.start(&SynthPatch { note_key: 1.0, ..patch }, 0, 0.0, 1);
        render(&mut voice, 4_800)
    };
    // 100 cents either way from 440 Hz: the two renders cannot be the same.
    assert_ne!(at(1.0), at(-1.0));
}

#[test]
fn the_modulation_envelope_is_read_without_a_target() {
    let patch = routed(MatrixRoute { source: MatrixSource::ModEnvelope, target: MatrixTarget::Volume, amount: -1.0 });
    let patch = SynthPatch { mod_envelope: Adsr { attack: 0.0, decay: 0.0, sustain: 1.0, release: 0.1 }, ..patch };
    // The envelope sits at 1 and the volume goes to 0, once the first sample has set it.
    let out = held(patch, 2_000);
    assert!(peak(&out[10..]) < 1e-3, "{}", peak(&out[10..]));
}

/// The console noise of `mode` at `rate` Hz, 48 kHz, `count` samples.
fn console_noise(mode: NoiseMode, rate: f64, count: usize) -> Vec<f64> {
    let patch = SynthPatch { noise_mode: mode, noise_rate: rate, ..SynthPatch::default() };
    let block = Block::new(&patch, 48_000.0, &[]);
    let mods = Mods::default();
    let mut voice = SynthVoice::default();
    (0..count).map(|_| voice.noise_source(&patch, &block, &mods)).collect()
}

#[test]
fn the_short_noise_loops_after_93_steps_and_the_long_one_does_not() {
    let short = console_noise(NoiseMode::Short, 48_000.0, 400);
    assert!(short.iter().all(|x| x.abs() == 1.0));
    assert!((0..300).all(|i| short[i] == short[i + 93]));
    let long = console_noise(NoiseMode::Long, 48_000.0, 400);
    assert!((0..300).any(|i| long[i] != long[i + 93]));
}

#[test]
fn an_lfo_sweeps_the_pulse_width_and_the_noise_clock() {
    let lfo = SynthLfo::free(Wave::Square, 2.0);
    let route = MatrixRoute { source: MatrixSource::Lfo1, target: MatrixTarget::Osc1Width, amount: 1.0 };
    let base = SynthPatch { osc_gain: [1.0, 0.0, 0.0], osc_wave: [Wave::Square; 3], ..SynthPatch::default() };
    // Share of the samples above zero: the width follows a square LFO: its floor, then its ceiling.
    let high = |out: &[f32]| out.iter().filter(|x| **x > 0.0).count() as f64 / out.len() as f64;
    let swept = held(SynthPatch { lfo1: lfo, matrix: [route; MATRIX_SIZE], ..base }, 24_000);
    // The LFO reads a quarter cycle late: low for the first 6000 samples, then high for 12000.
    assert!(high(&swept[..5000]) < 0.05, "{}", high(&swept[..5000]));
    assert!(high(&swept[8000..16_000]) > 0.9, "{}", high(&swept[8000..16_000]));
    assert!((high(&held(base, 24_000)) - 0.5).abs() < 0.02);
}

/// A sawtooth at 100 Hz through a lowpass at 200 Hz, opened all the way
/// by its envelope at `filter_env`, held for 0.5 s then released: the
/// level of its 2 kHz partial every 50 ms.
fn swept(filter_env: super::patch::FilterEnv, filter_freq: f64) -> Vec<f64> {
    let mut voice = SynthVoice::default();
    let patch = SynthPatch {
        osc_freq: [100.0; 3],
        osc_gain: [1.0, 0.0, 0.0],
        osc_wave: [Wave::Sawtooth; 3],
        filter_freq,
        filter_env_amount: 1.0,
        filter_env,
        volume: 1.0,
        bypass: SynthBypass { env: true, ..SynthBypass::default() },
        ..SynthPatch::default()
    };
    voice.start(&patch, 0, 0.0, 1);
    voice.release_at(0.5);
    let out = render(&mut voice, 48_000);
    out.as_chunks::<2_400>().0.iter().map(|chunk| tone_level(chunk, 2_000.0)).collect()
}

#[test]
fn a_filter_adsr_holds_its_sustain_until_the_release() {
    use super::patch::FilterEnv;
    let adsr = Adsr { attack: 0.001, decay: 0.1, sustain: 0.5, release: 0.1 };
    let held = swept(FilterEnv { adsr: Some(adsr), ..FilterEnv::default() }, 200.0);
    let legacy = swept(FilterEnv::default(), 200.0);
    // Half open from 0.1 s to the release at 0.5 s; the older one is shut by then.
    assert!(held[5] > 10.0 * legacy[5], "{held:?} {legacy:?}");
    assert!((held[4] - held[8]).abs() < 0.1 * held[4], "{held:?}");
    assert!(held[14] < 0.1 * held[8], "closed after its release: {held:?}");
}

#[test]
fn a_filter_envelope_in_octaves_opens_the_low_end_gently() {
    use super::patch::{FilterEnv, FilterEnvCurve};
    // Held at half: 10 kHz from 200 Hz in Hz, 2 kHz in octaves.
    let adsr = Some(Adsr { attack: 0.001, decay: 0.001, sustain: 0.5, release: 0.1 });
    let linear = swept(FilterEnv { adsr, ..FilterEnv::default() }, 200.0);
    let octaves = swept(FilterEnv { adsr, curve: FilterEnvCurve::Octaves, ..FilterEnv::default() }, 200.0);
    assert!(octaves[5] < 0.9 * linear[5], "the 2 kHz partial at the cutoff, not far below it: {octaves:?} {linear:?}");
    assert!(octaves[5] > 0.3 * linear[5], "but well open: {octaves:?} {linear:?}");
    let full = Some(Adsr { attack: 0.001, decay: 0.001, sustain: 1.0, release: 0.1 });
    let [linear, octaves] = [FilterEnvCurve::Linear, FilterEnvCurve::Octaves]
        .map(|curve| swept(FilterEnv { adsr: full, curve, ..FilterEnv::default() }, 200.0));
    assert!((octaves[5] - linear[5]).abs() < 1e-6 * linear[5], "the same top: {octaves:?} {linear:?}");
}

#[test]
fn an_inverted_filter_envelope_closes_the_filter() {
    use super::patch::FilterEnv;
    let adsr = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.1 };
    let closed = swept(FilterEnv { adsr: Some(adsr), is_inverted: true, ..FilterEnv::default() }, 8_000.0);
    // Shut while held, open again once released.
    assert!(closed[5] < 0.05 * closed[14], "{closed:?}");
}

#[test]
fn the_second_filter_follows_the_first() {
    let saw = |filter2| {
        let patch =
            SynthPatch { osc_gain: [1.0, 0.0, 0.0], osc_wave: [Wave::Sawtooth; 3], filter2, ..SynthPatch::default() };
        let out = held(patch, 24_000);
        [200.0, 3_000.0].map(|f| tone_level(&out[12_000..], f))
    };
    let open = saw(None);
    let cut = saw(Some(lowpass_500(Filter2Routing::Serial, 0.5)));
    assert!((cut[0] - open[0]).abs() < 0.2 * open[0], "{open:?} {cut:?}");
    assert!(cut[1] < 0.05 * open[1], "{open:?} {cut:?}");
}

/// A second filter: a lowpass at 500 Hz, `routing` with the first at `balance`.
fn lowpass_500(routing: Filter2Routing, balance: f64) -> patch::Filter2 {
    patch::Filter2 { mode: FilterMode::Lowpass, freq: 500.0, q: 0.7, routing, balance }
}

#[test]
fn the_second_filter_in_parallel_is_mixed_with_the_first_at_the_balance() {
    // The first filter is bypassed: in parallel, its side is the dry sound.
    let saw = |balance| {
        let patch = SynthPatch {
            osc_gain: [1.0, 0.0, 0.0],
            osc_wave: [Wave::Sawtooth; 3],
            filter2: Some(lowpass_500(Filter2Routing::Parallel, balance)),
            ..SynthPatch::default()
        };
        let out = held(patch, 24_000);
        [200.0, 3_000.0].map(|f| tone_level(&out[12_000..], f))
    };
    let [first, both, second] = [saw(0.0), saw(0.5), saw(1.0)];
    // The first alone: the dry sound; the second alone: the lowpass.
    assert!(second[1] < 0.05 * first[1], "{first:?} {second:?}");
    // Both at full level: the lows of the two add up, the highs of the first stay.
    assert!((both[0] - 2.0 * first[0]).abs() < 0.3 * first[0], "{first:?} {both:?}");
    assert!((both[1] - first[1]).abs() < 0.1 * first[1], "{first:?} {both:?}");
}

#[test]
fn a_second_filter_in_parallel_plays_the_same_on_both_sides() {
    let patch = SynthPatch {
        osc_freq: [100.0; 3],
        osc_gain: [1.0, 0.0, 0.0],
        osc_wave: [Wave::Sawtooth; 3],
        volume: 1.0,
        bypass: raw_bypass(),
        filter2: Some(lowpass_500(Filter2Routing::Parallel, 0.5)),
        ..SynthPatch::default()
    };
    let mut voice = SynthVoice::default();
    voice.start(&patch, 0, 0.0, 1);
    let (mut left, mut right) = (vec![0.0; 2_000], vec![0.0; 2_000]);
    voice.render(48_000.0, 0, &[], &mut left, &mut right);
    assert!(peak(&left) > 0.1);
    assert_eq!(left, right);
}

#[test]
fn a_delayed_lfo_fades_in_and_a_retriggered_one_starts_with_the_note() {
    let route = MatrixRoute { source: MatrixSource::Lfo1, target: MatrixTarget::Volume, amount: -1.0 };
    let base = routed(route);
    let delayed = SynthLfo { delay_seconds: 0.5, ..SynthLfo::free(Wave::Square, 4.0) };
    let out = held(SynthPatch { lfo1: delayed, ..base }, 48_000);
    // How far the level of each 10 ms moves: barely over the first tenth
    // of a second, all the way over the last half.
    let swing = |out: &[f32]| {
        let levels = out.as_chunks::<480>().0.iter().map(|chunk| peak(chunk));
        levels.clone().fold(0.0, f32::max) - levels.fold(f32::MAX, f32::min)
    };
    let (first, last) = (swing(&out[..4_800]), swing(&out[24_000..]));
    assert!(first < 0.25 * last, "{first} {last}");
    // A note starting later hears the same start of the cycle when it restarts.
    let note = |is_retriggered, start: f64| {
        let lfo1 = SynthLfo { is_retriggered, ..SynthLfo::free(Wave::Sine, 3.0) };
        let mut voice = SynthVoice::default();
        let bypass = raw_bypass();
        voice.start(&SynthPatch { osc_freq: [100.0; 3], volume: 1.0, bypass, lfo1, ..base }, 0, start, 1);
        let start_frame = (start * 48_000.0) as usize;
        let out = render(&mut voice, start_frame + 4_800);
        out[start_frame..].to_vec()
    };
    assert_eq!(note(true, 0.0), note(true, 0.25));
    assert_ne!(note(false, 0.0), note(false, 0.25));
}

#[test]
fn a_note_played_over_glides_from_the_pitch_before() {
    let play = |how: Retrigger, glide_seconds: f64| {
        let mut voice = SynthVoice::default();
        let bypass = raw_bypass();
        let low = SynthPatch {
            osc_freq: [100.0; 3],
            osc_gain: [1.0, 0.0, 0.0],
            volume: 1.0,
            bypass,
            glide_seconds,
            ..SynthPatch::default()
        };
        voice.start(&low, 0, 0.0, 1);
        render(&mut voice, 4_800);
        voice.retrigger(&SynthPatch { osc_freq: [400.0; 3], ..low }, 0.1, 2, how);
        let l = render_from(&mut voice, 4_800, 9_600);
        // Cycles in the first and the last 20 ms after the new note.
        (cycles(&l[..960]), cycles(&l[8_640..]))
    };
    let (start, end) = play(Retrigger::Glide, 0.1);
    assert!(start < 5 && end == 8, "glides up to 400 Hz: {start} {end}");
    assert_eq!(play(Retrigger::Legato, 0.1).1, 8);
    let (start, _) = play(Retrigger::Restart, 0.1);
    assert!(start >= 7, "no glide: {start}");
    let (start, _) = play(Retrigger::Glide, 0.0);
    assert!(start >= 7, "no glide time, no glide: {start}");
}

#[test]
fn the_noise_register_holds_its_value_between_two_steps() {
    // A clock at a sixth of the sample rate: each value lasts six samples.
    let slow = console_noise(NoiseMode::Long, 8_000.0, 600);
    assert!(slow[6..].chunks(6).all(|run| run.iter().all(|x| *x == run[0])));
}

#[test]
fn the_matrix_moves_the_noise_clock_by_hertz() {
    let clocked = |noise_rate: f64, amount: f64| {
        let route = MatrixRoute { source: MatrixSource::Velocity, target: MatrixTarget::NoiseRate, amount };
        let mut matrix = [MatrixRoute::default(); MATRIX_SIZE];
        matrix[0] = route;
        let patch = SynthPatch {
            noise_mode: NoiseMode::Long,
            noise_rate,
            noise_mix: 1.0,
            velocity: 1.0,
            matrix,
            ..SynthPatch::default()
        };
        held(patch, 4_800)
    };
    let written = clocked(8_000.0, 0.0);
    assert!(written.iter().any(|x| *x != 0.0));
    assert_eq!(clocked(4_000.0, 0.5), written, "half of 8000 Hz more");
}
