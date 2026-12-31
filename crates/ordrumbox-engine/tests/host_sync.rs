//! Playback following a transport (a MIDI clock's): the controller and the
//! audio side driven block by block with a transport that starts, plays at its own tempo,
//! jumps, changes tempo and stops.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::sync::Arc;

use ordrumbox_core::steps::TICK;
use ordrumbox_core::{Library, Scales};
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::engine::SEEK_TOLERANCE_FRAMES;
use ordrumbox_engine::kit::{BankSample, KitSample};
use ordrumbox_engine::{AudioSide, Controller, HostTransport, Mode, PatternLoop, SampleBank, SongLoop, SynthPresets};

const RATE_HZ: u32 = 8000;
const RATE: f64 = RATE_HZ as f64;
const BLOCK: usize = 256;

fn bank() -> Arc<SampleBank> {
    let sample = KitSample {
        key: Some("KICK".into()),
        display_name: "k".into(),
        path: "k".into(),
        decay_ms: Some(100.0),
        ..Default::default()
    };
    let buffer = SampleBuffer::mono(vec![0.5; 400], RATE_HZ);
    Arc::new(SampleBank::from_samples(vec![BankSample { kit: "x".into(), sample, buffer: buffer.into() }]))
}

/// A transport and the playback that follows it.
struct Playback {
    library: Library,
    controller: Controller,
    audio: AudioSide,
    host: HostTransport,
}

impl Playback {
    fn new() -> Self {
        Self::with_notes(r#"[{},{"beat":2}]"#)
    }

    /// A stopped host at 60 bpm and a pattern whose KICK track plays `notes`.
    fn with_notes(notes: &str) -> Self {
        // Four beats at 120 bpm of its own.
        let (library, _) = Library::parse(&format!(
            r#"{{"patterns":[{{"name":"p","bpm":120,"tracks":[{{"name":"KICK","notes":{notes}}}]}}]}}"#
        ))
        .unwrap();
        let (mut controller, audio) = Controller::new(RATE as f32, bank(), Scales::default(), SynthPresets::default());
        controller.select_pattern(0);
        Self { library, controller, audio, host: HostTransport { playing: false, bpm: 60.0, beat: 0.0 } }
    }

    /// One block: the UI side's update, then the audio callback; the host
    /// moves on when playing. The left side of what was rendered.
    fn block(&mut self) -> [f32; BLOCK] {
        self.controller.update(&self.library);
        let (mut left, mut right) = ([0.0; BLOCK], [0.0; BLOCK]);
        self.audio.render_synced(&mut left, &mut right, self.host);
        if self.host.playing {
            self.host.beat += BLOCK as f64 / RATE * self.host.bpm / 60.0;
        }
        left
    }

    fn blocks(&mut self, count: usize) {
        for _ in 0..count {
            self.block();
        }
    }

    /// The left side of `count` blocks.
    fn audio_of(&mut self, count: usize) -> Vec<f32> {
        (0..count).flat_map(|_| self.block()).collect()
    }

    /// Frames since beat 0 where the engine is, and where the host is.
    fn frames(&self) -> (u64, u64) {
        let position = self.controller.position().expect("playing");
        let engine = position.pass * position.frames + position.frame;
        let host = (self.host.beat * RATE * 60.0 / self.host.bpm).round() as u64;
        (engine, host)
    }

    fn assert_in_step(&self) {
        let (engine, host) = self.frames();
        assert!(engine.abs_diff(host) <= SEEK_TOLERANCE_FRAMES, "engine at {engine}, host at {host}");
    }
}

#[test]
fn playback_follows_the_host_transport() {
    let mut playback = Playback::new();
    assert_eq!(playback.controller.mode(), Mode::Pattern(0));

    // Stopped host: nothing plays, the tempo is the host's.
    playback.blocks(4);
    assert!(!playback.controller.is_playing() && playback.controller.position().is_none());
    assert_eq!(playback.controller.host().map(|h| h.bpm), Some(60.0));

    // The host plays from beat 0 at 60 bpm: four beats are 32000 frames, not
    // the 16000 of the pattern's 120 bpm.
    playback.host.playing = true;
    playback.blocks(2);
    assert_eq!(playback.controller.position().map(|p| p.frames), Some(32_000));
    playback.blocks(300);
    assert_eq!(playback.controller.position().map(|p| p.pass), Some(2));
    playback.assert_in_step();

    // A jump back into the first pass (a loop), then forward into pass 5.
    playback.host.beat = 1.5;
    playback.blocks(3);
    assert_eq!(playback.controller.position().map(|p| p.pass), Some(0));
    playback.assert_in_step();
    playback.host.beat = 21.0;
    playback.blocks(3);
    assert_eq!(playback.controller.position().map(|p| p.pass), Some(5));
    playback.assert_in_step();

    // The host's tempo doubles: the pass playing is rebuilt at 120 bpm.
    playback.host.bpm = 120.0;
    playback.blocks(3);
    assert_eq!(playback.controller.position().map(|p| p.frames), Some(16_000));
    // The block played at the old tempo is made up little by little.
    playback.blocks(200);
    playback.assert_in_step();

    // The host stops: so does playback, at once.
    playback.host.playing = false;
    playback.blocks(1);
    assert!(playback.controller.position().is_none());
    playback.blocks(1);
    assert!(!playback.controller.is_playing());

    // A pre-roll before beat 0 plays nothing; beat 0 starts pass 0.
    playback.host = HostTransport { playing: true, bpm: 120.0, beat: -1.0 };
    playback.blocks(3);
    assert!(playback.controller.position().is_none());
    playback.blocks(60);
    assert_eq!(playback.controller.position().map(|p| p.pass), Some(0));
    playback.assert_in_step();
}

/// The frame a note starts on, from the first frame that sounds: a voice's
/// envelope rises from 0, so its own first frame is silent.
fn onset(audio: &[f32]) -> usize {
    let first = audio.iter().position(|sample| sample.abs() > 1e-4).expect("some sound");
    first.checked_sub(1).expect("a sound that starts after the first frame")
}

#[test]
fn the_first_rolling_block_plays_the_pass_from_its_first_frame() {
    let mut playback = Playback::new();
    // The host is stopped: the pass it would start in waits, nothing sounds.
    assert!(playback.audio_of(4).iter().all(|&sample| sample == 0.0));
    assert!(playback.controller.position().is_none());

    // The host rolls: the block it starts with holds the kick of beat 0, with
    // no block lost waiting for the UI side.
    playback.host.playing = true;
    let first = playback.block();
    assert_eq!(onset(&first), playback.audio.latency_frames());
    playback.block();
    let position = playback.controller.position().expect("playing");
    assert_eq!((position.pass, position.frame), (0, 2 * BLOCK as u64));
    playback.assert_in_step();
}

/// The frames, from the first block, of the notes sent over `count` blocks.
fn notes_of(playback: &mut Playback, count: usize) -> Vec<usize> {
    let mut notes = Vec::new();
    for block in 0..count {
        playback.block();
        playback.audio.take_notes(|n| {
            if n.velocity.is_some() {
                notes.push(block * BLOCK + n.frame as usize);
            }
        });
    }
    notes
}

/// Whether the gaps between `notes` are `gap` frames, give or take a followed transport's tolerance.
fn are_apart(notes: &[usize], gap: usize) -> bool {
    notes.windows(2).all(|pair| (pair[1] - pair[0]).abs_diff(gap) <= 2 * SEEK_TOLERANCE_FRAMES as usize)
}

/// Frames in a beat at the 120 beats a minute of the loops' tests.
const BEAT: usize = 4000;

#[test]
fn a_pattern_s_loop_goes_round_wherever_the_clock_starts() {
    let mut playback = Playback::new();
    playback.host.bpm = 120.0;
    // Beats 3 and 4 loop, their kick on beat 3; the master goes on from beat 8.
    playback.controller.set_pattern_loop(&playback.library, PatternLoop::new(0, 2 * TICK, 4 * TICK));
    playback.host.beat = 8.0;
    playback.blocks(2);
    playback.host.playing = true;
    let notes = notes_of(&mut playback, 16 * BEAT / BLOCK);
    assert_eq!((notes.first(), notes.len()), (Some(&0), 8), "a kick each round: {notes:?}");
    assert!(are_apart(&notes, 2 * BEAT), "{notes:?}");
}

#[test]
fn a_loop_set_and_taken_off_while_the_clock_plays_keeps_its_place() {
    let mut playback = Playback::new();
    playback.host = HostTransport { playing: true, bpm: 120.0, beat: 0.0 };
    // Two passes and a beat of the whole pattern: its kicks are on beats 1 and 3.
    notes_of(&mut playback, 9 * BEAT / BLOCK);
    playback.controller.set_pattern_loop(&playback.library, PatternLoop::new(0, 2 * TICK, 3 * TICK));
    // A round of one beat: a kick on every beat of the master.
    let notes = notes_of(&mut playback, 8 * BEAT / BLOCK);
    assert!((8..=9).contains(&notes.len()) && are_apart(&notes, BEAT), "{notes:?}");
    playback.controller.set_pattern_loop(&playback.library, None);
    let notes = notes_of(&mut playback, 8 * BEAT / BLOCK);
    assert!((4..=5).contains(&notes.len()) && are_apart(&notes[1..], 2 * BEAT), "{notes:?}");
}

#[test]
fn a_song_s_loop_cut_inside_its_measures_goes_round_under_a_clock() {
    let mut playback = Playback::new();
    playback.library = Library::parse(
        r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]}]}],
            "songs":[{"name":"s","bpm":120,"clips":[{"pattern":"p","startMeasure":0,"measureCount":4}]}]}"#,
    )
    .unwrap()
    .0;
    playback.controller.play(&playback.library, Mode::Song(0));
    playback.controller.stop();
    // From measure 2 to a beat into measure 3: rounds of 5 beats, with the kicks of both measures.
    let (first, end) = (u64::from(4 * TICK), u64::from(9 * TICK));
    playback.controller.set_song_loop(&playback.library, SongLoop::new(first, end));
    playback.host = HostTransport { playing: false, bpm: 120.0, beat: 9.0 };
    playback.blocks(2);
    playback.host.playing = true;
    let notes = notes_of(&mut playback, 20 * BEAT / BLOCK);
    let expected = [0, 4, 5, 9, 10, 14, 15, 19].map(|beat| beat * BEAT);
    assert_eq!(notes.len(), expected.len(), "{notes:?}");
    assert!(notes.iter().zip(expected).all(|(note, at)| note.abs_diff(at) <= 64), "{notes:?}");
}

#[test]
fn a_clock_that_comes_early_and_late_loses_and_doubles_no_note() {
    // A kick on every sixteenth: some fall wherever the clock slips.
    let sixteenths: Vec<String> =
        (0..16).map(|step| format!(r#"{{"beat":{},"step":{}}}"#, step / 4, step % 4)).collect();
    let mut playback = Playback::with_notes(&format!("[{}]", sixteenths.join(",")));
    playback.host = HostTransport { playing: true, bpm: 120.0, beat: 0.0 };
    playback.blocks(2);
    let mut notes = Vec::new();
    let mut jitter = ordrumbox_core::Rng::new(7);
    let from = playback.host.beat;
    for block in 0..32 * BEAT / BLOCK {
        // Up to 5 ms early or late, each block its own way.
        let late = (jitter.next_f64() - 0.5) * 0.010;
        let beat = from + (block * BLOCK) as f64 / BEAT as f64;
        playback.host = HostTransport { beat: beat + late * 2.0, ..playback.host };
        playback.controller.update(&playback.library);
        let (mut left, mut right) = ([0.0; BLOCK], [0.0; BLOCK]);
        playback.audio.render_synced(&mut left, &mut right, playback.host);
        playback.audio.take_notes(|n| {
            if n.velocity.is_some() {
                notes.push(block * BLOCK + n.frame as usize);
            }
        });
    }
    let gaps: Vec<usize> = notes.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert_eq!(notes.len(), 32 * 4, "each note once: {gaps:?}");
    assert!(gaps.iter().all(|gap| gap.abs_diff(BEAT / 4) <= 40), "5 ms at most from its place: {gaps:?}");
}
