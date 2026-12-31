//! The effects of a track's strip, end to end: a pattern whose track settings
//! turn an effect on is rendered as the WAV export does
//! (`offline::render_pattern`), written to a 16-bit WAV file and read back,
//! then the file is measured against the same render without the effect.
//!
//! The sources are synthetic so that what an effect adds is measurable: a
//! noise burst of 50 ms (KICK) and a sine held 0.4 s at one level then 0.4 s
//! at twice that level (SNARE), both soft enough for the master bus to
//! hardly bend them: it adds about the same gain and filters to
//! every render; and a loud sine (TOM), for the saturation to bend.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

mod signals;

use ordrumbox_core::Library;
use ordrumbox_core::num::gain_to_db;
use ordrumbox_engine::offline::{self, EXPORT_RATE, RenderSetup};
use ordrumbox_test_support::rms;
use signals::{TONE_HZ, Wav, amplitude_at, brightness, energy, frame, noise, sine, span, through_wav};

/// Length of the KICK burst, and its level.
const BURST_SECONDS: f64 = 0.05;
const BURST_LEVEL: f64 = 0.05;
/// Length of each level of the SNARE and TOM tones, and the SNARE's first level.
const TONE_SECONDS: f64 = 0.4;
const TONE_LEVEL: f64 = 0.02;
/// Level of the TOM's tone, over its whole length.
const LOUD_LEVEL: f64 = 0.5;
/// The SNARE and the TOM play on beat 2: 1 s into the 2 s pattern at 120 bpm.
const TONE_START: f64 = 1.0;

/// The KICK's burst, the SNARE's tone at two levels and the TOM's loud one.
fn setup() -> RenderSetup {
    let tone = |levels| sine(2 * frame(TONE_SECONDS), levels);
    signals::setup(vec![
        ("KICK", noise(BURST_SECONDS, BURST_LEVEL)),
        ("SNARE", tone((TONE_LEVEL, 2.0 * TONE_LEVEL))),
        ("TOM", tone((LOUD_LEVEL, LOUD_LEVEL))),
    ])
}

#[derive(Debug, Clone, Copy)]
enum Side {
    Left,
    Right,
}

/// The channel `side` of `wav`.
fn channel(wav: &Wav, side: Side) -> &[f32] {
    match side {
        Side::Left => &wav.left,
        Side::Right => &wav.right,
    }
}

/// A track of the pattern: its instrument, the beat of its one note, and its
/// settings (JSON members, each after a comma).
type TrackSpec<'a> = (&'a str, u32, &'a str);

/// One 4-beat pattern at 120 bpm of `tracks`, rendered once, written to a WAV
/// file and read back.
fn render(tracks: &[TrackSpec<'_>]) -> Wav {
    let tracks: Vec<String> = tracks
        .iter()
        .map(|(name, beat, settings)| {
            format!(r#"{{"name":"{name}","stepsPerBeat":4,"notes":[{{"beat":{beat},"beatStep":0}}]{settings}}}"#)
        })
        .collect();
    let text = format!(
        r#"{{"bpm":120,"patterns":[{{"id":"fx","name":"Fx","bpm":120,"beatCount":4,"tracks":[{}]}}]}}"#,
        tracks.join(",")
    );
    render_library(&text)
}

/// The library `text`'s first pattern, rendered once, written to a WAV file
/// and read back.
fn render_library(text: &str) -> Wav {
    let (library, report) = Library::parse(text).expect("parses");
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    let (left, right) = offline::render_pattern(&library, 0, 1, &setup(), None).expect("renders");
    assert_eq!(left.len(), 2 * EXPORT_RATE as usize, "4 beats at 120 bpm");
    through_wav(&left, &right)
}

const MUTED: &str = r#","mute":true"#;

/// The KICK alone on beat 0, with `settings`.
fn kick(settings: &str) -> Wav {
    render(&[("KICK", 0, settings)])
}

/// The SNARE alone on beat 2, with `settings`.
fn snare(settings: &str) -> Wav {
    render(&[("SNARE", 2, settings)])
}

/// The TOM alone on beat 2, with `settings`.
fn tom(settings: &str) -> Wav {
    render(&[("TOM", 2, settings)])
}

/// Normalized correlation of two signals of the same length.
fn correlation(a: &[f32], b: &[f32]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(&x, &y)| f64::from(x) * f64::from(y)).sum();
    dot / (energy(a) * energy(b)).sqrt()
}

#[test]
fn a_dry_track_is_its_source_and_silence() {
    let dry = kick("");
    let sound = energy(span(&dry.left, 0.0, BURST_SECONDS + 0.01));
    assert!(sound > 1.0, "the burst is in the file: energy {sound}");
    // Nothing after the burst, beyond the master's filters ringing out.
    let after = energy(span(&dry.left, 0.1, 2.0));
    assert!(after < sound * 1e-6, "energy after the burst {after}");
    assert_eq!(dry.left, dry.right, "centred");
}

#[test]
fn the_reverb_adds_a_tail_and_its_led_turns_it_off() {
    let dry = kick("");
    let wet = kick(r#","reverbType":"hall","reverbMix":0.5"#);
    let sound = energy(span(&dry.left, 0.0, 0.1));
    let tail = energy(span(&wet.left, 0.2, 1.0));
    assert!(tail > sound * 0.01, "a tail of {tail} after a sound of {sound}");
    assert_ne!(wet.left, wet.right, "the hall is wide");
    let off = kick(r#","reverbType":"hall","reverbMix":0.5,"reverbOn":false"#);
    assert!(off == dry, "its LED off: the file without the reverb");
}

#[test]
fn a_slap_delay_repeats_the_burst_once_after_its_time() {
    let dry = kick("");
    // Half a beat at 120 bpm: 0.25 s.
    let wet = kick(r#","delayType":"slap","delayBeats":0.5,"delayMix":0.5"#);
    let echo = span(&wet.left, 0.25, 0.25 + BURST_SECONDS + 0.01);
    let source = span(&dry.left, 0.0, BURST_SECONDS + 0.01);
    let shape = correlation(echo, source);
    assert!(shape > 0.9, "the echo is the burst: correlation {shape}");
    let level = gain_to_db((energy(echo) / energy(source)).sqrt());
    assert!(level > -12.0 && level < 0.0, "echo at {level:.1} dB");
    // Between the burst and the echo, and after the echo: silence (a slap has one echo).
    for (from, to) in [(0.1, 0.24), (0.35, 2.0)] {
        let rest = energy(span(&wet.left, from, to));
        assert!(rest < energy(source) * 1e-4, "energy {rest} from {from} s to {to} s");
    }
}

#[test]
fn the_tape_delay_repeats_with_feedback() {
    let wet = kick(r#","delayType":"tape","delayBeats":0.5,"delayMix":0.5,"delayFeedback":0.5"#);
    let echoes: Vec<f64> =
        (1..=3).map(|n| energy(span(&wet.left, 0.25 * f64::from(n), 0.25 * f64::from(n) + 0.08))).collect();
    assert!(echoes.iter().all(|&e| e > 0.0), "{echoes:?}");
    assert!(echoes.windows(2).all(|w| w[1] < w[0]), "each echo quieter: {echoes:?}");
}

#[test]
fn the_filters_take_the_highs_or_the_lows_off() {
    let dry = brightness(span(&kick("").left, 0.0, 0.1));
    let low = brightness(span(&kick(r#","filterType":"lowpass","filterCutoff":500"#).left, 0.0, 0.1));
    let high = brightness(span(&kick(r#","filterType":"highpass","filterCutoff":5000"#).left, 0.0, 0.1));
    assert!(dry > 1.2, "white noise through the master: brightness {dry}");
    assert!(low < dry * 0.05, "lowpass at 500 Hz: brightness {low} from {dry}");
    assert!(high > dry * 1.2, "highpass at 5 kHz: brightness {high} from {dry}");
}

/// The KICK with `settings`, played by two notes, on beats 0 and 1, `first`
/// and `second` given as JSON members of the notes (their locks).
fn locked_kick(settings: &str, first: &str, second: &str) -> Wav {
    let text = format!(
        r#"{{"bpm":120,"patterns":[{{"id":"fx","name":"Fx","bpm":120,"beatCount":4,"tracks":[
            {{"name":"KICK","stepsPerBeat":4,"notes":[{{"beat":0{first}}},{{"beat":1{second}}}]{settings}}}]}}]}}"#
    );
    render_library(&text)
}

#[test]
fn a_filter_lock_closes_the_filter_for_its_note_alone() {
    // The track has no filter (allpass): the lock turns a lowpass on, and the
    // next note, unlocked, is the open strip again.
    let wav = locked_kick("", r#","filterLock":0.2"#, "");
    let open = locked_kick("", "", "");
    let (locked, plain) = (brightness(span(&wav.left, 0.0, 0.1)), brightness(span(&open.left, 0.0, 0.1)));
    assert!(locked < plain * 0.1, "the first note is dull: brightness {locked} from {plain}");
    let (next, plain) = (brightness(span(&wav.left, 0.5, 0.6)), brightness(span(&open.left, 0.5, 0.6)));
    assert!((next / plain - 1.0).abs() < 0.2, "the second note is as bright as ever: {next} from {plain}");
}

#[test]
fn a_reverb_lock_gives_a_tail_to_its_note_alone() {
    // The track has no reverb (none): the lock turns a room on, for the first note.
    let wav = locked_kick("", r#","reverbLock":0.8"#, "");
    let dry = locked_kick("", "", "");
    let tail = |w: &Wav, from| energy(span(&w.left, from, from + 0.2));
    let sound = energy(span(&dry.left, 0.0, 0.1));
    assert!(tail(&wav, 0.06) > sound * 0.05, "a tail after the locked note: {} of {sound}", tail(&wav, 0.06));
    assert!(tail(&dry, 0.06) < sound * 1e-4, "none without the lock");
    // The second note (beat 1, at 0.5 s) is dry again: its own tail is the burst's alone.
    assert!(tail(&wav, 0.56) < sound * 1e-4 + tail(&dry, 0.56), "none after the unlocked note");
}

#[test]
fn a_delay_lock_repeats_its_note_alone() {
    let settings = r#","delayType":"slap","delayBeats":0.5,"delayMix":0.0"#;
    let wav = locked_kick(settings, r#","delayLock":0.8"#, "");
    let plain = locked_kick(settings, "", "");
    let echo = |w: &Wav, from| energy(span(&w.left, from, from + 0.05));
    assert!(echo(&wav, 0.25) > echo(&plain, 0.25) * 10.0 + 1e-9, "the locked note echoes");
    assert!(echo(&wav, 0.75) < 1e-6 + echo(&plain, 0.75) * 2.0, "the unlocked one does not");
}

#[test]
fn the_compressor_divides_a_level_step_by_its_ratio() {
    // The last 0.2 s of each level of the tone: the detector has settled.
    let step = |wav: &Wav| {
        let first = rms(span(&wav.left, TONE_START + 0.2, TONE_START + TONE_SECONDS));
        let second = rms(span(&wav.left, TONE_START + TONE_SECONDS + 0.2, TONE_START + 2.0 * TONE_SECONDS));
        gain_to_db(second / first)
    };
    let dry = step(&snare(""));
    // Twice the level (6.02 dB), less the sample's decay over 0.4 s (0.24 dB).
    assert!((dry - 5.78).abs() < 0.1, "the source doubles its level: {dry:.2} dB");
    for ratio in [2.0, 4.0] {
        let compressed = step(&snare(&format!(r#","compMix":1,"compThresholdDb":-60,"compRatio":{ratio}"#)));
        assert!((compressed - dry / ratio).abs() < 0.2, "ratio {ratio}: a step of {compressed:.2} dB");
    }
    // In parallel, half dry and half compressed: in between.
    let half = step(&snare(r#","compMix":0.5,"compThresholdDb":-60,"compRatio":4"#));
    assert!(half > dry / 4.0 + 0.5 && half < dry - 0.5, "half mix: a step of {half:.2} dB");
}

#[test]
fn a_compressor_above_the_signal_or_at_no_mix_changes_nothing() {
    let dry = snare("");
    for settings in [r#","compMix":1,"compThresholdDb":0,"compRatio":20"#, r#","compMix":0,"compThresholdDb":-60"#] {
        assert!(snare(settings) == dry, "{settings}");
    }
}

#[test]
fn saturation_adds_odd_harmonics_and_its_led_turns_it_off() {
    let third = |wav: &Wav| {
        let tone = span(&wav.left, TONE_START + 0.1, TONE_START + 2.0 * TONE_SECONDS - 0.1);
        amplitude_at(tone, 3.0 * TONE_HZ) / amplitude_at(tone, TONE_HZ)
    };
    let dry = tom("");
    let clean = third(&dry);
    let hard = third(&tom(r#","saturationType":"hard","saturationMix":1"#));
    let soft = third(&tom(r#","saturationType":"soft","saturationMix":1"#));
    assert!(clean < 0.01, "a sine through the master: third harmonic at {clean}");
    assert!(hard > 0.1, "hard saturation: third harmonic at {hard}");
    assert!(soft > 0.03 && soft < hard, "soft saturation: third harmonic at {soft}");
    let off = tom(r#","saturationType":"hard","saturationMix":1,"saturationOn":false"#);
    assert!(off == dry, "its LED off: the file without the saturation");
}

#[test]
fn the_saturation_s_settings_shape_it_and_a_blend_of_zero_is_dry() {
    let harmonic = |wav: &Wav, k: f64| {
        let tone = span(&wav.left, TONE_START + 0.1, TONE_START + 2.0 * TONE_SECONDS - 0.1);
        amplitude_at(tone, k * TONE_HZ) / amplitude_at(tone, TONE_HZ)
    };
    // Turned down: the bias and the tone raise the peaks.
    let hard = r#","volume":0.4,"saturationType":"hard","saturationMix":1"#;
    let driven = tom(hard);
    let biased = tom(&format!(r#"{hard},"saturationBias":1"#));
    assert!(harmonic(&biased, 2.0) > harmonic(&driven, 2.0) + 0.03, "the bias adds even harmonics");
    let dark = tom(&format!(r#"{hard},"saturationTone":-1"#));
    assert!(harmonic(&dark, 3.0) < harmonic(&driven, 3.0), "a darker tone");
    assert!(harmonic(&tom(r#","volume":0.4,"saturationType":"fold","saturationMix":1"#), 3.0) > 0.1, "a fold");
    // At no blend, only the output level made for the drive is left (-1.4 dB).
    let dry = tom(&format!(r#"{hard},"saturationBlend":0"#));
    assert!(harmonic(&dry, 3.0) < 0.01, "{}", harmonic(&dry, 3.0));
}

#[test]
fn the_equalizer_turns_its_band_down_and_its_switch_gives_the_dry_file_back() {
    let dry = tom("");
    let level = |wav: &Wav| amplitude_at(span(&wav.left, TONE_START + 0.1, TONE_START + TONE_SECONDS), TONE_HZ);
    let cut = tom(&format!(r#","eqMidDb":-12,"eqMidHz":{TONE_HZ}"#));
    let ratio = level(&cut) / level(&dry);
    // 12 dB is 0.25, of which the master's compressor gives some back.
    assert!((0.25..0.6).contains(&ratio), "{ratio}");
    assert!(tom(&format!(r#","eqMidDb":-12,"eqMidHz":{TONE_HZ},"eqOn":false"#)) == dry);
}

#[test]
fn a_hard_pan_leaves_the_other_side_silent() {
    let left = kick(r#","pan":-1"#);
    assert!(energy(&left.left) > 1.0);
    assert!(energy(&left.right) < energy(&left.left) * 1e-6, "right {}", energy(&left.right));
}

#[test]
fn the_effects_of_one_track_stay_on_its_strip() {
    let everything = r#","reverbType":"hall","reverbMix":0.8,"delayType":"tape","delayMix":0.8,
        "filterType":"lowpass","filterCutoff":300,"compMix":1,"compThresholdDb":-60,"pan":1"#;
    // At half their level, both stay under the knee of the master's compressor.
    let soft = |settings: &str| format!(r#","volume":0.5{settings}"#);
    let both = |kick: &str| render(&[("KICK", 0, &soft(kick)), ("SNARE", 2, &soft(""))]);
    // The KICK muted with its effects on: the SNARE as it is alone.
    let muted = format!("{everything}{MUTED}");
    assert!(both(&muted) == both(MUTED));
    // Both playing: the strips add up through the master, nearly linear at
    // these levels, so what the effects change in the mix is what they change in
    // the KICK alone, to the 16-bit rounding of the four files.
    let (mix_dry, mix_wet) = (both(""), both(everything));
    let (alone_dry, alone_wet) = (kick(&soft("")), kick(&soft(everything)));
    let difference = |a: &[f32], b: &[f32]| -> Vec<f32> { a.iter().zip(b).map(|(x, y)| x - y).collect() };
    for side in [Side::Left, Side::Right] {
        let in_mix = difference(channel(&mix_wet, side), channel(&mix_dry, side));
        let alone = difference(channel(&alone_wet, side), channel(&alone_dry, side));
        let residual = energy(&difference(&in_mix, &alone));
        assert!(residual < energy(&alone) * 1e-4, "{side:?}: residual {residual} of {}", energy(&alone));
    }
}
