use super::host::MAX_CUTOFF;
use super::*;
use crate::midi::Target;
use crate::midi_clock::ClockMessage;
use crate::pass::SynthStart;
use ordrumbox_core::midi_keys::DRUM_CHANNEL;
use ordrumbox_core::steps::TICK;
use ordrumbox_dsp::{SampleBuffer, SynthPatch, VoiceStart};
use ordrumbox_test_support::peak;

mod going_on;
mod surface;

const RATE: f32 = 48_000.0;

fn bank() -> Arc<SampleBank> {
    let buffer = SampleBuffer::mono(vec![1.0; 100], 48_000);
    let instrument = crate::kit::KitSample {
        key: Some("K".into()),
        display_name: "k".into(),
        path: "k".into(),
        decay_ms: Some(10_000.0),
        ..Default::default()
    };
    Arc::new(SampleBank::from_samples(vec![crate::kit::BankSample {
        kit: "x".into(),
        sample: instrument,
        buffer: buffer.into(),
    }]))
}

/// The bank's sample started at full level on `track`.
fn sample_voice(track: usize) -> VoiceStart {
    VoiceStart {
        sample: 0,
        track,
        ratio: 1.0,
        peak: 1.0,
        decay_seconds: 10.0,
        pan: 0.0,
        delay_frames: 0,
        length_seconds: 0.0,
        shape: Default::default(),
    }
}

fn sample_event(frame: u64) -> Event {
    Event {
        frame,
        sound: Sound::Sample(sample_voice(0)),
        note_pan: 0.0,
        mono: true,
        choke_group: None,
        velocity: 1.0,
        note: None,
        note_frames: 0,
        lock: None,
        place: None,
        is_key_only: false,
    }
}

fn pass(number: u64, frames: &[u64], length: u64) -> Arc<Pass> {
    let events = frames.iter().map(|&frame| sample_event(frame)).collect();
    Arc::new(Pass {
        number,
        frames: length,
        ticks: TICK,
        events,
        strips: vec![StripSettings::default()],
        ..Pass::default()
    })
}

/// An engine whose one sample is a second at full scale: a note of it sounds
/// at one level until it is cut.
fn long_sample_engine() -> Engine {
    let mut engine = engine();
    engine.bank = Arc::new(SampleBank::from_samples(vec![crate::kit::BankSample {
        buffer: SampleBuffer::mono(vec![1.0; 48_000], 48_000).into(),
        ..engine.bank.samples()[0].clone()
    }]));
    engine
}

/// A note of the long sample on `track`, in `choke_group`, not mono.
fn choke_note(frame: u64, track: usize, choke_group: Option<u8>) -> Event {
    let mut event = Event { mono: false, choke_group, ..sample_event(frame) };
    if let Sound::Sample(voice) = &mut event.sound {
        voice.track = track;
    }
    event
}

/// A note of synth patch 0 on track 0 at `frame`, `length` seconds long.
fn synth_event(frame: u64, length: f64) -> Event {
    Event {
        sound: Sound::Synth(SynthStart { track: 0, patch: 0, length_seconds: length, sample: None }),
        mono: false,
        ..sample_event(frame)
    }
}

/// A second-long pass of `events` on `strips`, a beat of ticks.
fn second_pass(events: Vec<Event>, strips: Vec<StripSettings>) -> Pass {
    Pass { frames: 48_000, ticks: TICK, events, strips, ..Pass::default() }
}

/// An engine with the master bus out of the way (its stages off but the limiter, unity gain).
fn engine() -> Engine {
    let mut engine = Engine::new(RATE, bank());
    engine.set_master(MasterSettings {
        bypass: 1.0,
        lowcut_on: 0.0,
        saturation_on: 0.0,
        presence_on: 0.0,
        ..MasterSettings::default()
    });
    engine.master_current = engine.master_target;
    engine
}

fn render(engine: &mut Engine, frames: usize) -> Vec<f32> {
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    engine.render(&mut l, &mut r);
    l
}

/// What the strips give, all together, on the frames they play: the mix
/// comes out of the master bus late.
fn render_strips(engine: &mut Engine, frames: usize) -> Vec<f32> {
    let split = std::mem::replace(&mut engine.host.split, EVERY_TRACK);
    let mut strips = vec![0.0; frames];
    engine.render_split(&mut vec![0.0; frames], &mut vec![0.0; frames], |_, at, left, _| {
        for (sum, s) in strips[at..].iter_mut().zip(left) {
            *sum += s;
        }
    });
    engine.host.split = split;
    strips
}

/// Frame before each note's first sound (an attack starts from 0): the
/// signal rises after 16 quiet frames (the strip filter's ringing at the
/// end of a note is not an onset).
fn onsets(signal: &[f32]) -> Vec<usize> {
    let quiet = |i: usize| signal[i.saturating_sub(16)..i].iter().all(|s| s.abs() < 1e-4);
    (1..signal.len()).filter(|&i| quiet(i) && signal[i].abs() >= 1e-4).map(|i| i - 1).collect()
}

#[test]
fn events_start_on_their_frame_across_quanta_and_passes() {
    let mut engine = engine();
    engine.play(pass(0, &[3, 700], 1000));
    assert_eq!(engine.wants_pass(), Some(1));
    engine.queue(pass(1, &[10], 1000));
    let signal = render_strips(&mut engine, 1500);
    assert_eq!(onsets(&signal), [3, 700, 1010]);
    assert_eq!(engine.position(), Some(Position { pass: 1, frame: 500, frames: 1000 }));
}

#[test]
fn late_next_pass_replays_the_current_one() {
    let mut engine = engine();
    engine.play(pass(0, &[0], 200));
    let signal = render_strips(&mut engine, 450);
    assert_eq!(onsets(&signal), [0, 200, 400]);
    assert_eq!(engine.position().map(|p| p.pass), Some(2));
    engine.queue(pass(1, &[0], 200)); // stale: ignored
    assert_eq!(engine.wants_pass(), Some(3));
}

#[test]
fn stop_releases_the_voices() {
    let mut engine = long_sample_engine();
    engine.play(pass(0, &[0], 48_000));
    render(&mut engine, 1000);
    engine.stop();
    let tail = render(&mut engine, 2000);
    assert!(tail[0].abs() > 0.1 && tail[1500].abs() < 1e-6);
    assert!(!engine.is_playing() && engine.position().is_none());
}

#[test]
fn panic_cuts_every_voice_and_the_pass_plays_on() {
    let mut engine = long_sample_engine();
    engine.play(pass(0, &[0], 48_000));
    assert!(peak(&render(&mut engine, 1000)) > 0.5, "the sample sounds");
    engine.panic();
    let after = render(&mut engine, 1000);
    assert_eq!(engine.voices.iter().filter(|v| v.is_active()).count(), 0);
    assert_eq!(peak(&after[LANDING_FRAMES..]), 0.0, "silent at once");
    assert!(engine.is_playing(), "the pass is untouched");
    assert_eq!(engine.position().map(|p| p.pass), Some(0));
}

/// The frames a sound cut by a PANIC takes to land on 0: 5 ms.
const LANDING_FRAMES: usize = 240;

#[test]
fn panic_cuts_the_tails_of_every_echo_and_reverb_without_a_click() {
    let room = StripSettings { reverb_mix: 0.8, ..StripSettings::default() };
    let delay = StripSettings { delay_mix: 0.8, delay_feedback: 0.9, ..StripSettings::default() };
    let echo = StripSettings { echo_send: 1.0, ..StripSettings::default() };
    let reverb = StripSettings { reverb_send: 1.0, ..StripSettings::default() };
    for (strip, is_binaural) in [(room, false), (delay, false), (echo, false), (reverb, false), (delay, true)] {
        let mut engine = engine();
        engine.set_binaural(is_binaural);
        engine.play(Arc::new(second_pass(vec![sample_event(0)], vec![strip])));
        render(&mut engine, 1000);
        engine.stop();
        // The note is over: what is heard is the tail (the echo comes after 0.75 s).
        let tail = render(&mut engine, 60_000);
        assert!(peak(&tail[1000..]) > 1e-4, "a tail: {strip:?}");
        engine.panic();
        let after = render(&mut engine, 96_000);
        assert_eq!(peak(&after[LANDING_FRAMES..]), 0.0, "{strip:?}");
        let last = tail[tail.len() - 1];
        assert!((after[0] - last).abs() <= last.abs() / LANDING_FRAMES as f32 * 1.01, "no step: {last} {}", after[0]);
    }
}

#[test]
fn a_loud_sound_started_again_right_after_a_panic_stays_under_full_scale() {
    let mut engine = long_sample_engine();
    // Four notes at once: the master's limiter holds them.
    let loud = Arc::new(second_pass(vec![choke_note(0, 0, None); 4], vec![StripSettings::default()]));
    engine.play(loud.clone());
    let before = render(&mut engine, 512);
    assert!(before[before.len() - 1].abs() > 0.85, "a loud sound is cut: {}", before[before.len() - 1]);
    engine.panic();
    engine.play(loud);
    let after = peak(&render(&mut engine, 512));
    assert!(after > 0.85 && after <= 1.0, "peak {after}");
}

#[test]
fn a_key_a_solo_silences_is_not_heard_on_the_strip_an_audition_opens() {
    let mut engine = engine();
    let key = Event { is_key_only: true, ..sample_event(5000) };
    engine.play(Arc::new(second_pass(vec![key], vec![StripSettings { volume: 0.0, ..StripSettings::default() }])));
    render(&mut engine, 100);
    engine.preview(&pass(0, &[0], 1000));
    assert_eq!(engine.channels[0].target.volume, 1.0, "the audition is heard");
    assert_eq!(peak(&render(&mut engine, 6000)[4000..]), 0.0, "the key is not");
}

#[test]
fn a_silent_strip_outputs_nothing() {
    let mut engine = engine();
    let mut muted = (*pass(0, &[0], 1000)).clone();
    muted.strips[0].volume = 0.0;
    engine.play(Arc::new(muted));
    assert!(render(&mut engine, 500).iter().all(|&s| s == 0.0));
}

/// The tracks of `playing` play the same long sample at frame 0 through two
/// strips, the second of which ducks fully by the key `keys` gives it. The
/// left output's level, once the ducking has settled.
fn ducked_level(playing: &[usize], keys: Vec<Option<usize>>) -> f32 {
    let mut engine = long_sample_engine();
    let events =
        playing.iter().map(|&track| Event { sound: Sound::Sample(sample_voice(track)), ..sample_event(0) }).collect();
    let ducked = StripSettings { duck_amount: 1.0, ..StripSettings::default() };
    engine.play(Arc::new(Pass { keys, ..second_pass(events, vec![StripSettings::default(), ducked]) }));
    peak(&render(&mut engine, 9_600)[9_000..])
}

/// The tracks whose voices still sound once track 0 (in `first`'s choke group)
/// started a long sample at frame 0 and track 1 (in `second`'s) another at frame 1000.
fn sounding_after(first: Option<u8>, second: Option<u8>) -> Vec<usize> {
    let mut engine = long_sample_engine();
    let events = vec![choke_note(0, 0, first), choke_note(1000, 1, second)];
    engine.play(Arc::new(second_pass(events, vec![StripSettings::default(); 2])));
    render(&mut engine, 4000);
    let mut tracks: Vec<usize> = engine.voices.iter().filter(|v| v.is_active()).map(SampleVoice::track).collect();
    tracks.sort_unstable();
    tracks
}

#[test]
fn a_note_cuts_the_tracks_of_its_choke_group() {
    assert_eq!(sounding_after(Some(1), Some(1)), [1], "the second track cuts the first");
    assert_eq!(sounding_after(Some(1), Some(2)), [0, 1], "another group cuts nothing");
    assert_eq!(sounding_after(None, Some(1)), [0, 1], "a track in no group is not cut");
    assert_eq!(sounding_after(Some(1), None), [0, 1], "a track in no group cuts nothing");
}

/// Frame of the cutting note of [`choke_render`], 50 ms in.
const CUT_FRAME: u64 = 2400;
/// Frames rendered by [`choke_render`]: the synth's 0.1 s release and some.
const CHOKE_RENDER_FRAMES: usize = 12_000;

/// What is heard when track 0 plays `first` (a long sample or a long synth
/// note, in its choke group) at frame 0, and track 1, in `cutting`, a note
/// on a silent strip at [`CUT_FRAME`]: the output is track 0's alone.
fn choke_render(first: Event, cutting: Option<u8>) -> Vec<f32> {
    let mut engine = long_sample_engine();
    let silent = StripSettings { volume: 0.0, ..StripSettings::default() };
    let events = vec![first, choke_note(CUT_FRAME, 1, cutting)];
    let patches = vec![SynthPatch { peak: 0.5, volume: 1.0, ..SynthPatch::default() }];
    engine.play(Arc::new(Pass { patches, ..second_pass(events, vec![StripSettings::default(), silent]) }));
    render(&mut engine, CHOKE_RENDER_FRAMES)
}

/// A synth note of track 0 held a second, in `choke_group`.
fn synth_choke_note(choke_group: Option<u8>) -> Event {
    Event { choke_group, ..synth_event(0, 1.0) }
}

/// The largest step from one frame to the next in `signal`: a click is a big one.
fn largest_step(signal: &[f32]) -> f32 {
    signal.windows(2).fold(0.0_f32, |step, w| step.max((w[1] - w[0]).abs()))
}

#[test]
fn a_choked_sample_fades_to_silence_without_a_click() {
    let cut = CUT_FRAME as usize;
    let choked = choke_render(choke_note(0, 0, Some(1)), Some(1));
    let held = choke_render(choke_note(0, 0, Some(1)), Some(2));
    assert!(peak(&choked[cut / 2..cut]) > 0.5, "the sample sounds before the cut");
    assert_eq!(choked[..cut], held[..cut], "nothing changes before the cut");
    // The voice's release is 15 ms (720 frames): silent well within 30 ms.
    assert!(peak(&choked[cut + 1440..]) < 1e-4, "silent after the cut: {}", peak(&choked[cut + 1440..]));
    // A hard cut would step by the whole level; the release steps by under 1 %.
    let step = largest_step(&choked[cut - 64..cut + 1440]);
    assert!(step < 0.02, "the cut fades, it does not click: a step of {step}");
    assert!(peak(&held[CHOKE_RENDER_FRAMES - 1200..]) > 0.5, "another group leaves it sounding");
    assert_eq!(held, choke_render(choke_note(0, 0, Some(1)), None), "another group is no group");
    assert_eq!(choke_render(choke_note(0, 0, None), Some(1)), held, "a track in no group is never cut");
}

#[test]
fn a_choked_synth_note_releases_to_silence() {
    let cut = CUT_FRAME as usize;
    let choked = choke_render(synth_choke_note(Some(3)), Some(3));
    let held = choke_render(synth_choke_note(Some(3)), Some(4));
    assert!(peak(&choked[cut / 2..cut]) > 0.05, "the synth sounds before the cut");
    assert_eq!(choked[..cut], held[..cut], "nothing changes before the cut");
    // Released at the cut with the patch's 0.1 s release (4800 frames).
    let tail = cut + 4800 + 600;
    assert!(peak(&choked[tail..]) < 1e-4, "silent after its release: {}", peak(&choked[tail..]));
    assert!(peak(&held[tail..]) > 0.05, "another group leaves it sounding");
}

#[test]
fn a_strip_ducks_by_the_key_track_it_is_given() {
    let alone = ducked_level(&[0], vec![]);
    let free = ducked_level(&[0, 1], vec![]);
    assert!(free > alone * 1.3, "both tracks are louder than one: {free} against {alone}");
    // Keyed by the first track, which plays, the second is ducked away.
    let keyed = ducked_level(&[0, 1], vec![None, Some(0)]);
    assert!((keyed - alone).abs() < alone * 0.02, "{keyed} against {alone}");
    // Keyed by a track that is silent, or by one past the strips: no ducking.
    for (playing, keys) in [(&[1][..], vec![None, Some(0)]), (&[0, 1][..], vec![None, Some(7)])] {
        let level = ducked_level(playing, keys);
        let expected = if playing.len() == 1 { alone } else { free };
        assert!((level - expected).abs() < expected * 0.02, "{level} against {expected}");
    }
}

#[test]
fn the_host_mix_mutes_scales_and_pans_tracks_and_scales_the_master() {
    // The peak of the left output once `settle` frames are past.
    let level = |mix: HostMix, settle: usize| {
        let mut engine = long_sample_engine();
        engine.set_host_mix(mix);
        engine.play(pass(0, &[0], 48_000));
        peak(&render(&mut engine, settle + 128)[settle..])
    };
    let mixed = |change: fn(&mut HostMix)| {
        let mut mix = HostMix::default();
        change(&mut mix);
        mix
    };
    let full = level(HostMix::default(), 2000);
    assert!(full > 0.1);
    assert_eq!(level(mixed(|m| m.muted = 0b1), 0), 0.0, "a muted track is silent from the start");
    assert_eq!(level(mixed(|m| m.muted = 0b10), 2000), full, "another track's mute changes nothing");
    // The master's 20 ms ramp has settled after 0.25 s.
    assert!((level(mixed(|m| m.gain = 0.5), 12_000) / level(HostMix::default(), 12_000) - 0.5).abs() < 1e-3);
    let half = level(mixed(|m| m.tracks[0].gain = 0.5), 2000);
    assert!((half / full - 0.5).abs() < 1e-3, "a track's gain scales it: {half} / {full}");
    assert_eq!(level(mixed(|m| m.tracks[1].gain = 0.0), 2000), full, "another track's gain changes nothing");
    assert!(level(mixed(|m| m.tracks[0].pan = 1.0), 0) < 1e-3, "panned right, from the start");
}

#[test]
fn a_split_track_leaves_the_mix_for_an_output_of_its_own() {
    let frames = 400;
    let rendered = |split: u64| {
        let mut engine = engine();
        engine.set_host_mix(HostMix { split, ..HostMix::default() });
        engine.play(pass(0, &[0], 48_000));
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        let mut own = vec![0.0; frames];
        engine.render_split(&mut left, &mut right, |track, at, l, _| {
            assert_eq!(track, 0);
            own[at..at + l.len()].copy_from_slice(l);
        });
        (left, own, engine.peaks()[0], engine.latency_frames())
    };
    let (mixed, none, peak, _) = rendered(0b10);
    assert!(mixed.iter().any(|&s| s != 0.0) && none.iter().all(|&s| s == 0.0), "another track's split");
    let (main, own, own_peak, late) = rendered(0b1);
    assert!(main.iter().all(|&s| s == 0.0), "nothing of it is left in the mix");
    // The master bus is bypassed at unity gain: the same samples, across quanta, late by its limiter.
    assert_eq!(own[..frames - late], mixed[late..]);
    assert_eq!(own_peak, peak, "its meter still moves");
}

#[test]
fn the_live_mix_moves_the_cutoff_and_sends_of_its_tracks_and_leaves_the_rest() {
    let target = StripSettings { cutoff: 1000.0, echo_send: 0.5, ..StripSettings::default() };
    let none = HostMix::default();
    assert_eq!(none.strip(&target, 0, 1.0), target, "the defaults change nothing");
    let mut live = HostMix::default();
    live.tracks[0] = HostTrack { cutoff_octaves: 1.0, echo_send: 0.75, reverb_send: 0.25, ..HostTrack::default() };
    let s = live.strip(&target, 0, live.tracks[0].cutoff_octaves.exp2());
    assert_eq!(s.cutoff, 2000.0);
    assert_eq!((s.echo_send, s.reverb_send), (1.0, 0.25), "sends kept within 0 to 1");
    assert_eq!(live.strip(&target, 1, 1.0), target, "another track changes nothing");
    assert_eq!(live.strip(&target, 0, 8.0_f32.exp2()).cutoff, MAX_CUTOFF);
}

#[test]
fn synth_notes_play_for_their_length() {
    let mut engine = engine();
    let patch = SynthPatch { peak: 0.5, volume: 1.0, ..SynthPatch::default() };
    let event = synth_event(64, 0.01);
    let pass = Pass { patches: vec![patch], ..second_pass(vec![event], vec![StripSettings::default()]) };
    engine.play(Arc::new(pass));
    let signal = render_strips(&mut engine, 24_000);
    assert!(signal[..64].iter().all(|&s| s == 0.0) && signal[65] != 0.0, "starts on frame 64");
    // Released after 10 ms, with a 0.1 s release.
    assert!(signal[64 + 480 + 4800 + 200..].iter().all(|s| s.abs() < 1e-6));
    assert!(engine.synths.iter().all(|s| !s.is_active()));
}

/// Two notes of `patch` on one track, at frames 64 and 4800, the first
/// `first_seconds` long: the engine after 9600 frames, and the signal.
fn two_notes(patch: SynthPatch, first_seconds: f64) -> (Engine, Vec<f32>) {
    let mut engine = engine();
    let events = vec![synth_event(64, first_seconds), synth_event(4_800, 1.0)];
    let pass = Pass { patches: vec![patch], ..second_pass(events, vec![StripSettings::default()]) };
    engine.play(Arc::new(pass));
    let signal = render(&mut engine, 9_600);
    (engine, signal)
}

/// Active synth voices after two notes of `voice_mode` on one track, the
/// second at frame 4800, while the first is held.
fn voices_after_two_notes(voice_mode: ordrumbox_dsp::synth::patch::VoiceMode) -> usize {
    let patch = SynthPatch { peak: 0.5, volume: 1.0, voice_mode, glide_seconds: 0.05, ..SynthPatch::default() };
    let (engine, signal) = two_notes(patch, 1.0);
    assert!(signal[4_800..].iter().any(|s| s.abs() > 0.01), "the second note sounds");
    engine.synths.iter().filter(|s| s.is_active()).count()
}

#[test]
fn a_legato_note_touching_the_one_before_does_not_attack_again() {
    use ordrumbox_dsp::synth::patch::{Adsr, VoiceMode};
    let envelope = Adsr { attack: 0.0, decay: 0.01, sustain: 0.2, release: 0.05 };
    let patch = SynthPatch { peak: 0.5, volume: 1.0, voice_mode: VoiceMode::Legato, envelope, ..SynthPatch::default() };
    // The first note ends a fraction of a frame before or after the second starts.
    for off_frames in [-0.4, 0.0, 0.4] {
        let first_seconds = (4_800.0 - 64.0 + off_frames) / f64::from(RATE);
        let (_, signal) = two_notes(patch, first_seconds);
        let (held, after) = (peak(&signal[4_300..4_800]), peak(&signal[4_800..5_300]));
        assert!(after < held * 1.5, "{off_frames}: {held} then {after}");
    }
}

#[test]
fn a_legato_note_after_a_release_attacks_again() {
    use ordrumbox_dsp::synth::patch::{Adsr, VoiceMode};
    let envelope = Adsr { attack: 0.0, decay: 0.01, sustain: 0.2, release: 0.5 };
    let patch = SynthPatch { peak: 0.5, volume: 1.0, voice_mode: VoiceMode::Legato, envelope, ..SynthPatch::default() };
    let (_, signal) = two_notes(patch, 0.05);
    let (held, after) = (peak(&signal[1_800..2_400]), peak(&signal[4_800..5_300]));
    assert!(after > held * 1.5, "{held} then {after}");
}

#[test]
fn a_mono_track_leaves_the_notes_of_the_others() {
    use ordrumbox_dsp::synth::patch::VoiceMode;
    let mono = SynthPatch { voice_mode: VoiceMode::Mono, ..SynthPatch::default() };
    let other = Sound::Synth(SynthStart { track: 1, patch: 1, length_seconds: 1.0, sample: None });
    let events = vec![synth_event(0, 1.0), Event { sound: other, ..synth_event(0, 1.0) }, synth_event(4_800, 1.0)];
    let mut engine = engine();
    let patches = vec![mono, SynthPatch::default()];
    engine.play(Arc::new(Pass { patches, ..second_pass(events, vec![StripSettings::default(); 2]) }));
    render(&mut engine, 24_000);
    let mut tracks: Vec<usize> = engine.synths.iter().filter(|v| v.is_active()).map(SynthVoice::track).collect();
    tracks.sort_unstable();
    assert_eq!(tracks, [0, 1]);
}

#[test]
fn a_mono_or_legato_track_plays_one_voice() {
    use ordrumbox_dsp::synth::patch::VoiceMode;
    assert_eq!(voices_after_two_notes(VoiceMode::Poly), 2);
    assert_eq!(voices_after_two_notes(VoiceMode::Mono), 1);
    assert_eq!(voices_after_two_notes(VoiceMode::Legato), 1);
}

#[test]
fn master_bus_limits_the_output() {
    let mut engine = Engine::new(RATE, bank());
    let mut loud = (*pass(0, &[0, 50], 1000)).clone();
    loud.strips[0].volume = 2.0;
    engine.play(Arc::new(loud));
    assert!(render(&mut engine, 1000).iter().all(|s| s.abs() <= 1.0));
}

/// A keymap with one event on track 0, going to `target`.
fn keymap(target: Target) -> Arc<KeyMap> {
    let pass = (*pass(0, &[0], 1)).clone();
    Arc::new(KeyMap::new(pass, &[Some(target)]))
}

/// `pass` with each event sending the note of the same index in `notes`, a 16th of 100 frames.
fn sending(pass: Arc<Pass>, notes: &[MidiNote]) -> Arc<Pass> {
    let mut pass = (*pass).clone();
    for (event, &note) in pass.events.iter_mut().zip(notes) {
        event.note = Some(note);
        event.note_frames = 100;
    }
    Arc::new(pass)
}

const KICK: MidiNote = MidiNote { channel: DRUM_CHANNEL, key: 36 };

fn notes(engine: &mut Engine, block_start: u64, frames: usize) -> Vec<(u32, u8, Option<f32>)> {
    let mut notes = Vec::new();
    engine.take_notes(block_start, frames, |n| {
        assert_eq!(n.note.channel, DRUM_CHANNEL);
        notes.push((n.frame, n.note.key, n.velocity));
    });
    notes
}

/// Frames of `signal` that sound.
fn sounding(signal: &[f32]) -> usize {
    signal.iter().filter(|s| s.abs() > 1e-6).count()
}

#[test]
fn a_live_note_starts_on_its_frame_at_its_velocity() {
    let mut engine = engine();
    engine.trigger(DRUM_CHANNEL, 36, 1.0, 10);
    assert!(render_strips(&mut engine, 256).iter().all(|&s| s == 0.0), "no keymap: nothing plays");
    engine.set_keymap(keymap(Target::Drum(36)));
    engine.trigger(DRUM_CHANNEL, 37, 1.0, 0);
    engine.trigger(DRUM_CHANNEL, 36, 1.0, 200);
    let loud = render_strips(&mut engine, 512);
    assert_eq!(onsets(&loud), [200], "frame 200, across quanta; key 37 plays nothing");

    engine.trigger(DRUM_CHANNEL, 36, 1.0, 300);
    engine.trigger(DRUM_CHANNEL, 36, 1.0, 20);
    let clocks: Vec<u64> = engine.live.iter().map(|n| n.clock).collect();
    assert_eq!(clocks, [1068, 1068], "a note never starts before the one before it");

    let mut quiet = self::engine();
    quiet.set_keymap(keymap(Target::Drum(36)));
    quiet.trigger(3, 36, 0.5, 200);
    let soft = render_strips(&mut quiet, 512);
    assert!((soft[300] / loud[300] - 0.5).abs() < 1e-4, "half the velocity, half the level, from any channel");
}

#[test]
fn a_live_note_on_a_tracks_channel_plays_it_at_the_notes_pitch() {
    let length = |channel: u8, key: u8| {
        let mut engine = engine();
        engine.set_keymap(keymap(Target::Melodic { channel: 2, root: 48.0 }));
        engine.trigger(channel, key, 1.0, 0);
        sounding(&render(&mut engine, 512))
    };
    let (root, octave) = (length(2, 48), length(2, 60));
    assert!(root > 100, "the sample's 100 frames and a release: {root}");
    assert!((root - octave).abs_diff(50) <= 2, "an octave up, twice as fast: 50 frames of the sample, not 100");
    assert_eq!(length(DRUM_CHANNEL, 48), 0, "not on the drum channel");
}

#[test]
fn notes_go_out_on_their_key_and_end_a_16th_later_or_at_stop() {
    let mut engine = engine();
    engine.play(sending(pass(0, &[3, 700], 1000), &[KICK, KICK]));
    render(&mut engine, 512);
    assert_eq!(notes(&mut engine, 0, 512), [(3, 36, Some(1.0)), (103, 36, None)]);
    render(&mut engine, 256);
    engine.stop();
    assert_eq!(notes(&mut engine, 512, 256), [(188, 36, Some(1.0)), (255, 36, None)], "ended at stop");
}

#[test]
fn a_note_struck_again_ends_first_and_a_muted_track_sends_none() {
    let mut engine = engine();
    let played = sending(pass(0, &[3, 50], 1000), &[KICK, KICK]);
    engine.play(played.clone());
    render(&mut engine, 128);
    assert_eq!(notes(&mut engine, 0, 128), [(3, 36, Some(1.0)), (50, 36, None), (50, 36, Some(1.0))]);

    let mut muted = self::engine();
    muted.set_host_mix(HostMix { muted: 0b1, ..HostMix::default() });
    muted.play(played);
    render(&mut muted, 128);
    assert_eq!(notes(&mut muted, 0, 128), []);
}

#[test]
fn notes_go_out_on_their_channel_and_pitch_each_held_on_its_own() {
    let mut engine = engine();
    let (c, e, d) =
        (MidiNote { channel: 2, key: 48 }, MidiNote { channel: 2, key: 52 }, MidiNote { channel: 3, key: 48 });
    engine.play(sending(pass(0, &[0, 10, 20, 30], 1000), &[c, e, d, c]));
    render(&mut engine, 256);
    let mut sent = Vec::new();
    engine.take_notes(0, 256, |n| sent.push((n.frame, n.note.channel, n.note.key, n.velocity.is_some())));
    assert_eq!(
        sent,
        [(0, 2, 48, true), (10, 2, 52, true), (20, 3, 48, true), (30, 2, 48, false), (30, 2, 48, true),]
            .into_iter()
            .chain([(110, 2, 52, false), (120, 3, 48, false), (130, 2, 48, false)])
            .collect::<Vec<_>>(),
        "only the same channel and key ends a note early"
    );
}

#[test]
fn a_followed_transport_goes_on_only_while_it_plays() {
    let host = HostTransport { playing: true, bpm: 120.0, beat: -1.0 };
    assert!(!host.rolling(), "a pre-roll");
    assert_eq!(host.after(0.75).beat, 0.5, "two beats a second");
    assert!(host.after(0.75).rolling());
    assert_eq!(HostTransport { playing: false, ..host }.after(0.75).beat, -1.0);
}

#[test]
fn follow_seeks_inside_the_pass_and_tells_another_pass() {
    // `pass` lasts one beat (`TICK` ticks) in 10000 frames.
    let mut engine = engine();
    assert!(!engine.follow(0.0, 64), "stopped");
    engine.play(pass(0, &[0, 6000], 10_000));
    assert!(engine.follow(0.001, 64), "10 frames off: within the tolerance");
    assert_eq!(engine.position().map(|p| p.frame), Some(0));
    assert!(engine.follow(0.5, 64));
    assert_eq!(engine.position().map(|p| p.frame), Some(5000));
    let signal = render_strips(&mut engine, 2000);
    assert_eq!(onsets(&signal), [1000], "frame 6000 of the pass, frame 0 skipped");
    assert!(engine.follow(0.7, 64), "where it is");
    assert!(!engine.follow(3.2, 64), "pass 3: the controller posts it");
    assert_eq!(engine.position().map(|p| p.frame), Some(7000));
    // Across the end of a pass, the frames are compared, not the passes.
    render_strips(&mut engine, 2990);
    assert!(engine.follow(1.001, 64));
    assert_eq!(engine.position().map(|p| (p.pass, p.frame)), Some((0, 9990)));
    // Right on a note: it is played.
    engine.play(pass(0, &[0, 6000], 10_000));
    assert!(engine.follow(0.6, 64));
    assert_eq!(onsets(&render_strips(&mut engine, 1000)), [0]);
}

#[test]
fn a_small_drift_is_made_up_and_every_note_is_played_once() {
    let mut engine = engine();
    engine.play(pass(0, &[0, 5000], 10_000));
    render_strips(&mut engine, 4900);
    // 500 frames ahead, over the note at 5000: a whole tenth of a second makes up all of it.
    assert!(engine.follow(0.54, 4800));
    assert_eq!(engine.position().map(|p| p.frame), Some(5400));
    assert_eq!(onsets(&render_strips(&mut engine, 100)), [0], "the note passed over");
    // 500 frames back, before that note: it is not played again.
    assert!(engine.follow(0.5, 4800));
    assert_eq!(engine.position().map(|p| p.frame), Some(5000));
    engine.panic();
    assert_eq!(onsets(&render_strips(&mut engine, 1000)), []);
    // Part of a drift only in a short block, and never out of the pass.
    assert!(engine.follow(0.65, 480));
    assert_eq!(engine.position().map(|p| p.frame), Some(6050));
    render_strips(&mut engine, 3900);
    assert!(engine.follow(1.05, 4800));
    assert_eq!(engine.position().map(|p| (p.pass, p.frame)), Some((0, 9999)));
}

#[test]
fn replace_keeps_the_position_and_plays_what_is_ahead() {
    let mut engine = engine();
    engine.play(pass(0, &[0, 600], 1000));
    engine.queue(pass(1, &[0], 1000));
    render_strips(&mut engine, 300);
    engine.replace(pass(0, &[100, 400, 800], 1000));
    assert_eq!(engine.wants_pass(), Some(1), "the old next pass is dropped");
    let signal = render_strips(&mut engine, 700);
    assert_eq!(onsets(&signal), [100, 500], "frames 400 and 800 of the pass");
    engine.replace(pass(5, &[0], 1000)); // not the playing pass: ignored
    assert_eq!(engine.position().map(|p| p.frame), Some(1000));
}

fn clock(engine: &mut Engine, block_start: u64, frames: usize) -> Vec<(u32, ClockMessage)> {
    let mut sent = Vec::new();
    engine.take_clock(block_start, frames, |c| sent.push((c.frame, c.message)));
    sent
}

#[test]
fn the_clock_goes_out_as_a_start_24_pulses_a_beat_and_a_stop() {
    let mut engine = engine();
    // Off unless asked for.
    engine.play(pass(0, &[], 1000));
    render(&mut engine, 1000);
    assert_eq!(clock(&mut engine, 0, 1000), []);

    engine.set_clock_out(true);
    engine.play(pass(0, &[], 1000));
    render(&mut engine, 1000);
    let sent = clock(&mut engine, 1000, 1000);
    assert_eq!(sent[0], (0, ClockMessage::Start));
    assert!(sent[1..].iter().all(|&(_, m)| m == ClockMessage::Pulse));
    let pulses: Vec<u32> = sent[1..].iter().map(|&(frame, _)| frame).collect();
    assert_eq!(pulses.len(), 24, "a pass is a beat");
    assert_eq!(pulses[..3], [0, 42, 84], "a pulse every 1000 / 24 frames, rounded up");
    assert_eq!(pulses[23], 959);

    // The pass plays again (the next one is late): the pulses start again with it.
    render(&mut engine, 1000);
    let again = clock(&mut engine, 2000, 1000);
    assert_eq!(again.len(), 24);
    assert_eq!(again[0], (0, ClockMessage::Pulse));

    engine.stop();
    render(&mut engine, 10);
    assert_eq!(clock(&mut engine, 3000, 10), [(0, ClockMessage::Stop)]);
    engine.stop();
    render(&mut engine, 10);
    assert_eq!(clock(&mut engine, 3010, 10), [], "stopped already");
}

#[test]
fn a_seek_skips_the_pulses_before_it_and_a_later_pass_continues_from_its_position() {
    let mut engine = engine();
    engine.set_clock_out(true);
    engine.play(pass(0, &[], 10_000));
    assert!(engine.follow(0.5, 64));
    render(&mut engine, 1000);
    let sent = clock(&mut engine, 0, 1000);
    assert_eq!(sent[0], (0, ClockMessage::Start));
    assert_eq!(sent[1], (0, ClockMessage::Pulse), "the 13th pulse, at frame 5000, is due now");
    assert_eq!(sent.len(), 4, "the Start and the pulses at 5000, 5417 and 5834");

    let mut later = (*pass(4, &[], 1000)).clone();
    later.first_tick = 4 * u64::from(TICK);
    engine.play(Arc::new(later));
    render(&mut engine, 10);
    let sent = clock(&mut engine, 1000, 10);
    assert_eq!(&sent[..2], [(0, ClockMessage::Position(16)), (0, ClockMessage::Continue)], "4 beats on: 16 sixteenths");
}

/// One hit at frame 0 of passes a beat of 4800 frames long (the echo's
/// 0.75 beat is 3600 frames), its strip sending `echo_send` to the echo.
fn echo_pass(echo_send: f32) -> Arc<Pass> {
    let mut pass = Arc::unwrap_or_clone(pass(0, &[0], 4_800));
    pass.strips[0].echo_send = echo_send;
    Arc::new(pass)
}

/// Where the echo of the hit at frame 0 sounds, before the next pass.
const ECHO_WINDOW: std::ops::Range<usize> = 3_500..4_700;

#[test]
fn a_send_plays_the_echo_of_a_hit_and_none_without_it() {
    let mut dry = engine();
    dry.play(echo_pass(0.0));
    assert!(peak(&render(&mut dry, 4_700)[ECHO_WINDOW]) < 1e-4, "no send, no echo");
    let mut sent = engine();
    sent.play(echo_pass(1.0));
    let signal = render(&mut sent, 4_700);
    assert!(peak(&signal[ECHO_WINDOW]) > 1e-2, "an echo 0.75 beat later");
    assert!(peak(&signal[3_000..3_500]) < 1e-4, "not before");
}

#[test]
fn a_send_opened_for_a_moment_lets_the_echo_play_on() {
    let mut engine = engine();
    engine.play(echo_pass(0.0));
    // A throw: the host opens the send on the hit only.
    let mut throw = HostMix::default();
    throw.tracks[0].echo_send = 1.0;
    engine.set_host_mix(throw);
    let mut signal = render(&mut engine, 1_024);
    engine.set_host_mix(HostMix::default());
    signal.extend(render(&mut engine, 4_700 - 1_024));
    assert!(peak(&signal[ECHO_WINDOW]) > 1e-2, "the echo plays after the send closed");
}

#[test]
fn a_muted_track_sends_nothing() {
    let mut engine = engine();
    engine.set_host_mix(HostMix { muted: 0b1, ..HostMix::default() });
    engine.play(echo_pass(1.0));
    assert!(peak(&render(&mut engine, 4_700)) < 1e-4);
}

#[test]
fn low_cpu_plays_the_drive_of_the_notes_to_come_at_the_output_rate() {
    let play = |is_drive_oversampled: bool, is_low_cpu: bool| {
        let mut engine = engine();
        engine.set_low_cpu(is_low_cpu);
        let patch = SynthPatch { drive: 0.8, is_drive_oversampled, ..SynthPatch::default() };
        let pass = second_pass(vec![synth_event(64, 0.1)], vec![StripSettings::default()]);
        engine.play(Arc::new(Pass { patches: vec![patch], ..pass }));
        render(&mut engine, 9_600)
    };
    let full = play(true, false);
    assert!(peak(&full) > 0.05);
    assert_eq!(play(true, true), play(false, false), "the plain drive");
    assert_ne!(play(true, true), full);
}
