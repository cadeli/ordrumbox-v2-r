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

use ordrumbox_core::{Library, Scales};
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::engine::SEEK_TOLERANCE_FRAMES;
use ordrumbox_engine::kit::{BankSample, KitSample};
use ordrumbox_engine::{AudioSide, Controller, HostTransport, Mode, SampleBank, SynthPresets};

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
    playback.assert_in_step();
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
    assert_eq!(onset(&first), 0);
    playback.block();
    let position = playback.controller.position().expect("playing");
    assert_eq!((position.pass, position.frame), (0, 2 * BLOCK as u64));
    playback.assert_in_step();
}
