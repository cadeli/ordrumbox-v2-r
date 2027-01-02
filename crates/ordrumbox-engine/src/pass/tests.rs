
use ordrumbox_core::Library;
use ordrumbox_dsp::SampleBuffer;

use super::*;
use crate::kit::{BankSample, KitSample};

#[test]
fn a_key_is_the_strip_of_the_track_named_and_never_its_own() {
    let track =
        |name: &str, source: &str| Track { name: name.into(), sidechain_source: source.into(), ..Track::default() };
    let tracks = [track("KICK", ""), track("BASS", "KICK"), track("PAD", "NOPE"), track("HAT", "HAT")];
    assert_eq!(key_strips(tracks.iter()), [None, Some(0), None, None]);
}

#[test]
fn a_midi_note_lasts_the_steps_its_note_is_held() {
    let hit = |length_steps| Hit { source: Some(0), velocity: 0.8, length_steps, ..Hit::default() };
    // 100 frames a tick: a step of 4 a beat is 24 ticks, of 3 a beat 32.
    let sixteenths = Track { steps_per_beat: 4, ..Track::default() };
    let triplets = Track { steps_per_beat: 3, ..Track::default() };
    assert_eq!(note_frames(&hit(1.0), &sixteenths, 100.0), 2400);
    assert_eq!(note_frames(&hit(2.5), &sixteenths, 100.0), 6000);
    assert_eq!(note_frames(&hit(1.0), &triplets, 100.0), 3200);
    assert_eq!(note_frames(&hit(0.0), &sixteenths, 100.0), 1, "one frame at least");
}

/// A pass context at 48 kHz from tick 0.
pub(crate) fn context<'a>(
    bank: &'a SampleBank,
    sounds: &'a [TrackSound],
    scales: &'a Scales,
    synths: &'a SynthPresets,
) -> PassContext<'a> {
    PassContext { bank, sounds, scales, synths, sample_rate: 48_000.0, first_tick: 0 }
}

/// A song context at 48 kHz, its patterns to set.
fn song_context<'a>(
    bank: &'a SampleBank,
    sounds: &'a [Vec<TrackSound>],
    scales: &'a Scales,
    synths: &'a SynthPresets,
) -> SongContext<'a> {
    SongContext { bank, patterns: &[], sounds, scales, synths, sample_rate: 48_000.0 }
}

/// A bank of one sample `X` of one frame, decaying over `decay_ms`.
fn one_sample_bank(decay_ms: Option<f64>) -> SampleBank {
    let sample =
        KitSample { key: Some("X".into()), display_name: "x".into(), path: "x".into(), decay_ms, ..Default::default() };
    let buffer = SampleBuffer::mono(vec![1.0], 48_000).into();
    SampleBank::from_samples(vec![BankSample { kit: "k".into(), sample, buffer }])
}

#[test]
fn two_clips_of_one_pattern_draw_their_notes_apart() {
    // 16 notes at a chance of one half, a measure; clips at measures 0 and 1.
    let notes: Vec<String> = (0..16).map(|n| format!(r#"{{"beat":{},"probability":0.5}}"#, n / 4)).collect();
    let text = format!(
        r#"{{"patterns":[{{"id":"a","name":"a","tracks":[{{"name":"HAT","notes":[{}]}}]}}],
              "songs":[{{"id":"s","name":"s","clips":[{{"pattern":"a","startMeasure":0}},{{"pattern":"a","startMeasure":1}}]}}]}}"#,
        notes.join(",")
    );
    let (library, _) = Library::parse(&text).unwrap();
    let bank = one_sample_bank(None);
    let sounds = vec![vec![TrackSound::Sample(0)]];
    let (scales, synths) = (Scales::default(), SynthPresets::default());
    let context = SongContext { patterns: &library.patterns, ..song_context(&bank, &sounds, &scales, &synths) };
    let (mut rng, mut cache) = (Rng::new(1), HitsCache::new());
    let mut frames = |measure| -> Vec<u64> {
        let pass = build_song_pass(&library.songs[0], measure, &mut rng, &mut cache, context);
        pass.events.iter().map(|e| e.frame).collect()
    };
    assert_ne!(frames(0), frames(1), "the second clip draws again");
}

#[test]
fn a_clip_plays_its_pattern_at_its_energy() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"id":"a","name":"a","tracks":[
                {"name":"KICK","notes":[{"beat":0,"velocity":0.5},{"beat":1,"step":2,"velocity":0.5}]}]}],
              "songs":[{"name":"s","bpm":120,"clips":[{"pattern":"a"},{"pattern":"a","startMeasure":1,"energy":-100},
                {"pattern":"a","startMeasure":2,"energy":100}]}]}"#,
    )
    .unwrap();
    let bank = one_sample_bank(Some(100.0));
    let sounds = vec![vec![TrackSound::Sample(0)]];
    let (scales, synths) = (Scales::default(), SynthPresets::default());
    let context = SongContext { patterns: &library.patterns, ..song_context(&bank, &sounds, &scales, &synths) };
    let velocities = |measure: u64| -> Vec<f32> {
        let cache = &mut HitsCache::new();
        let pass = build_song_pass(&library.songs[0], measure, &mut Rng::new(1), cache, context);
        pass.events.iter().map(|e| e.velocity).collect()
    };
    assert_eq!(velocities(0), [0.5, 0.5], "as written");
    assert_eq!(velocities(1), [0.25], "softer, the kick off the beat gone");
    assert_eq!(velocities(2), [0.8, 0.8], "louder");
}

#[test]
fn song_pass_layers_the_clips_of_each_measure() {
    let (library, _) = Library::parse(
            r#"{"patterns":[
                {"id":"a","name":"a","tracks":[{"name":"KICK","notes":[{"beat":0},{"beat":2}]},{"name":"HAT","notes":[{"beat":1}]}]},
                {"id":"b","name":"b","beatCount":8,"tracks":[{"name":"KICK","notes":[{"beat":5}]},{"name":"SNARE","notes":[{"beat":6}]}]}],
              "songs":[{"id":"s","name":"s","bpm":120,"clips":[
                {"pattern":"a","startMeasure":0,"measureCount":2},{"pattern":"b","startMeasure":1,"measureCount":2}]}]}"#,
        )
        .unwrap();
    let bank = one_sample_bank(Some(100.0));
    let sounds = vec![vec![TrackSound::Sample(0); 2]; 2];
    let (scales, synths) = (Scales::default(), SynthPresets::default());
    let context = SongContext { patterns: &library.patterns, ..song_context(&bank, &sounds, &scales, &synths) };
    let song = &library.songs[0];
    let strips = song_strips(song, &library.patterns);
    assert_eq!(strips, [(0, 0), (0, 1), (1, 1)], "KICK, HAT, SNARE: one strip per name");

    let mut cache = HitsCache::new();
    let beat = 24_000; // frames per beat at 120 bpm
    let events = |measure: u64, cache: &mut HitsCache| -> Vec<(u64, usize)> {
        let pass = build_song_pass(song, measure, &mut Rng::new(1), cache, context);
        assert_eq!(
            (pass.frames, pass.first_tick, pass.strips.len()),
            (4 * beat, measure * u64::from(SONG_PASS_TICKS), 3)
        );
        pass.events.iter().map(|e| (e.frame / beat, e.sound.track())).collect()
    };
    assert_eq!(events(0, &mut cache), [(0, 0), (1, 1), (2, 0)]);
    // Measure 1: a again; b's first measure (beats 0–3) has nothing.
    assert_eq!(events(1, &mut cache), [(0, 0), (1, 1), (2, 0)]);
    // Measure 2: b's second measure: KICK on beat 5 → 1, SNARE on 6 → 2.
    assert_eq!(events(2, &mut cache), [(1, 0), (2, 2)]);
    // The song is 3 measures long: measure 3 is measure 0 again.
    assert_eq!(events(3, &mut cache), [(0, 0), (1, 1), (2, 0)]);
}

#[test]
fn a_track_plays_the_pattern_s_groove_unless_it_has_its_own() {
    // A 16th on step 1 on each track; the pattern swings a quarter beat.
    let (library, _) = Library::parse(
        r#"{"patterns":[{"id":"a","name":"a","groove":{"timing":[0,1]},"grooveAmount":0.25,"tracks":[
                {"name":"HAT","notes":[{"beat":0,"step":1}]},
                {"name":"KICK","groove":{},"notes":[{"beat":0,"step":1}]}]}]}"#,
    )
    .unwrap();
    let bank = one_sample_bank(None);
    let sounds = [TrackSound::Sample(0), TrackSound::Sample(0)];
    let (scales, synths) = (Scales::default(), SynthPresets::default());
    let pass = build_pass(&library.patterns[0], 0, &mut Rng::new(1), context(&bank, &sounds, &scales, &synths), 120.0);
    let frames: Vec<(usize, u64)> = pass.events.iter().map(|e| (e.sound.track(), e.frame)).collect();
    // 24 000 frames a beat at 120 bpm: the 16th at 6 000, swung by 6 000 more.
    assert_eq!(frames, [(1, 6_000), (0, 12_000)], "KICK straight of its own, HAT on the pattern's swing");
}

/// A one-track pattern of two notes (beats 0 and 2) with `lfo` as its transpose LFO, played by `sound`:
/// the pitch of each note, as a sample's ratio or as a synth's first oscillator in Hz.
fn pitches_with_transpose_lfo(lfo: &str, sound: TrackSound) -> Vec<f64> {
    let text = format!(
        r#"{{"patterns":[{{"id":"a","name":"a","tracks":[{{"name":"KICK","transposeLfo":{lfo},
                "notes":[{{"beat":0}},{{"beat":2}}]}}]}}]}}"#
    );
    let (library, _) = Library::parse(&text).unwrap();
    let bank = one_sample_bank(None);
    let mut synths = SynthPresets::default();
    synths.set("S", ordrumbox_core::json::parse(r#"{"vco1":{"gain":1,"octave":0}}"#).unwrap());
    let sounds = [sound];
    let scales = Scales::default();
    let pass = build_pass(&library.patterns[0], 0, &mut Rng::new(1), context(&bank, &sounds, &scales, &synths), 120.0);
    pass.events
        .iter()
        .map(|event| match event.sound {
            Sound::Sample(voice) => voice.ratio,
            Sound::Synth(synth) => pass.patches[synth.patch].osc_freq[0],
        })
        .collect()
}

const OCTAVE_UP: &str = r#"{"type":"sine","freq":1,"min":12,"max":12}"#;
const SWEEP: &str = r#"{"type":"sine","freq":1,"min":-12,"max":12}"#;

#[test]
fn a_transpose_lfo_moves_a_synth_as_it_moves_a_sample() {
    for (name, sound) in
        [("sample", TrackSound::Sample(0)), ("synth", TrackSound::Synth { key: "S".into(), sample: None })]
    {
        let flat = pitches_with_transpose_lfo("null", sound.clone());
        let up = pitches_with_transpose_lfo(OCTAVE_UP, sound);
        for (flat, up) in flat.iter().zip(&up) {
            assert!((up / flat - 2.0).abs() < 1e-9, "{name}: +12 semitones is an octave ({flat} -> {up})");
        }
    }
}

#[test]
fn a_transpose_lfo_changes_the_pitch_from_note_to_note() {
    for sound in [TrackSound::Sample(0), TrackSound::Synth { key: "S".into(), sample: None }] {
        let pitches = pitches_with_transpose_lfo(SWEEP, sound);
        assert_eq!(pitches.len(), 2);
        assert!((pitches[0] - pitches[1]).abs() > 1e-6, "the LFO has moved between beats 0 and 2: {pitches:?}");
    }
}

/// 16 notes a measure of a one-sample track with `settings`, at pass 0 and 1.
fn sixteenths(settings: &str) -> [Pass; 2] {
    let notes: Vec<String> = (0..16).map(|n| format!(r#"{{"beat":{},"step":{}}}"#, n / 4, n % 4)).collect();
    let notes = notes.join(",");
    let text = format!(r#"{{"patterns":[{{"name":"a","tracks":[{{"name":"HAT",{settings},"notes":[{notes}]}}]}}]}}"#);
    let (library, _) = Library::parse(&text).unwrap();
    let (bank, sounds) = (one_sample_bank(Some(300.0)), [TrackSound::Sample(0)]);
    let (scales, synths) = (Scales::default(), SynthPresets::default());
    let mut rng = Rng::new(1);
    [0, 1].map(|number| {
        let context = PassContext {
            first_tick: number * u64::from(SONG_PASS_TICKS),
            ..context(&bank, &sounds, &scales, &synths)
        };
        build_pass(&library.patterns[0], number, &mut rng, context, 120.0)
    })
}

#[test]
fn a_probability_lfo_empties_the_track_and_fills_it_measure_after_measure() {
    // One measure at 0, the next at 1: over the track's own chance, in auto mode too.
    for own in [r#""probability":0.5"#, r#""autoMode":true"#] {
        let settings =
            format!(r#"{own},"probabilityLfo":{{"sync":"2/1","min":0,"max":1,"phase":0.75,"type":"square"}}"#);
        let [empty, full] = sixteenths(&settings).map(|pass| pass.events.len());
        assert!(empty == 0 && full >= 16, "{own}: {empty}, then {full} with what auto mode adds");
    }
}

#[test]
fn a_decay_lfo_opens_and_closes_the_sample_note_after_note() {
    let decays = |settings: &str| -> Vec<f32> {
        let [pass, _] = sixteenths(settings);
        let decay = |event: &Event| match event.sound {
            Sound::Sample(voice) => voice.decay_seconds,
            Sound::Synth(_) => panic!("a sample"),
        };
        pass.events.iter().map(decay).collect()
    };
    assert_eq!(decays(r#""decayLfo":null"#), [0.3; 16], "the sample's own");
    // A cycle a beat: two sixteenths closed, two open.
    let lfo = decays(r#""decayLfo":{"sync":"1/4","min":60,"max":600,"phase":0.75,"type":"square"}"#);
    assert_eq!(lfo[..8], [0.06, 0.06, 0.6, 0.6, 0.06, 0.06, 0.6, 0.6]);
}

#[test]
fn a_track_auditioned_plays_with_its_own_settings() {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"},{"name":"SNARE","transpose":12}]}]}"#)
            .unwrap();
    let (bank, sounds) = (one_sample_bank(None), [TrackSound::Sample(0), TrackSound::Sample(0)]);
    let (scales, synths) = (Scales::default(), SynthPresets::default());
    let ratio = |t| match build_preview(&library.patterns[0], t, &[], context(&bank, &sounds, &scales, &synths), 120.0)
        .events[..]
    {
        [Event { sound: Sound::Sample(voice), .. }] => (voice.track, voice.ratio),
        ref events => panic!("{events:?}"),
    };
    assert_eq!([ratio(0), ratio(1)], [(0, 1.0), (1, 2.0)], "an octave up");
}
