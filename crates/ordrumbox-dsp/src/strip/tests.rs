
use std::f64::consts::TAU;

use super::blocks::COMP_MAKEUP_SHARE;
use super::*;

/// The sample rate of the tests.
const RATE: f32 = 48_000.0;

#[test]
fn a_sample_not_finite_leaves_the_echo_the_reverb_and_the_dynamics() {
    let on = StripSettings {
        comp_mix: 1.0,
        comp_threshold_db: -30.0,
        duck_amount: 0.5,
        reverb_mix: 0.5,
        reverb_dispersion: 0.5,
        delay_left_seconds: 0.01,
        delay_right_seconds: 0.01,
        delay_mix: 0.5,
        delay_feedback: 0.9,
        filter_on: 0.0,
        ..StripSettings::default()
    };
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut strip = Strip::new(RATE);
        let mut play = |first: f32| {
            let mut input = vec![0.2; 256];
            input[0] = first;
            let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
            strip.process(&on, Some(&input), &input, &input, &mut l, &mut r);
            l
        };
        play(bad);
        // Long enough for the sample to come out of every line.
        for _ in 0..40 {
            play(0.2);
        }
        let after = play(0.2);
        assert!(after.iter().all(|s| s.is_finite()) && after.iter().any(|s| s.abs() > 0.01), "{bad}");
    }
}

/// The energy of `s`, the sum of its squares.
fn energy(s: &[f32]) -> f64 {
    s.iter().map(|x| f64::from(*x).powi(2)).sum()
}

fn run(settings: &StripSettings, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut strip = Strip::new(RATE);
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    strip.process(settings, None, input, input, &mut l, &mut r);
    (l, r)
}

#[test]
fn defaults_pass_the_signal_through() {
    let input: Vec<f32> = (0..256).map(|i| if i % 50 == 0 { 0.5 } else { 0.0 }).collect();
    let (l, r) = run(&StripSettings::default(), &input);
    assert_eq!(l, r);
    // 20 kHz lowpass at 48 kHz: the energy stays.
    assert!((energy(&l) / energy(&input) - 1.0).abs() < 0.2);
}

/// Gain in dB of the strip on a sine of `freq` Hz, measured once settled.
fn gain_db(settings: &StripSettings, freq: f64) -> f64 {
    let input: Vec<f32> = (0..24_000).map(|i| (TAU * freq * f64::from(i) / f64::from(RATE)).sin() as f32).collect();
    let (l, _) = run(settings, &input);
    crate::gain_to_db((energy(&l[12_000..]) / energy(&input[12_000..])).sqrt())
}

#[test]
fn slopes_of_12_and_24_db() {
    for (mode, (near, far)) in [(0.0, (2_000.0, 4_000.0)), (1.0, (500.0, 250.0))] {
        let one = StripSettings { cutoff: 1_000.0, filter_mode: mode, ..StripSettings::default() };
        let two = StripSettings { filter_slope: 24.0, ..one };
        for (settings, slope) in [(one, 12.0), (two, 24.0)] {
            assert!((gain_db(&settings, 1_000.0) + 3.0).abs() < 0.3, "mode {mode}: -3 dB at the cutoff");
            let octave = gain_db(&settings, near) - gain_db(&settings, far);
            assert!((octave - slope).abs() < 1.5, "mode {mode}, {slope} dB/oct: {octave}");
        }
    }
}

#[test]
fn resonance_peaks_as_high_at_24_db() {
    let one = StripSettings { cutoff: 1_000.0, q: 4.0, ..StripSettings::default() };
    let two = StripSettings { filter_slope: 24.0, ..one };
    assert!((gain_db(&one, 1_000.0) - gain_db(&two, 1_000.0)).abs() < 0.5);
    let bandpass = StripSettings { filter_mode: 2.0, ..two };
    assert!((gain_db(&bandpass, 1_000.0) - gain_db(&one, 1_000.0)).abs() < 0.5);
}

#[test]
fn hard_pan_and_volume() {
    let input = vec![0.25; 64];
    let settings = StripSettings { pan: 1.0, volume: 2.0, ..StripSettings::default() };
    let (l, r) = run(&settings, &input);
    assert!(l[63].abs() < 1e-6);
    assert!((r[63] - 0.5).abs() < 1e-3);
}

#[test]
fn reverb_tail_outlasts_the_input() {
    let mut input = vec![0.0; 6000];
    input[0] = 1.0;
    let settings = StripSettings { reverb_mix: 0.5, ..StripSettings::default() };
    let (l, _) = run(&settings, &input);
    assert!(l[3000..].iter().any(|s| s.abs() > 1e-4));
}

/// Frame of the loudest sample of `s` from `from` on.
fn loudest(s: &[f32], from: usize) -> usize {
    s[from..].iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0 + from
}

#[test]
fn a_bypassed_filter_leaves_the_signal_as_it_is() {
    let input: Vec<f32> = (0..512).map(|i| ((i * 7919) % 200) as f32 / 100.0 - 1.0).collect();
    let settings = StripSettings { filter_on: 0.0, cutoff: 200.0, ..StripSettings::default() };
    let (l, _) = run(&settings, &input);
    assert_eq!(l, input);
}

#[test]
fn full_crush_holds_samples_on_4_bit_levels() {
    let input: Vec<f32> = (0..480).map(|i| (f64::from(i) / 480.0 - 0.5) as f32).collect();
    let crushed = StripSettings { filter_on: 0.0, crush: 1.0, ..StripSettings::default() };
    let (l, r) = run(&crushed, &input);
    assert_eq!(l, r);
    // 4 bits: 8 levels on each side of 0.
    for x in &l {
        let level = f64::from(*x) * 8.0;
        assert!((level - level.round()).abs() < 1e-4, "{x} is not on a level");
    }
    // Held at about 1.4 kHz: a new value every 35 frames at 48 kHz.
    let changes = l.windows(2).filter(|w| w[0] != w[1]).count();
    assert!((5..=14).contains(&changes), "{changes} changes");
    let (plain, _) = run(&StripSettings { filter_on: 0.0, ..StripSettings::default() }, &input);
    assert!(plain.windows(2).filter(|w| w[0] != w[1]).count() > 400, "off: untouched");
}

#[test]
fn the_clipper_holds_its_ceiling_and_aliases_less_than_a_plain_clip() {
    // A loud 5 kHz sine, driven 18 dB into the ceiling.
    let rate = f64::from(RATE);
    let frames = 4_800;
    let freq = 5_000.0;
    let input: Vec<f32> = (0..frames).map(|i| (0.7 * (TAU * freq * f64::from(i) / rate).sin()) as f32).collect();
    let clipped = StripSettings { filter_on: 0.0, clip: 1.0, ..StripSettings::default() };
    let (l, r) = run(&clipped, &input);
    assert_eq!(l, r);
    let peak = l.iter().fold(0.0_f64, |m, x| m.max(f64::from(x.abs())));
    assert!(peak <= CLIP_CEILING + 1e-6 && peak > CLIP_CEILING - 0.01, "peak {peak}");

    // Energy away from the harmonics of 5 kHz (odd ones fold back
    // between them), against a plain clip of the same drive.
    let gain = crate::db_to_gain(CLIP_DRIVE_DB) / CLIP_CEILING;
    let plain: Vec<f64> = input.iter().map(|&x| (f64::from(x) * gain).clamp(-1.0, 1.0) * CLIP_CEILING).collect();
    let ours: Vec<f64> = l.iter().map(|&x| f64::from(x)).collect();
    let alias = |signal: &[f64]| -> f64 {
        // 1 kHz bins up to 23 kHz, skipping the multiples of 5 kHz.
        (1..24)
            .filter(|k| k % 5 != 0)
            .map(|k| {
                let w = TAU * f64::from(k) * 1_000.0 / rate;
                let (re, im) = signal.iter().enumerate().fold((0.0, 0.0), |(re, im), (n, x)| {
                    (re + x * (w * n as f64).cos(), im - x * (w * n as f64).sin())
                });
                re * re + im * im
            })
            .sum()
    };
    let (ours, plain) = (alias(&ours[480..]), alias(&plain[480..]));
    assert!(ours < plain * 0.5, "aliasing {ours} against {plain}");
}

#[test]
fn reverb_times_follow_the_sample_rate() {
    let at = |rate: f32| Strip::new(rate).combs[0][0].len();
    assert_eq!(at(44_100.0), COMB_TUNINGS[0][0]);
    assert_eq!(at(88_200.0), 2 * COMB_TUNINGS[0][0]);
}

#[test]
fn predelay_holds_the_reverb_back() {
    let mut input = vec![0.0; 4000];
    input[0] = 1.0;
    let reverb = StripSettings { filter_on: 0.0, reverb_mix: 1.0, ..StripSettings::default() };
    let first = |settings: &StripSettings| run(settings, &input).0[1..].iter().position(|s| s.abs() > 1e-6).unwrap();
    let late = first(&StripSettings { reverb_predelay_seconds: 0.02, ..reverb });
    assert_eq!(late - first(&reverb), 960);
}

#[test]
fn dispersion_spreads_a_click_and_keeps_its_energy() {
    let mut chain = [Dispersion::default(); DISPERSION_STAGES];
    let response: Vec<f64> = (0..4000)
        .map(|i| chain.iter_mut().fold(if i == 0 { 1.0 } else { 0.0 }, |x, stage| stage.process(x, 0.6)))
        .collect();
    let energy: f64 = response.iter().map(|x| x * x).sum();
    assert!((energy - 1.0).abs() < 1e-9, "{energy}");
    assert!(response[0].abs() < 0.1, "the click is spread, not passed");
}

#[test]
fn a_gated_reverb_stops_after_its_hold() {
    let mut input = vec![0.0; 48_000];
    input[..200].fill(0.5);
    let reverb = StripSettings { reverb_room: 0.9, reverb_mix: 1.0, ..StripSettings::default() };
    let tail = |settings: &StripSettings| run(settings, &input).0[24_000..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let gated = StripSettings { reverb_gate_seconds: 0.25, ..reverb };
    assert!(tail(&reverb) > 1e-3);
    assert!(tail(&gated) < 1e-6, "{}", tail(&gated));
    let start = |settings: &StripSettings| run(settings, &input).0[2_000..8_000].to_vec();
    let apart = start(&reverb).iter().zip(start(&gated)).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(apart < 1e-4, "open, the gate leaves the reverb as it is: {apart}");
}

#[test]
fn a_ping_pong_starts_left_then_alternates() {
    let mut input = vec![0.0; 3000];
    input[0] = 1.0;
    let settings = StripSettings {
        delay_left_seconds: 0.01,
        delay_right_seconds: 0.01,
        delay_mode: 2.0,
        delay_mono_in: 1.0,
        delay_feedback: 0.9,
        delay_mix: 1.0,
        ..StripSettings::default()
    };
    let (l, r) = run(&settings, &input);
    // The dry hit is on both sides; then 480 left, 960 right, 1440 left.
    let echo = |s: &[f32], at: usize| s[at - 5..at + 5].iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(echo(&l, 480) > 0.1 && echo(&r, 480) < 1e-6);
    assert!(echo(&r, 960) > 0.01 && echo(&l, 960) < 1e-6);
    assert!(echo(&l, 1440) > 0.001 && echo(&r, 1440) < 1e-6);
}

#[test]
fn the_compressor_lowers_loud_parts_by_its_ratio() {
    // A 0 dBFS square, one second, through a -24 dB threshold at 4:1.
    let input: Vec<f32> = (0..48_000).map(|i| if (i / 50) % 2 == 0 { 1.0 } else { -1.0 }).collect();
    let off = StripSettings { filter_on: 0.0, ..StripSettings::default() };
    let comp = StripSettings { comp_mix: 1.0, comp_threshold_db: -24.0, comp_ratio: 4.0, ..off };
    let (l, r) = run(&comp, &input);
    assert_eq!(l, r);
    // 24 dB over: 18 dB taken off, half of it made up, settled.
    let settled = f64::from(l[47_999].abs());
    let expected = (-18.0_f64 + 9.0) / 20.0;
    assert!((settled.log10() - expected).abs() < 0.01, "{}", 20.0 * settled.log10());
    // The attack lets the first hit through louder than the settled level.
    assert!(f64::from(l[0].abs()) > settled * 2.0);
    // Off, the signal goes through untouched.
    assert_eq!(run(&off, &input).0, input);
}

/// `input` through a fresh strip with `key` as its sidechain.
fn run_keyed(settings: &StripSettings, key: &[f32], input: &[f32]) -> Vec<f32> {
    let mut strip = Strip::new(RATE);
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    strip.process(settings, Some(key), input, input, &mut l, &mut r);
    l
}

#[test]
fn a_silent_key_ducks_nothing_and_a_loud_one_does_by_its_amount() {
    let input = vec![0.25_f32; 9_600];
    let ducked = StripSettings { filter_on: 0.0, duck_amount: 0.8, duck_release_seconds: 0.05, ..Default::default() };
    let silence = vec![0.0_f32; input.len()];
    assert_eq!(run_keyed(&ducked, &silence, &input), input);
    // A key past the full level, held: the gain settles at 1 - amount.
    let loud = vec![1.0_f32; input.len()];
    let out = run_keyed(&ducked, &loud, &input);
    assert!((out[9_599] - 0.25 * 0.2).abs() < 1e-4, "{}", out[9_599]);
    // Without a key (or with a key that is too short), the ducking is off.
    assert_eq!(run(&ducked, &input).0, input);
    assert_eq!(run_keyed(&ducked, &loud[..10], &input), input);
}

#[test]
fn the_ducking_lets_go_after_the_key() {
    let input = vec![0.25_f32; 24_000];
    let ducked = StripSettings { filter_on: 0.0, duck_amount: 1.0, duck_release_seconds: 0.05, ..Default::default() };
    let key: Vec<f32> = (0..input.len()).map(|i| if i < 2_400 { 1.0 } else { 0.0 }).collect();
    let out = run_keyed(&ducked, &key, &input);
    assert!(out[2_000] < 0.01, "ducked while the key plays");
    assert!(out[2_400 + 4_800] > out[2_400 + 480], "it comes back");
    assert!((out[23_999] - 0.25).abs() < 1e-3, "and is back");
}

#[test]
fn a_keyed_compressor_follows_the_key_not_its_own_signal() {
    let input = vec![0.01_f32; 24_000];
    let comp = StripSettings {
        filter_on: 0.0,
        comp_mix: 1.0,
        comp_threshold_db: -24.0,
        comp_ratio: 20.0,
        comp_attack_seconds: 0.0001,
        ..Default::default()
    };
    let own = run(&comp, &input).0[23_999];
    let loud = run_keyed(&comp, &vec![1.0; input.len()], &input)[23_999];
    let quiet = run_keyed(&comp, &vec![0.0; input.len()], &input)[23_999];
    assert!(loud < own * 0.3, "a loud key compresses a quiet signal: {loud} against {own}");
    assert!((quiet - own).abs() < 1e-6, "a silent key is as the signal's own level (under the knee)");
}

#[test]
fn the_compressor_leaves_quiet_parts_and_mixes_in_parallel() {
    let quiet = vec![0.01_f32; 4_800];
    let comp = StripSettings { filter_on: 0.0, comp_mix: 1.0, comp_threshold_db: -12.0, ..StripSettings::default() };
    let (l, _) = run(&comp, &quiet);
    // -40 dBFS is far under the knee: only the make-up gain (4.5 dB).
    let makeup = crate::db_to_gain(12.0 * 0.75 * COMP_MAKEUP_SHARE);
    assert!((f64::from(l[4_799]) / 0.01 - makeup).abs() < 1e-4, "{}", l[4_799]);

    let loud = vec![1.0_f32; 48_000];
    let full = run(&StripSettings { comp_threshold_db: -30.0, ..comp }, &loud).0[47_999];
    let half = run(&StripSettings { comp_threshold_db: -30.0, comp_mix: 0.5, ..comp }, &loud).0[47_999];
    assert!((f64::from(half) - (0.5 + 0.5 * f64::from(full))).abs() < 1e-4, "{half} {full}");
}

#[test]
fn delay_repeats_after_its_time() {
    let mut input = vec![0.0; 2000];
    input[0] = 1.0;
    let settings = StripSettings {
        delay_left_seconds: 0.01,
        delay_right_seconds: 0.01,
        delay_mix: 1.0,
        ..StripSettings::default()
    };
    let (l, _) = run(&settings, &input);
    let echo = loudest(&l[..600], 400);
    assert!((479..=482).contains(&echo), "echo at {echo}");
}

#[test]
fn a_delay_of_zero_repeats_at_once_not_after_the_whole_line() {
    let mut input = vec![0.0; 2000];
    input[0] = 1.0;
    let dry = StripSettings { delay_left_seconds: 0.0, delay_right_seconds: 0.0, ..StripSettings::default() };
    let wet = StripSettings { delay_mix: 1.0, ..dry };
    let (dry, wet) = (run(&dry, &input).0, run(&wet, &input).0);
    let echo: Vec<f32> = wet.iter().zip(&dry).map(|(w, d)| w - d).collect();
    assert!(echo[1..4].iter().any(|x| x.abs() > 0.1), "the echo follows the hit by one frame");
    assert!(echo[100..].iter().all(|x| x.abs() < 1e-6), "and nothing comes back later");
}

/// A sine of 5 kHz at 0.9, `frames` long.
fn loud_sine(frames: usize) -> Vec<f32> {
    (0..frames).map(|i| 0.9 * (TAU * 5_000.0 * i as f64 / f64::from(RATE)).sin() as f32).collect()
}

/// `input` through `strip`, its settings gliding from `settings` to
/// `target` as the engine's do, quantum by quantum.
fn glide(strip: &mut Strip, settings: &mut StripSettings, target: &StripSettings, input: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    let mut right = vec![0.0; input.len()];
    for ((x, l), r) in input.chunks(128).zip(out.chunks_mut(128)).zip(right.chunks_mut(128)) {
        settings.approach(target, 0.875);
        strip.process(settings, None, x, x, l, r);
    }
    out
}

#[test]
fn a_stage_turned_off_while_it_plays_goes_off() {
    let off = StripSettings { filter_on: 0.0, ..StripSettings::default() };
    let input = loud_sine(48_000);
    for on in [
        StripSettings { clip: 1.0, ..off },
        StripSettings { crush: 1.0, ..off },
        StripSettings { comp_mix: 1.0, comp_threshold_db: -30.0, ..off },
        StripSettings { saturation_on: 1.0, saturation_drive: 5.0, ..off },
        StripSettings { eq_low_db: 6.0, eq_high_db: -6.0, ..off },
    ] {
        let (mut strip, mut settings) = (Strip::new(RATE), on);
        glide(&mut strip, &mut settings, &off, &input);
        assert_eq!(settings, off, "on its target");
        let out = glide(&mut strip, &mut settings, &off, &input);
        assert!(out.iter().zip(&input).all(|(o, i)| (o - i).abs() < 1e-6), "the sound as it came: {on:?}");
    }
}

#[test]
fn a_stage_turned_back_on_starts_from_silence() {
    let off = StripSettings { filter_on: 0.0, ..StripSettings::default() };
    for on in [
        StripSettings { filter_on: 1.0, cutoff: 1_000.0, q: 8.0, filter_slope: 24.0, ..off },
        StripSettings { crush: 1.0, ..off },
        StripSettings {
            reverb_mix: 1.0,
            reverb_predelay_seconds: 0.05,
            reverb_dispersion: 0.6,
            reverb_gate_seconds: 0.5,
            ..off
        },
    ] {
        let mut strip = Strip::new(RATE);
        // Settings applied at once, as a note's locks are.
        let mut play = |settings: &StripSettings, input: &[f32]| glide(&mut strip, &mut { *settings }, settings, input);
        play(&on, &loud_sine(4_810));
        play(&off, &[0.0; 1_024]);
        let out = play(&on, &[0.0; 9_600]);
        assert!(out.iter().all(|&s| s == 0.0), "nothing of the sound before: {on:?}");
    }
}
