//! Scenarios that only need the engine (playback against the WAV export, the
//! song export, a kit change, a cold start, song playback): playback driven
//! like an audio callback, and the offline renders, on the demo library
//! (song.json) with a real sample (kick.wav); then a whole live session
//! through the controller, from an audition to the stop.
//!
//! The renders are deterministic, so most comparisons are exact.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::sync::Arc;

use ordrumbox_core::json::{self};
use ordrumbox_core::{Library, Rng, Scales};
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_dsp::{MasterSettings, ReturnSettings};
use ordrumbox_engine::kit::{BankSample, KitSample};
use ordrumbox_engine::offline::{self, EXPORT_RATE, RenderSetup};
use ordrumbox_engine::{AudioSide, Controller, Mode, SampleBank, SynthPresets, TrackSound};
use ordrumbox_test_support::{AUDIO_TOLERANCE, correlation, demo_song_text, peak, rms};

mod demo_kit;

use demo_kit::{KEYS, drum_kit, kick, synths};

fn library() -> Library {
    Library::from_json(&json::parse(&demo_song_text()).expect("parses")).0
}

/// Kits `a` and `b`, each with every drum key of the demo: kick.wav in `a`,
/// the same at half level in `b` (so the two kits sound different).
fn bank() -> Arc<SampleBank> {
    let buffer = kick();
    let quieter = SampleBuffer::mono(buffer.left().iter().map(|s| s * 0.5).collect(), buffer.sample_rate());
    let samples =
        [("a", &buffer), ("b", &quieter)].into_iter().flat_map(|(kit, buffer)| drum_kit(kit, buffer)).collect();
    Arc::new(SampleBank::from_samples(samples))
}

fn setup(seed: u64) -> RenderSetup {
    RenderSetup {
        bank: bank(),
        scales: Scales::default(),
        synths: synths(),
        kit: "a".into(),
        sample_rate: EXPORT_RATE,
        seed,
        master: Default::default(),
        returns: Default::default(),
        is_binaural: false,
    }
}

/// A controller at 8 kHz on `bank` and `synths`, drawing from `seed`, and its audio side.
fn controller_of(bank: Arc<SampleBank>, synths: SynthPresets, seed: u64) -> (Controller, AudioSide) {
    Controller::with_rng(8000.0, bank, Scales::default(), synths, Rng::new(seed))
}

/// The frames of an audio callback of the live tests.
const CALLBACK_FRAMES: usize = 256;

/// `frames` frames of playback in callbacks of `chunk`, the UI's update
/// before each, as the UI thread and the audio thread do; the left channel.
fn run(controller: &mut Controller, audio: &mut AudioSide, library: &Library, frames: usize, chunk: usize) -> Vec<f32> {
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    for from in (0..frames).step_by(chunk) {
        let to = (from + chunk).min(frames);
        controller.update(library);
        audio.render(&mut left[from..to], &mut right[from..to]);
    }
    left
}

/// What playback of `mode` gives from a cold start with `setup`: the left
/// channel of [`run`], on time as an export is.
fn play_live(library: &Library, mode: Mode, frames: usize, chunk: usize, setup: &RenderSetup) -> Vec<f32> {
    let (mut controller, mut audio) = Controller::with_rng(
        setup.sample_rate as f32,
        setup.bank.clone(),
        setup.scales.clone(),
        setup.synths.clone(),
        Rng::new(setup.seed),
    );
    controller.set_kit(&setup.kit);
    controller.play(library, mode);
    let late = audio.latency_frames();
    run(&mut controller, &mut audio, library, frames + late, chunk).split_off(late)
}

/// A library of the demo patterns and one song made of `clips`
/// (pattern id, start measure, measures).
fn with_song(bpm: f64, loop_measures: u32, clips: &[(&str, u32, f64)]) -> Library {
    let mut library = library();
    let clips: Vec<String> = clips
        .iter()
        .map(|(p, start, count)| format!(r#"{{"pattern":"{p}","startMeasure":{start},"measureCount":{count}}}"#))
        .collect();
    let song = format!(
        r#"{{"id":"song","name":"Song","bpm":{bpm},"loopMeasureCount":{loop_measures},"clips":[{}]}}"#,
        clips.join(",")
    );
    let known = library.patterns.iter().map(|p| p.id.clone()).collect();
    library.songs =
        vec![ordrumbox_core::Song::from_json(&json::parse(&song).unwrap(), &known, "song", &mut Vec::new()).unwrap().0];
    library
}

// ─── playback against the WAV export ────────────────────────────────────────

/// RMS of each block of 1024 frames.
fn envelope(signal: &[f32]) -> Vec<f64> {
    signal.chunks(1024).map(rms).collect()
}

#[test]
fn the_wav_export_has_the_master_and_the_returns_of_playback_from_its_first_frame() {
    let mut library = library();
    let p = library.patterns.iter().position(|p| p.id == "rock").expect("rock");
    for track in &mut library.patterns[p].tracks {
        (track.echo_send, track.reverb_send) = (0.4, 0.4);
    }
    let default = setup(3);
    let master = MasterSettings { master: 0.3, saturation: 1.0, presence: 0.0, ceiling: -6.0, ..default.master };
    // The echo's wow turns on its own while the player waits: without it, the two start alike.
    let returns = ReturnSettings { echo_wow: 0.0, echo_beats: 0.5, reverb_level: 0.3, ..default.returns };
    let changed = RenderSetup { master, returns, ..default.clone() };
    let export = |setup: &RenderSetup| offline::render_pattern(&library, p, 1, setup, None).expect("renders").0;

    // The player had its settings long before it plays (whole quanta, to cut the pass as the export does).
    let (mut controller, mut audio) = Controller::with_rng(
        EXPORT_RATE as f32,
        changed.bank.clone(),
        changed.scales.clone(),
        changed.synths.clone(),
        Rng::new(changed.seed),
    );
    controller.set_kit(&changed.kit);
    controller.set_master(master);
    controller.set_returns(returns);
    run(&mut controller, &mut audio, &library, 400 * 128, 128);
    controller.play(&library, Mode::Pattern(p));
    let (exported, late) = (export(&changed), audio.latency_frames());
    let live = run(&mut controller, &mut audio, &library, exported.len() + late, 128).split_off(late);
    let worst = live.iter().zip(&exported).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(worst < AUDIO_TOLERANCE, "playback differs from the export by {worst}");
    assert!(rms(&exported) < 0.6 * rms(&export(&default)), "the master's volume is in the file");
}

#[test]
fn the_wav_export_sounds_like_playback() {
    let library = library();
    let setup = setup(3);
    let p = library.patterns.iter().position(|p| p.id == "rock").expect("rock");
    let (export, _) = offline::render_pattern(&library, p, 1, &setup, None).expect("renders");
    // rock: 8 beats at 120 bpm = 4 s.
    assert_eq!(export.len(), 4 * EXPORT_RATE as usize);
    assert!(rms(&export) > 0.001 && peak(&export) > 0.001, "export rms {}", rms(&export));

    // Playback in callbacks of whole quanta (128 frames), same seed: the same samples.
    for chunk in [128, 1024] {
        let live = play_live(&library, Mode::Pattern(p), export.len(), chunk, &setup);
        assert!(live == export, "callbacks of {chunk} frames: playback differs from the export");
    }

    // Any other callback size cuts the quanta elsewhere (parameters are read
    // once per quantum): close, not equal.
    let live = play_live(&library, Mode::Pattern(p), export.len(), 300, &setup);
    let relative = |a: f64, b: f64| (a - b).abs() / a.max(b);
    assert!(relative(rms(&live), rms(&export)) < 0.05);
    assert!(relative(f64::from(peak(&live)), f64::from(peak(&export))) < 0.05);
    let mean_diff = live.iter().zip(&export).map(|(a, b)| f64::from((a - b).abs())).sum::<f64>() / live.len() as f64;
    assert!(mean_diff < 0.005, "mean sample difference {mean_diff}");
    let correlation = correlation(&envelope(&live), &envelope(&export));
    assert!(correlation > 0.95, "envelope correlation {correlation}");
}

#[test]
fn a_synth_pattern_exports_audible_audio() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"id":"synth","name":"SynthExportTest","bpm":120,"beatCount":2,"tracks":[
            {"name":"BASS","useSoftSynth":true,"synthSoundKey":"BASS0","stepsPerBeat":4,
             "notes":[{"beat":0,"beatStep":0},{"beat":1,"beatStep":0}]}]}]}"#,
    )
    .unwrap();
    let (left, _) = offline::render_pattern(&library, 0, 1, &setup(1), None).expect("renders");
    // 2 beats at 120 bpm = 1 s.
    assert_eq!(left.len(), EXPORT_RATE as usize);
    assert!(rms(&left) > 0.001, "rms {}", rms(&left));
}

// ─── the song export ────────────────────────────────────────────────────────

#[test]
fn a_song_renders_at_its_length_with_audio_in_it() {
    let library = with_song(120.0, 2, &[("rock", 0, 2.0), ("slrock", 0, 2.0)]);
    let (left, right) = offline::render_song(&library, 0, &setup(1)).expect("renders");
    // 2 measures of 4/4 at 120 bpm = 4 s on both sides.
    assert_eq!((left.len(), right.len()), (4 * EXPORT_RATE as usize, 4 * EXPORT_RATE as usize));
    assert!(rms(&left) > 0.001);
    assert!(peak(&left) > 0.05);
}

#[test]
fn a_song_length_follows_the_song_tempo_not_a_pattern_one() {
    let library = with_song(240.0, 2, &[("slrock", 0, 2.0)]);
    let (left, _) = offline::render_song(&library, 0, &setup(1)).expect("renders");
    // slrock plays at 115 bpm on its own; the song at 240: 2 measures = 2 s.
    assert_eq!(left.len(), 2 * EXPORT_RATE as usize);
    assert!(rms(&left) > 0.001);
}

#[test]
fn a_second_clip_on_the_same_measure_changes_the_render() {
    let single = with_song(120.0, 2, &[("rock", 0, 2.0)]);
    let layered = with_song(120.0, 2, &[("rock", 0, 2.0), ("slrock", 0, 2.0)]);
    let (a, _) = offline::render_song(&single, 0, &setup(1)).expect("renders");
    let (b, _) = offline::render_song(&layered, 0, &setup(1)).expect("renders");
    assert!(rms(&a) > 0.001);
    let differing = a.iter().zip(&b).filter(|(x, y)| x != y).count();
    let relative = (a.iter().zip(&b).map(|(x, y)| f64::from(x - y).powi(2)).sum::<f64>()
        / a.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>())
    .sqrt();
    assert!(differing * 2 > a.len(), "{differing} of {} samples differ", a.len());
    assert!(relative > 0.05, "relative difference {relative}");
}

#[test]
fn a_song_without_a_playable_clip_is_refused() {
    let library = with_song(120.0, 0, &[]);
    assert!(offline::render_song(&library, 0, &setup(1)).is_none());
}

#[test]
fn the_song_export_follows_the_song_loop() {
    // The demo song is 66 measures; its loop shortened to 2.
    let mut library = library();
    library.songs[0].loop_measures = Some(2.0);
    let (left, _) = offline::render_song(&library, 0, &setup(1)).expect("renders");
    assert_eq!(left.len(), 4 * EXPORT_RATE as usize);
}

// ─── a kit change, a cold start ─────────────────────────────────────────────

/// The sample of `sound`, as (kit, key).
fn sample_of(bank: &SampleBank, sound: &TrackSound) -> Option<(String, String)> {
    match sound {
        TrackSound::Sample(i) => bank.get(*i).map(|s| (s.kit.clone(), s.sample.key.clone().unwrap_or_default())),
        _ => None,
    }
}

#[test]
fn a_kit_change_while_playing_reassigns_every_auto_track() {
    let library = library();
    let p = library.patterns.iter().position(|p| p.id == "slrock").expect("slrock");
    let pattern = &library.patterns[p];
    let bank = bank();
    let (mut controller, mut audio) = controller_of(bank.clone(), SynthPresets::default(), 5);
    controller.set_kit("a");
    // Cold start: every track has a sound before anything played.
    for t in 0..pattern.tracks.len() {
        assert_eq!(sample_of(&bank, &controller.track_sound(&library, p, t)).map(|s| s.0).as_deref(), Some("a"));
    }
    controller.play(&library, Mode::Pattern(p));
    // A beat at 115 bpm is about 4200 frames: the first pass sounds.
    let frames = |callbacks: usize| callbacks * CALLBACK_FRAMES;
    assert!(rms(&run(&mut controller, &mut audio, &library, frames(40), CALLBACK_FRAMES)) > 0.0);
    let before = controller.position().expect("playing");

    controller.set_kit("b");
    // Two passes later (4 beats each, about 66 callbacks), still playing, on.
    assert!(rms(&run(&mut controller, &mut audio, &library, frames(140), CALLBACK_FRAMES)) > 0.0);
    assert!(controller.is_playing());
    assert!(controller.position().expect("playing").pass > before.pass);
    for (t, track) in pattern.tracks.iter().enumerate() {
        assert!(track.auto_assign);
        let (kit, key) = sample_of(&bank, &controller.track_sound(&library, p, t)).expect("a sample");
        assert_eq!(kit, "b", "track {} plays {key} of kit {kit}", track.name);
    }
}

// ─── song playback ──────────────────────────────────────────────────────────

#[test]
fn starting_a_song_makes_every_pattern_it_plays_audible() {
    let library = library();
    let bank = bank();
    let (mut controller, mut audio) = controller_of(bank.clone(), SynthPresets::default(), 5);
    controller.set_kit("a");
    controller.play(&library, Mode::Song(0));
    // A measure at 120 bpm = 16000 frames: two measures.
    assert!(rms(&run(&mut controller, &mut audio, &library, 32_000, CALLBACK_FRAMES)) > 0.0);
    assert_eq!(controller.mode(), Mode::Song(0));
    assert!(controller.position().expect("playing").pass >= 1, "the song advances");
    // Every pattern of the song, not only the selected one, has its sounds.
    for clip in &library.songs[0].clips {
        let p = library.patterns.iter().position(|p| p.id == clip.pattern_id).expect("known pattern");
        for (t, track) in library.patterns[p].tracks.iter().enumerate() {
            let sound = controller.track_sound(&library, p, t);
            assert_ne!(sound, TrackSound::None, "{} track {} is silent", clip.pattern_id, track.name);
        }
    }
}

// ─── a live session ─────────────────────────────────────────────────────────

/// Every key of kit `a`, silent.
fn silent_bank() -> Arc<SampleBank> {
    let samples = KEYS
        .iter()
        .map(|key| BankSample {
            kit: "a".into(),
            sample: KitSample { key: Some((*key).into()), path: format!("silent/{key}.wav"), ..Default::default() },
            buffer: SampleBuffer::mono(vec![0.0; 400], 8000).into(),
        })
        .collect();
    Arc::new(SampleBank::from_samples(samples))
}

#[test]
fn a_live_session_from_audition_to_stop() {
    let library = library();
    let rock = library.patterns.iter().position(|p| p.id == "rock").expect("rock");
    let slrock = library.patterns.iter().position(|p| p.id == "slrock").expect("slrock");
    let loud = bank();
    let first_bank = Arc::downgrade(&loud);
    let (mut controller, mut audio) = controller_of(loud, synths(), 7);
    assert_eq!(audio.sample_rate(), 8000.0);
    // The first kit of the bank until another is chosen.
    assert_eq!(controller.kit(), "a");
    assert_eq!(controller.bank().samples().len(), 2 * KEYS.len());

    // Stopped: a sample of the kit browser sounds, the transport does not move.
    controller.audition_sample(0, 0.0);
    controller.audition_sample(999, 0.0); // no such sample: nothing
    assert!(peak(&run(&mut controller, &mut audio, &library, 2048, CALLBACK_FRAMES)) > 0.05);
    assert_eq!(controller.position(), None);
    assert_eq!(controller.tick(), None);

    // Playing: the meters and the scope follow the sound.
    controller.play(&library, Mode::Pattern(rock));
    assert!(controller.is_playing());
    let playing = run(&mut controller, &mut audio, &library, 8000, CALLBACK_FRAMES);
    assert!(rms(&playing) > 0.001);
    assert!(controller.levels().iter().any(|&level| level > 0.0));
    let mut scope = [0.0; ordrumbox_engine::SCOPE_SAMPLE_COUNT];
    controller.scope(&mut scope);
    assert!(scope.iter().any(|&s| s != 0.0));

    // The master gain at 0 fades the bus out (an exponential ramp: 60 dB down within
    // a second); back to 1, it sounds again.
    controller.set_master(MasterSettings { master: 0.0, ..MasterSettings::default() });
    assert_eq!(controller.master().master, 0.0);
    run(&mut controller, &mut audio, &library, 8000, CALLBACK_FRAMES);
    assert!(peak(&run(&mut controller, &mut audio, &library, 8000, CALLBACK_FRAMES)) < peak(&playing) * 1e-3);
    controller.set_master(MasterSettings::default());
    assert!(rms(&run(&mut controller, &mut audio, &library, 16_000, CALLBACK_FRAMES)) > 0.001);

    // A synth edit rebuilds the pass playing: it goes on from where it was.
    let before = controller.position().expect("playing");
    controller.set_synths(&library, synths());
    run(&mut controller, &mut audio, &library, 256, CALLBACK_FRAMES);
    let after = controller.position().expect("playing");
    assert_eq!(after.pass, before.pass);
    assert_eq!(after.frame, before.frame + 256);

    // Another pattern takes over at the next pass.
    controller.select_pattern(slrock);
    assert_eq!(controller.mode(), Mode::Pattern(slrock));
    let pass = after.pass;
    while controller.position().expect("playing").pass == pass {
        run(&mut controller, &mut audio, &library, 256, CALLBACK_FRAMES);
    }
    let tick = controller.tick().expect("playing");
    run(&mut controller, &mut audio, &library, 2048, CALLBACK_FRAMES);
    assert!(controller.tick().expect("playing") > tick, "the transport moves on");

    // A reload of the samples: the engine switches on its next callback, and the
    // UI lets the bank it played go at the update after.
    controller.set_bank(&library, silent_bank());
    run(&mut controller, &mut audio, &library, 256, CALLBACK_FRAMES);
    assert!(first_bank.upgrade().is_some(), "dropped before the engine switched");
    run(&mut controller, &mut audio, &library, 256, CALLBACK_FRAMES);
    assert!(first_bank.upgrade().is_none(), "the replaced bank is still held");
    // Only the tails of the strips are left, and they die out.
    run(&mut controller, &mut audio, &library, 8000, CALLBACK_FRAMES);
    assert!(peak(&run(&mut controller, &mut audio, &library, 8000, CALLBACK_FRAMES)) < peak(&playing) * 1e-3);

    // Stopped: nothing is posted any more.
    controller.stop();
    run(&mut controller, &mut audio, &library, 256, CALLBACK_FRAMES);
    assert!(!controller.is_playing());
    assert_eq!(controller.position(), None);
    assert_eq!(controller.pending_pass(), None);
}
